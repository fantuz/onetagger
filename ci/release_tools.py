"""Version synchronization and offline verification of native release artifacts."""

import argparse
from datetime import date
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import re
import stat
import tomllib
from uuid import UUID
import zipfile

from macos_universal import (APP_BINARY, CLI_BINARY, MACOS_ARCHES, MINIMUM, PLIST, UNIVERSAL,
                             digest, native_evidence, read_plist, slices, thin_arch)

ROOT = Path(__file__).resolve().parents[1]
CRATES = ("onetagger", "onetagger-cli", "onetagger-shared")
FORMULA = Path("Formula/onetagger.rb")
FORMULA_URL = re.compile(r"^  url\b[^\n]*$", re.MULTILINE)
STABLE_SOURCE = re.compile(r"""  url[ \t]+(["'])https://github\.com/fantuz/onetagger\.git\1[ \t]*,[ \t]*"""
                           r"""tag:[ \t]*(["'])v(?P<version>[0-9.]+)\2[ \t]*,[ \t]*"""
                           r"""revision:[ \t]*(["'])(?P<revision>[0-9a-f]{40})\4[ \t]*(?:\#.*)?""")
PACKAGES = {
    "linux-x64": {"OneTagger-linux-x64.tar.gz", "OneTagger-linux-x64-cli.tar.gz"},
    "windows-x64": {"OneTagger-windows.exe", "OneTagger-windows-cli.exe", "OneTagger-windows-setup.exe"},
    "macos-intel": {"OneTagger-macos-intel.zip", "OneTagger-macos-intel-cli.zip"},
    "macos-arm64": {"OneTagger-macos-arm64.zip", "OneTagger-macos-arm64-cli.zip"},
}
SIGNED_SCHEMA = 5
# OneTagger ships one executable in the bundle, with no nested helpers or
# plug-ins. Adding any requires an explicit change to the signing procedure.
APP_FILES = {
    "OneTagger.app/Contents/" + part for part in (
        "Info.plist", "PkgInfo", "Resources/icon.icns", "MacOS/onetagger", "_CodeSignature/CodeResources"
    )
}
STAPLED_FILES = APP_FILES | {"OneTagger.app/Contents/CodeResources"}
# The Build workflow still produces the two tested ZIPs. Only the protected
# release job has the stapled app needed to make the public disk image.
RELEASE_PACKAGES = {p: names for p, names in PACKAGES.items() if p not in MACOS_ARCHES}
RELEASE_PACKAGES[UNIVERSAL] = {"OneTagger-macos-universal.zip", "OneTagger-macos-universal-cli.zip",
                               "OneTagger-macos-universal.dmg"}


def version_key(value):
    # Windows VIProductVersion needs numeric, 16-bit components. Preview releases
    # need a separate product/file-version policy before they can be supported.
    if not re.fullmatch(r"(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)", value):
        raise ValueError("Use a stable X.Y.Z version without a v prefix")
    parts = tuple(map(int, value.split(".")))
    if max(parts) > 65535:
        raise ValueError("Version components must fit the Windows installer format")
    return parts


def formula_pin(formula):
    # Match the formula's own stable source. Resource blocks can pin different versions.
    sources = list(FORMULA_URL.finditer(formula))
    if len(sources) == 1:
        pin = STABLE_SOURCE.fullmatch(formula, *sources[0].span())
        if pin:
            version_key(pin["version"])
            return pin
    raise ValueError(f"{FORMULA.as_posix()} must pin one stable Git source by tag and full commit")


def checked_version(root=ROOT):
    version = (root / "VERSION").read_text(encoding="utf-8").strip()
    pin = formula_pin((root / FORMULA).read_text(encoding="utf-8"))
    if version_key(pin["version"]) > version_key(version):
        raise ValueError(f"{FORMULA.as_posix()} pins a newer version than VERSION")
    for crate in CRATES:
        package = tomllib.loads((root / f"crates/{crate}/Cargo.toml").read_text(encoding="utf-8"))["package"]
        if package["version"] != version:
            raise ValueError(f"{crate} version does not match VERSION")
        if crate == "onetagger" and package["metadata"]["bundle"]["version"] != version:
            raise ValueError("macOS bundle metadata does not match VERSION")
    lock = tomllib.loads((root / "Cargo.lock").read_text(encoding="utf-8"))
    for crate in CRATES:
        entries = [p for p in lock["package"] if p["name"] == crate and "source" not in p]
        if len(entries) != 1 or entries[0]["version"] != version:
            raise ValueError(f"Cargo.lock version for {crate} does not match VERSION")
    return version


def release_notes(changelog, version):
    version_key(version)
    match = re.search(r"(?m)^## " + re.escape(version) + r" — (\d{4}-\d{2}-\d{2})\s*\n", changelog)
    if match is None:
        raise ValueError(f"Add a dated '## {version} — YYYY-MM-DD' changelog section")
    date.fromisoformat(match[1])
    notes = re.split(r"(?m)^#{1,2} ", changelog[match.end():], maxsplit=1)[0].strip()
    if not notes:
        raise ValueError("Release notes must not be empty")
    return notes


def bump_version(version, root=ROOT, today=None):
    old = checked_version(root)
    if version_key(version) <= version_key(old):
        raise ValueError("The new version must increase")
    # The release commit is known only after publication. Keep the tap installable.
    changes = {}
    for crate in CRATES:
        path = root / f"crates/{crate}/Cargo.toml"
        content, count = re.subn(r'(?m)^version = "' + re.escape(old) + r'"$',
                                 f'version = "{version}"', path.read_text(encoding="utf-8"))
        if count != (2 if crate == "onetagger" else 1):
            raise ValueError(f"Unexpected version layout in {path}")
        changes[path] = content
    lock_path = root / "Cargo.lock"
    lock = lock_path.read_text(encoding="utf-8")
    for crate in CRATES:
        lock, count = re.subn(r'(\[\[package\]\]\nname = "' + crate + r'"\nversion = ")' +
                             re.escape(old) + '"', lambda m: m[1] + version + '"', lock)
        if count != 1:
            raise ValueError(f"Unexpected lockfile entry for {crate}")
    changes[lock_path] = lock
    changelog_path = root / "CHANGELOG.md"
    changelog = changelog_path.read_text(encoding="utf-8")
    prefix = "## Unreleased (fantuz fork)\n"
    if not changelog.startswith(prefix):
        raise ValueError("Expected the Unreleased changelog section first")
    rest = changelog[len(prefix):]
    boundary = re.search(r"(?m)^#{1,2} ", rest)
    notes = rest[:boundary.start() if boundary else len(rest)].strip()
    if not notes:
        raise ValueError("Add release notes under Unreleased before bumping")
    historical = rest[boundary.start():] if boundary else ""
    changes[changelog_path] = (prefix + f"\n## {version} — {today or date.today()}\n\n" +
                               notes + "\n\n" + historical)
    changes[root / "VERSION"] = version + "\n"
    # Validate the complete edit set before changing any files; dependencies stay locked.
    for path, content in changes.items():
        path.write_text(content, encoding="utf-8")


def sha256(path):
    with path.open("rb") as source:
        return hashlib.file_digest(source, "sha256").hexdigest()


def provenance(version, source, repository, run_id, platform):
    version_key(version)
    if not re.fullmatch(r"[0-9a-f]{40}", source):
        raise ValueError("Expected a full source commit SHA")
    if not re.fullmatch(r"[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+", repository):
        raise ValueError("Invalid repository name")
    if not str(run_id).isdigit() or int(run_id) <= 0 or (platform not in PACKAGES and platform != UNIVERSAL):
        raise ValueError("Invalid build run or platform")
    return {"schema": 2 if platform in MACOS_ARCHES else 1, "version": version, "source_commit": source,
            "repository": repository, "run_id": str(run_id), "platform": platform}


def checked_files(archive, expected):
    """Check the entire ZIP directory before extraction, including directory entries."""
    directories = {str(p) + "/" for name in expected for p in PurePosixPath(name).parents if p.name}
    if (len(archive.infolist()) > len(expected) + len(directories)
            or sum(item.file_size for item in archive.infolist()) > 512 * 1024 * 1024):
        raise ValueError("Too many entries or oversized macOS ZIP")
    files = []
    seen = set()
    for item in archive.infolist():
        name = item.filename
        if item.orig_filename != name or name in seen or item.flag_bits & 1:
            raise ValueError("Ambiguous or encrypted macOS ZIP entry")
        seen.add(name)
        mode = stat.S_IFMT(item.external_attr >> 16)
        if item.is_dir():
            if name not in directories or mode not in (0, stat.S_IFDIR) or item.file_size:
                raise ValueError("Unexpected macOS ZIP directory")
        elif (name not in expected or mode not in (0, stat.S_IFREG)
              or not 0 < item.file_size <= (512 if name in (APP_BINARY, CLI_BINARY) else 4) * 1024 * 1024):
            raise ValueError("Unexpected macOS ZIP file or link")
        else:
            files.append(item)
    if {item.filename for item in files} != expected:
        raise ValueError("Missing required macOS ZIP contents")
    return files


def check_mac_archives(app_zip, cli_zip, *, signed):
    for path, expected in ((app_zip, STAPLED_FILES if signed else APP_FILES), (cli_zip, {"onetagger-cli"})):
        with zipfile.ZipFile(path) as archive:
            checked_files(archive, expected)


def check_ticket(ticket, stapled):
    submission = UUID(str(ticket.get("id"))) if isinstance(ticket, dict) else None
    if not submission or not submission.int or ticket != {
            "id": str(submission), "status": "Accepted", "stapled": stapled}:
        raise ValueError(f"Missing Apple acceptance or stapled ticket for {stapled}")


def check_disk_image(image, app_zip, signing):
    evidence = signing["disk_image"]
    if not isinstance(evidence, dict) or set(evidence) != {"identity", "notarization", "sha256", "app_zip_sha256"}:
        raise ValueError("Missing disk image evidence")
    check_ticket(evidence["notarization"], image.name)
    identity = evidence["identity"]
    if (not isinstance(identity, dict) or not isinstance(identity.get("cdhash"), str)
            or not re.fullmatch("[a-f0-9]{40}", identity["cdhash"])
            or identity != {"identifier": signing["identifier"] + ".dmg", "signature": "developer-id",
                            "team_id": signing["team_id"], "cdhash": identity["cdhash"],
                            "certificate_sha256": signing["certificate_sha256"]}
            or evidence["sha256"] != sha256(image) or evidence["app_zip_sha256"] != sha256(app_zip)):
        raise ValueError("Disk image signature or archive binding mismatch")


def verify_macos_signing(directory, platform, version, signing, original_root=None):
    signed = platform == UNIVERSAL
    fields = {"architecture", "cdhash", "executable_sha256", "identifier", "signature"}
    if signed:
        fields.update(("team_id", "certificate_sha256", "slice_sha256"))
    extra = {"cli", "notarization", "disk_image", "native_inputs"} if signed else set()
    if not isinstance(signing, dict) or set(signing) != fields | extra or signed != (original_root is not None):
        raise ValueError(f"Expected signing metadata for {platform}")
    app_zip = directory / f"OneTagger-{platform}.zip"
    cli_zip = directory / f"OneTagger-{platform}-cli.zip"
    check_mac_archives(app_zip, cli_zip, signed=signed)

    def valid_hash(value, length=64):
        return isinstance(value, str) and re.fullmatch(f"[a-f0-9]{{{length}}}", value)

    def check_binary(archive, name, identity):
        if not isinstance(identity, dict) or set(identity) != fields:
            raise ValueError("Incomplete executable identity")
        data = archive.read(name)
        if digest(data) != identity["executable_sha256"]:
            raise ValueError("Signed executable checksum mismatch")
        if signed:
            hashes = identity["cdhash"]
            if (identity["architecture"] != "universal" or identity["signature"] != "developer-id"
                    or identity["slice_sha256"] != slices(data)
                    or not isinstance(hashes, dict) or set(hashes) != set(MINIMUM)
                    or not all(valid_hash(h, 40) for h in hashes.values())
                    or not valid_hash(identity["certificate_sha256"])
                    or identity["certificate_sha256"] != signing["certificate_sha256"]
                    or identity["team_id"] != signing["team_id"]):
                raise ValueError("Invalid universal Developer ID metadata")
        elif (identity["signature"] != "adhoc" or not valid_hash(identity["cdhash"], 40)
              or thin_arch(data) != MACOS_ARCHES[platform][0] or identity["architecture"] != thin_arch(data)):
            raise ValueError("Unexpected signing metadata or Mach-O architecture")

    cargo = tomllib.loads((ROOT / "crates/onetagger/Cargo.toml").read_text(encoding="utf-8"))
    identifier = cargo["package"]["metadata"]["bundle"]["identifier"]
    if signed:
        inputs, info, resources = native_evidence(original_root)
        if (not isinstance(signing["team_id"], str) or not re.fullmatch("[A-Z0-9]{10}", signing["team_id"])
                or signing["native_inputs"] != inputs):
            raise ValueError("Developer ID or native Build evidence mismatch")
        check_ticket(signing["notarization"], "OneTagger.app")
        check_disk_image(app_zip.with_suffix(".dmg"), app_zip, signing)
        if signing["notarization"]["id"] == signing["disk_image"]["notarization"]["id"]:
            raise ValueError("Expected distinct Apple submissions for the app and disk image")
        with zipfile.ZipFile(cli_zip) as archive:
            check_binary(archive, CLI_BINARY, signing["cli"])
            if signing["cli"]["identifier"] != identifier + ".cli":
                raise ValueError("Unexpected signed CLI identifier")
    with zipfile.ZipFile(app_zip) as archive:
        bundle = read_plist(archive.read(PLIST))
        if (not isinstance(bundle, dict) or signing["identifier"] != identifier
                or bundle.get("CFBundleIdentifier") != identifier or bundle.get("CFBundleExecutable") != "onetagger"
                or bundle.get("CFBundleVersion") != version or bundle.get("CFBundleShortVersionString") != version):
            raise ValueError(f"Signing metadata or version disagrees with the app bundle for {platform}")
        if signed and (bundle != info or any(digest(archive.read("OneTagger.app/Contents/" + n)) != h
                                             for n, h in resources.items())):
            raise ValueError("Universal bundle differs from the native resources")
        check_binary(archive, APP_BINARY, {k: signing[k] for k in fields})


def write_manifest(directory, version, source, repository, run_id, platform, macos_signing=None,
                   *, original_root=None):
    manifest = provenance(version, source, repository, run_id, platform)
    checksums = f"SHA256SUMS-{platform}.txt"
    packages = RELEASE_PACKAGES if original_root is not None else PACKAGES
    expected = packages[platform] | {checksums}
    if {p.name for p in directory.iterdir()} != expected:
        raise ValueError(f"Unexpected or missing native packages for {platform}")
    if any(p.is_symlink() or not p.is_file() or p.stat().st_size == 0 for p in directory.iterdir()):
        raise ValueError("Only nonempty regular release files are allowed")
    if platform in MACOS_ARCHES or platform == UNIVERSAL:
        verify_macos_signing(directory, platform, version, macos_signing, original_root)
        if original_root is not None:
            manifest["schema"] = SIGNED_SCHEMA
        manifest["macos_signing"] = macos_signing
    elif macos_signing is not None:
        raise ValueError("Signing metadata is only expected for macOS")
    manifest["sha256"] = {name: sha256(directory / name) for name in sorted(expected)}
    (directory / f"release-manifest-{platform}.json").write_text(
        json.dumps(manifest, indent=2, sort_keys=True) + "\n", encoding="utf-8")


def verify_artifacts(directory, version, source, repository, run_id, *, notarized=None):
    expected_dirs = {"onetagger-" + p for p in PACKAGES}
    if {p.name for p in directory.iterdir()} != expected_dirs:
        raise ValueError("All four native platform artifacts are required")
    if notarized is not None:
        # The publisher revalidates every original, including both native Mac builds.
        verify_artifacts(directory, version, source, repository, run_id)
        if (notarized.is_symlink() or not notarized.is_dir()
                or {p.name for p in notarized.iterdir()} != {"onetagger-" + UNIVERSAL}):
            raise ValueError("Expected one universal signing artifact")
    assets = []
    inventory = RELEASE_PACKAGES if notarized is not None else PACKAGES
    for platform, packages in inventory.items():
        folder = directory / ("onetagger-" + platform)
        manifest_name = f"release-manifest-{platform}.json"
        signed = platform == UNIVERSAL
        original = directory if signed else None
        if signed:
            folder = notarized / folder.name
        sums_name = f"SHA256SUMS-{platform}.txt"
        expected_files = packages | {sums_name, manifest_name}
        if folder.is_symlink() or not folder.is_dir():
            raise ValueError("Invalid artifact directory")
        if {p.name for p in folder.iterdir()} != expected_files:
            raise ValueError(f"Unexpected or missing files for {platform}")
        if any(p.is_symlink() or not p.is_file() or p.stat().st_size == 0 for p in folder.iterdir()):
            raise ValueError("Only nonempty regular release files are allowed")
        manifest = json.loads((folder / manifest_name).read_text(encoding="utf-8"))
        expected = provenance(version, source, repository, run_id, platform)
        if signed:
            expected["schema"] = SIGNED_SCHEMA
        signing = manifest.pop("macos_signing", None) if platform in MACOS_ARCHES or signed else None
        digests = manifest.pop("sha256", {})
        if manifest != expected or type(manifest["schema"]) is not int:
            raise ValueError(f"Artifact provenance mismatch for {platform}")
        if set(digests) != packages | {sums_name}:
            raise ValueError("Incomplete artifact digest list")
        for name, digest in digests.items():
            if digest != sha256(folder / name):
                raise ValueError(f"Artifact checksum mismatch: {name}")
        lines = (folder / sums_name).read_text(encoding="utf-8").splitlines()
        if len(lines) != len(packages) or set(lines) != {f"{digests[n]}  {n}" for n in packages}:
            raise ValueError("Native checksum file does not match the release packages")
        if platform in MACOS_ARCHES or signed:
            verify_macos_signing(folder, platform, version, signing, original)
        assets.extend(folder / name for name in sorted(expected_files))
    return sorted(assets)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="command", required=True)
    sub.add_parser("check")
    bump = sub.add_parser("bump")
    bump.add_argument("version")
    manifest = sub.add_parser("manifest")
    manifest.add_argument("platform", choices=PACKAGES)
    manifest.add_argument("directory", type=Path)
    manifest.add_argument("--macos-signing", type=Path, help="JSON signing evidence from the extracted macOS app")
    verify = sub.add_parser("verify")
    verify.add_argument("directory", type=Path)
    args = parser.parse_args()
    if args.command == "bump":
        bump_version(args.version)
    elif args.command == "check":
        print("Synchronized release version:", checked_version())
    else:
        common = (checked_version(), os.environ["GITHUB_SHA"],
                  os.environ["GITHUB_REPOSITORY"], os.environ["GITHUB_RUN_ID"])
        if args.command == "manifest":
            signing = json.loads(args.macos_signing.read_text(encoding="utf-8")) if args.macos_signing else None
            write_manifest(args.directory, *common, args.platform, signing)
        else:
            print("Verified", len(verify_artifacts(args.directory, *common)), "release assets")


if __name__ == "__main__":
    main()

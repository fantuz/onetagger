"""Sign tested inputs without running either executable in the credentialed job."""

import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
from uuid import UUID
import zipfile

from macos_dmg import APP, create_image
from macos_signature import architecture, verified_identity
from release_tools import (APP_FILES, MACOS_ARCHES, RELEASE_PACKAGES, check_mac_archives, checked_files,
                           checked_version, sha256, verify_artifacts, write_manifest)


CI = Path(__file__).resolve().parent
BUNDLE_ID = "com.marekkon5.onetagger"


def unpack_build(archive, expected, destination):
    # Copy only the exact regular files from ci/package_macos.py. Do not extract
    # user-controlled paths, resource forks, symlinks or additional executables.
    with zipfile.ZipFile(archive) as package:
        for entry in checked_files(package, expected):
            target = destination / entry.filename
            target.parent.mkdir(parents=True, exist_ok=True)
            with package.open(entry) as source, target.open("xb") as output:
                shutil.copyfileobj(source, output)
            if target.name in ("onetagger", "onetagger-cli"):
                target.chmod(0o755)


def run(*args):
    subprocess.run(args, check=True, timeout=180)


def sign(item, keychain, fingerprint, *, app):
    options = (["--entitlements", CI / "onetagger.entitlements"] if app
               else ["--identifier", BUNDLE_ID + ".cli"])
    run("/usr/bin/codesign", "--force", "--keychain", keychain, "--sign", fingerprint,
        "--options", "runtime", "--timestamp", *options, item)


def submit(payload, keychain):
    request = payload.parent / "submission.zip"
    run("/usr/bin/ditto", "-c", "-k", "--keepParent", payload, request)
    return submit_file(request, keychain)


def submit_file(request, keychain):
    reply = json.loads(subprocess.check_output([
        "/usr/bin/xcrun", "notarytool", "submit", request, "--keychain-profile", "onetagger-notary",
        "--keychain", keychain, "--wait", "--timeout", "45m", "--output-format", "json",
    ], text=True, timeout=2820))
    submission = UUID(str(reply.get("id")))
    if not submission.int or reply.get("status") != "Accepted":
        raise ValueError(f"Apple did not accept submission {submission}")
    print("Apple accepted submission", submission, flush=True)
    return str(submission)


def sign_image(app, app_zip, keychain, fingerprint, team):
    image = app_zip.with_suffix(".dmg")
    create_image(app, image)
    run("/usr/bin/codesign", "--keychain", keychain, "--sign", fingerprint,
        "--identifier", BUNDLE_ID + ".dmg", "--timestamp", image)
    identity = verified_identity(image, team)
    submission = submit_file(image, keychain)
    run("/usr/bin/xcrun", "stapler", "staple", image)
    run("/usr/bin/xcrun", "stapler", "validate", image)
    if verified_identity(image, team) != identity:
        raise ValueError("Disk image signature changed during stapling")
    return {"identity": identity, "sha256": sha256(image), "app_zip_sha256": sha256(app_zip),
            "notarization": {"id": submission, "status": "Accepted", "stapled": image.name}}


def stage_pair(platform, original, payload):
    """Inspect both native inputs as data, with no signing identity loaded."""
    arch = MACOS_ARCHES[platform][0]
    manifest = original / f"release-manifest-{platform}.json"
    unpack_build(original / f"OneTagger-{platform}.zip", APP_FILES, payload)
    unpack_build(original / f"OneTagger-{platform}-cli.zip", {"onetagger-cli"}, payload)
    app, cli = payload / APP, payload / "onetagger-cli"
    before = verified_identity(app)
    if (before != json.loads(manifest.read_text())["macos_signing"]
            or before["architecture"] != arch or architecture(cli) != arch):
        raise ValueError(f"Unexpected input identity for {platform}")
    return app, cli, manifest


def sign_pair(platform, original, final, source_info, keychain, fingerprint, team):
    app_zip = f"OneTagger-{platform}.zip"
    cli_zip = f"OneTagger-{platform}-cli.zip"
    with tempfile.TemporaryDirectory(prefix="OneTagger signing ") as scratch:
        root = Path(scratch)
        payload = root / "OneTagger"
        app, cli, manifest = stage_pair(platform, original, payload)
        sign(cli, keychain, fingerprint, app=False)
        sign(app, keychain, fingerprint, app=True)
        identity = verified_identity(app, team)
        cli_identity = verified_identity(cli, team)
        if (identity["identifier"] != BUNDLE_ID or cli_identity["identifier"] != BUNDLE_ID + ".cli"
                or identity["certificate_sha256"] != cli_identity["certificate_sha256"]):
            raise ValueError("Unexpected Developer ID executable identifier")
        submission = submit(payload, keychain)
        run("/usr/bin/xcrun", "stapler", "staple", app)
        run("/usr/bin/xcrun", "stapler", "validate", app)
        final.mkdir()
        run("/usr/bin/ditto", "-c", "-k", "--sequesterRsrc", "--keepParent", app, final / app_zip)
        with zipfile.ZipFile(final / cli_zip, "x", zipfile.ZIP_DEFLATED) as archive:
            archive.write(cli, cli.name)
        check_mac_archives(final / app_zip, final / cli_zip, signed=True)
        check = root / "Extracted"
        check.mkdir()
        for name in (app_zip, cli_zip):
            run("/usr/bin/ditto", "-x", "-k", final / name, check)
        if (verified_identity(check / APP, team) != identity
                or verified_identity(check / cli.name, team) != cli_identity):
            raise ValueError("Signed executable changed during packaging")
        run("/usr/bin/xcrun", "stapler", "validate", check / APP)
        identity.update(cli=cli_identity, source_manifest_sha256=sha256(manifest),
                        input_sha256={name: sha256(original / name) for name in (app_zip, cli_zip)},
                        disk_image=sign_image(check / APP, final / app_zip, keychain, fingerprint, team),
                        notarization={"id": submission, "status": "Accepted", "stapled": APP})
        (final / f"SHA256SUMS-{platform}.txt").write_text(
            "".join(f"{sha256(final / name)}  {name}\n" for name in sorted(RELEASE_PACKAGES[platform])),
            encoding="utf-8",
        )
        write_manifest(final, *source_info, platform, identity, original_manifest=manifest)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("original", type=Path)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--preflight", action="store_true")
    mode.add_argument("signed", type=Path, nargs="?")
    args = parser.parse_args()
    source = os.environ["RELEASE_SHA"]
    repository = os.environ["GITHUB_REPOSITORY"]
    if (sys.platform != "darwin" or repository != "fantuz/onetagger"
            or os.environ["GITHUB_REF"] != "refs/heads/master"
            or os.environ["GITHUB_EVENT_NAME"] not in ("workflow_run", "workflow_dispatch")
            or os.environ["GITHUB_SHA"] != source
            or subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip() != source):
        raise ValueError("Only the reviewed master release commit can be signed")
    info = (checked_version(), source, repository, os.environ["BUILD_RUN_ID"])
    verify_artifacts(args.original, *info)
    if args.preflight:
        for platform in MACOS_ARCHES:
            with tempfile.TemporaryDirectory(prefix="OneTagger preflight ") as temp:
                stage_pair(platform, args.original / ("onetagger-" + platform), Path(temp))
        print("Both native app and CLI inputs verified before key import")
        return
    args.signed.mkdir()
    for platform in MACOS_ARCHES:
        name = "onetagger-" + platform
        sign_pair(platform, args.original / name, args.signed / name, info,
                  os.environ["APPLE_KEYCHAIN"], os.environ["APPLE_SIGN_ID"], os.environ["APPLE_TEAM_ID"])
    verify_artifacts(args.original, *info, notarized=args.signed)


if __name__ == "__main__":
    main()

"""Qualify the native CLI and Finder launch from a release ZIP or installed Homebrew app."""

import argparse
import json
import os
from pathlib import Path
import platform
import subprocess
import sys
import tempfile

from macos_signature import architecture, verified_identity
from macos_universal import MINIMUM

CI = Path(__file__).resolve().parent
BUNDLE_ID = "com.marekkon5.onetagger"


def check_installed(app, cli, arch, version, scratch, signing=None):
    executable = app / "Contents/MacOS/onetagger"
    info = json.loads(subprocess.check_output(["/usr/bin/plutil", "-convert", "json", "-o", "-",
                                              app / "Contents/Info.plist"]))
    expected = {
        "CFBundleIdentifier": BUNDLE_ID,
        "CFBundleExecutable": executable.name,
        "CFBundlePackageType": "APPL",
        "CFBundleShortVersionString": version,
        "CFBundleVersion": version,
    }
    for key, value in expected.items():
        if info.get(key) != value:
            raise ValueError(f"Installed {app}: {key} is {info.get(key)!r}, expected {value!r}")
    team = signing["team_id"] if signing is not None else None
    before = verified_identity(app, team)
    if before["identifier"] != BUNDLE_ID:
        raise ValueError("Unexpected app identifier")
    if signing is None and (before["architecture"] != arch or architecture(cli) != arch):
        raise ValueError(f"Expected {BUNDLE_ID} and a native {arch} GUI and CLI")
    if signing is not None:
        if (before["architecture"] != "universal" or arch not in before["cdhash"]
                or info.get("LSMinimumSystemVersionByArchitecture") != MINIMUM
                or any(signing.get(k) != v for k, v in before.items())
                or verified_identity(cli, team) != signing["cli"]):
            raise ValueError("Signed app or CLI differs from the protected release")
        subprocess.run(["/usr/bin/xcrun", "stapler", "validate", app], check=True)
        subprocess.run(["/usr/sbin/spctl", "--assess", "--type", "execute", "--verbose=2", app], check=True)

    cli_home = scratch / "CLI home"
    cli_home.mkdir()
    env = {**os.environ, "HOME": str(cli_home)}
    for program in (executable, cli):
        actual = subprocess.check_output([program, "--version"], env=env, text=True, timeout=20).strip()
        if actual != f"{program.name} {version}":
            raise ValueError(f"Unexpected version from {program}: {actual!r}")
    fixture = CI.parent / "crates/onetagger-player/test-fixtures/tone.flac"
    result = json.loads(subprocess.check_output(
        [cli, "inspect-file", "--json", "--check-audio"], env=env, cwd=cli_home,
        input=json.dumps({"path": str(fixture)}), text=True, timeout=30,
    ))
    if result["audio"].get("status") != "decoded" or result["audio"].get("checksum_verified") is not True:
        raise ValueError(f"Installed CLI did not verify the synthetic FLAC: {result['audio']!r}")

    # Settings::get_folder uses ProjectDirs::from("com", "OneTagger", "OneTagger").
    # Give only this Finder instance the fresh profile containing its handshake.
    home = scratch / "Finder home"
    home.mkdir()
    log = home / "Library/Preferences/com.OneTagger.OneTagger/onetagger.log"
    helper = scratch / "macos_window"
    subprocess.run(["xcrun", "clang", "-fobjc-arc", "-mmacosx-version-min=11.0", CI / "macos_window.m",
                    "-framework", "AppKit", "-framework", "CoreGraphics", "-o", helper], check=True, timeout=60)
    subprocess.run([helper, app, BUNDLE_ID, home, log], check=True, timeout=120)
    if verified_identity(app, team) != before:
        raise ValueError("Installed OneTagger bundle or executable changed during Finder launch")
    print(f"Verified OneTagger {version}, native CLI FLAC decode and installed bundle: "
          f"{json.dumps(before, sort_keys=True)}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    app = parser.add_mutually_exclusive_group(required=True)
    app.add_argument("--app", type=Path, help="Installed .app path or Finder-visible symlink")
    app.add_argument("--app-archive", type=Path, help="Packaged OneTagger app ZIP")
    cli = parser.add_mutually_exclusive_group(required=True)
    cli.add_argument("--cli", type=Path, help="Installed onetagger-cli")
    cli.add_argument("--cli-archive", type=Path, help="Packaged CLI ZIP")
    parser.add_argument("--arch", choices=("arm64", "x86_64"), required=True)
    parser.add_argument("--version", default=(CI.parent / "VERSION").read_text().strip())
    image = parser.add_mutually_exclusive_group()
    image.add_argument("--signed-manifest", type=Path, help="Require the notarized release app, CLI and disk image")
    image.add_argument("--rehearse-dmg", action="store_true", help="Test a temporary Build image without credentials")
    args = parser.parse_args()
    if bool(args.app_archive) != bool(args.cli_archive):
        parser.error("Supply either both release archives or both installed paths")
    signing = None
    if (args.signed_manifest or args.rehearse_dmg) and not args.app_archive:
        parser.error("Disk image qualification requires the exact two ZIPs")
    if args.signed_manifest:
        from release_tools import SIGNED_SCHEMA, check_mac_archives, sha256
        dmg = args.app_archive.with_suffix(".dmg")
        receipt = json.loads(args.signed_manifest.read_text(encoding="utf-8"))
        signing = receipt["macos_signing"]
        if (receipt["schema"] != SIGNED_SCHEMA or receipt["version"] != args.version
                or signing["signature"] != "developer-id" or signing["notarization"]["status"] != "Accepted"
                or signing["notarization"]["stapled"] != "OneTagger.app"
                or any(sha256(path) != receipt["sha256"][path.name]
                       for path in (args.app_archive, args.cli_archive, dmg))):
            parser.error("Expected validated notarized release ZIPs and disk image")
        check_mac_archives(args.app_archive, args.cli_archive, signed=True)
    if sys.platform != "darwin" or platform.machine() != args.arch:
        parser.error(f"Run from a native {args.arch} macOS GUI session")

    with tempfile.TemporaryDirectory(prefix="OneTagger smoke ") as temporary:
        scratch = Path(temporary).resolve()
        if args.app_archive:
            unpacked = scratch / "Downloads"
            installed = scratch / "Applications" / "OneTagger.app"
            cli_dir = scratch / "CLI tools"
            for directory in (unpacked, installed.parent, cli_dir):
                directory.mkdir()
            subprocess.run(["ditto", "-x", "-k", args.app_archive, unpacked], check=True)
            if args.signed_manifest or args.rehearse_dmg:
                from macos_dmg import APP, create_image, verify_image
                if args.rehearse_dmg:
                    dmg = scratch / "OneTagger.dmg"
                    create_image(unpacked / APP, dmg)
                verify_image(dmg, unpacked / APP, app_zip=args.app_archive, signing=signing)
            subprocess.run(["ditto", unpacked / "OneTagger.app", installed], check=True)
            subprocess.run(["ditto", "-x", "-k", args.cli_archive, cli_dir], check=True)
            check_installed(installed, cli_dir / "onetagger-cli", args.arch, args.version, scratch, signing)
        else:
            # Preserve the user-facing symlink here. The native helper checks
            # that LaunchServices resolved it to the exact expected executable.
            check_installed(args.app.absolute(), args.cli.absolute(), args.arch, args.version, scratch)


if __name__ == "__main__":
    main()

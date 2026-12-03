"""Build OneTagger.app and check the native GUI and CLI before distribution."""

import argparse
import json
import os
from pathlib import Path
import platform
import re
import shutil
import subprocess
from typing import Optional

from macos_signature import architecture


def version_parts(version: str) -> tuple:
    if not re.fullmatch(r"[0-9]+(?:\.[0-9]+){0,2}", version):
        raise ValueError(f"Invalid macOS version: {version!r}")
    parts = tuple(map(int, version.split(".")))
    return parts + (0,) * (3 - len(parts))


def macos_minimum(build_info: str) -> str:
    # Intel builds targeting pre-10.14 macOS use the older load command.
    commands = re.split(r"^Load command [0-9]+[ \t]*$", build_info, flags=re.MULTILINE)[1:]
    if len(commands) != 1:
        raise ValueError("Expected one Mach-O build target")
    command = commands[0]
    if re.search(r"^\s*cmd LC_VERSION_MIN_MACOSX\s*$", command, re.MULTILINE):
        field = "version"
    elif (re.search(r"^\s*cmd LC_BUILD_VERSION\s*$", command, re.MULTILINE)
          and re.search(r"^\s*platform (?:MACOS|1)\s*$", command, re.MULTILINE | re.IGNORECASE)):
        field = "minos"
    else:
        raise ValueError("Mach-O build target is not macOS")
    minima = re.findall(rf"^\s*{field}\s+(\S+)[ \t]*$", command, re.MULTILINE)
    if len(minima) != 1:
        raise ValueError(f"Expected one minimum macOS version, found {minima}")
    version_parts(minima[0])
    return minima[0]


def check_binary(binary: Path, arch: str, expected_minimum: Optional[str]) -> str:
    actual_arch = architecture(binary)
    if actual_arch != arch:
        raise ValueError(f"{binary}: expected {arch}, found {actual_arch}")
    build_info = subprocess.check_output(["/usr/bin/xcrun", "vtool", "-show-build", str(binary)], text=True)
    minimum = macos_minimum(build_info)
    if expected_minimum and version_parts(minimum) != version_parts(expected_minimum):
        raise ValueError(f"{binary}: built for macOS {minimum}, expected {expected_minimum}")

    libraries = subprocess.check_output(["/usr/bin/otool", "-L", str(binary)], text=True)
    for line in libraries.splitlines()[1:]:
        path = line.strip().split(" (", 1)[0]
        if not path.startswith(("/usr/lib/", "/System/Library/")):
            raise ValueError(f"{binary} depends on an unbundled library: {path}")
    return minimum


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--arch", choices=("arm64", "x86_64"), default=platform.machine(),
                        help="Require this single Mach-O architecture in both executables")
    parser.add_argument("--minimum", help="Require this deployment target in both executables")
    parser.add_argument("--source-root", type=Path, default=Path(__file__).resolve().parents[1],
                        help="Workspace containing the compiled executables and package metadata")
    args = parser.parse_args()

    root = args.source_root.resolve()
    binary = root / "target/release/onetagger"
    minimum = check_binary(binary, args.arch, args.minimum)
    check_binary(binary.with_name("onetagger-cli"), args.arch, args.minimum)

    # Cargo reads the workspace TOML on release runners and Homebrew build hosts,
    # including those with only the Command Line Tools' older Python.
    cargo = os.environ.get("CARGO", "cargo")
    packages = json.loads(subprocess.check_output(
        [cargo, "metadata", "--locked", "--offline", "--no-deps", "--format-version", "1"],
        cwd=root, text=True,
    ))["packages"]
    package = next(p for p in packages if p["name"] == "onetagger")
    metadata = package["metadata"]["bundle"]

    bundle = root / "target/release/bundle/osx/OneTagger.app"
    if bundle.exists():
        shutil.rmtree(bundle)
    contents = bundle / "Contents"
    (contents / "MacOS").mkdir(parents=True)
    (contents / "Resources").mkdir()
    shutil.copy2(binary, contents / "MacOS/onetagger")
    shutil.copy2(root / "assets/icon.icns", contents / "Resources/icon.icns")
    info = {
        "CFBundleDevelopmentRegion": "en",
        "CFBundleExecutable": "onetagger",
        "CFBundleIconFile": "icon.icns",
        "CFBundleIdentifier": metadata["identifier"],
        "CFBundleInfoDictionaryVersion": "6.0",
        "CFBundleName": metadata["name"],
        "CFBundleDisplayName": metadata["name"],
        "CFBundlePackageType": "APPL",
        "CFBundleShortVersionString": package["version"],
        "CFBundleVersion": package["version"],
        "LSApplicationCategoryType": "public.app-category.music",
        "LSMinimumSystemVersion": minimum,
        "NSAppleEventsUsageDescription": "OneTagger uses Terminal when you choose to restart in browser mode on older Macs.",
        "NSHighResolutionCapable": True,
        "NSHumanReadableCopyright": metadata["copyright"],
    }
    # Avoid plistlib's dependency on the host Python's Expat extension.
    plist = str(contents / "Info.plist")
    subprocess.run(["/usr/bin/plutil", "-convert", "xml1", "-o", plist, "-"],
                   input=json.dumps(info), text=True, check=True)
    subprocess.run(["/usr/bin/plutil", "-lint", plist], check=True)
    (contents / "PkgInfo").write_bytes(b"APPL????")
    print(f"Packaged {bundle} ({args.arch}, macOS {minimum} or newer)")


if __name__ == "__main__":
    main()

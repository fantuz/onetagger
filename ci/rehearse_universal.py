"""Rehearse the release join on the two real build artifacts, without credentials."""

import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from macos_universal import APP_BINARY, CLI_BINARY, MACOS_ARCHES, MINIMUM, slices
from notarize_macos import APP, prepare
from release_tools import PACKAGES, checked_version, provenance, sha256, verify_macos_signing


def main(root):
    version = checked_version()
    for platform in MACOS_ARCHES:
        folder = root / ("onetagger-" + platform)
        manifest = json.loads((folder / f"release-manifest-{platform}.json").read_bytes())
        identity = manifest.pop("macos_signing")
        hashes = manifest.pop("sha256")
        expected = provenance(version, os.environ["GITHUB_SHA"], os.environ["GITHUB_REPOSITORY"],
                              os.environ["GITHUB_RUN_ID"], platform)
        names = PACKAGES[platform] | {f"SHA256SUMS-{platform}.txt"}
        if manifest != expected or hashes != {n: sha256(folder / n) for n in names}:
            raise ValueError("This Mac input does not match the current Build")
        verify_macos_signing(folder, platform, version, identity)
    with tempfile.TemporaryDirectory() as tmp:
        payload = Path(tmp) / "OneTagger"
        prepare(root, payload)
        for name in (CLI_BINARY, APP):
            item = payload / name
            subprocess.run(["/usr/bin/codesign", "--force", "--sign", "-", "--timestamp=none", item],
                           check=True, timeout=90)
            subprocess.run(["/usr/bin/codesign", "--verify", "--strict", "--all-architectures", item],
                           check=True, timeout=60)
        for name in (CLI_BINARY, APP_BINARY):
            item = payload / name
            if set(slices(item.read_bytes())) != set(MINIMUM):
                raise ValueError("Expected two signed slices")
            for arch in MINIMUM:
                subprocess.run(["/usr/bin/codesign", "--display", "--arch", arch, item], check=True)
            result = subprocess.check_output([item, "--version"], text=True, timeout=20)
            if result.strip() != f"{item.name} {version}":
                raise ValueError("Unexpected version from universal binary")
        print("Both joined programs passed ad hoc signature and native version checks")


if __name__ == "__main__":
    main(Path(sys.argv[1]))

"""Read the identity of OneTagger's signed Mach-O executable on macOS."""

import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess


def architecture(binary: Path) -> str:
    arch = subprocess.check_output(["/usr/bin/lipo", "-archs", str(binary)], text=True).strip()
    if arch not in ("arm64", "x86_64"):
        raise ValueError(f"{binary}: expected a single arm64 or x86_64 slice, got {arch!r}")
    return arch


def signature_fields(report: str) -> dict:
    fields = {}
    for key in ("Identifier", "Signature", "CDHash"):
        values = re.findall(rf"^{key}=(.+)$", report, re.MULTILINE)
        if len(values) != 1:
            raise ValueError(f"Expected one {key} from codesign")
        fields[key] = values[0]
    if fields["Signature"] != "adhoc" or not re.fullmatch(r"[a-fA-F0-9]{40}", fields["CDHash"]):
        raise ValueError("Expected a valid ad-hoc Mach-O code signature")
    return {
        "identifier": fields["Identifier"],
        "signature": fields["Signature"],
        "cdhash": fields["CDHash"].lower(),
    }


def verified_identity(app: Path) -> dict:
    if not (app / "Contents/_CodeSignature/CodeResources").is_file():
        raise ValueError(f"{app}: missing signed bundle resources")
    subprocess.run(["/usr/bin/codesign", "--verify", "--deep", "--strict", "--verbose=2", str(app)],
                   check=True)
    report = subprocess.check_output(["/usr/bin/codesign", "--display", "--verbose=4", str(app)],
                                     stderr=subprocess.STDOUT, text=True)
    identity = signature_fields(report)
    binary = app / "Contents/MacOS/onetagger"
    identity["architecture"] = architecture(binary)
    digest = hashlib.sha256()
    with binary.open("rb") as source:
        for block in iter(lambda: source.read(1024 * 1024), b""):
            digest.update(block)
    identity["executable_sha256"] = digest.hexdigest()
    return identity


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("app", type=Path)
    parser.add_argument("output", type=Path, nargs="?", help="Write the JSON identity to this file")
    args = parser.parse_args()
    identity_json = json.dumps(verified_identity(args.app), indent=2, sort_keys=True)
    if args.output:
        args.output.write_text(identity_json + "\n", encoding="utf-8")
    else:
        print(identity_json)

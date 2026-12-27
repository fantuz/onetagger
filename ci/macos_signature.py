"""Read the identity of a signed OneTagger executable, app or disk image."""

import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess
import tempfile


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


def developer_fields(report: str, team: str, *, disk_image=False) -> dict:
    """Disk images require a timestamp but have no executable runtime."""
    fields = {}
    for key in ("Identifier", "TeamIdentifier", "Timestamp", "CDHash"):
        values = re.findall(rf"^{key}=(.+)$", report, re.MULTILINE)
        if len(values) != 1:
            raise ValueError(f"Expected one {key} from Developer ID signature")
        fields[key] = values[0]
    if (fields["TeamIdentifier"] != team or not re.fullmatch(r"[A-Z0-9]{10}", team)
            or not re.fullmatch(r"[a-fA-F0-9]{40}", fields["CDHash"])
            or not re.search(r"^Authority=Developer ID Application: ", report, re.MULTILINE)
            or (not disk_image and not re.search(
                r"^CodeDirectory .*flags=0x[0-9a-fA-F]+\([^)]*\bruntime\b", report, re.MULTILINE))):
        raise ValueError("Unexpected Developer ID Application signature")
    return {"identifier": fields["Identifier"], "signature": "developer-id", "team_id": team,
            "cdhash": fields["CDHash"].lower()}


def certificate_sha256(item: Path) -> str:
    """Hash the actual Developer ID leaf, independently on every verifying Mac."""
    with tempfile.TemporaryDirectory(prefix="OneTagger certificate ") as folder:
        subprocess.run(["/usr/bin/codesign", "--display", "--extract-certificates", str(item.absolute())],
                       cwd=folder, check=True, timeout=30)
        certificate = (Path(folder) / "codesign0").read_bytes()
        if not certificate:
            raise ValueError("Missing Developer ID leaf certificate")
        return hashlib.sha256(certificate).hexdigest()


def verified_identity(app: Path, team=None) -> dict:
    bundle = app.suffix == ".app" or app.is_dir()
    if bundle and not (app / "Contents/_CodeSignature/CodeResources").is_file():
        raise ValueError(f"{app}: missing signed bundle resources")
    verify = ["/usr/bin/codesign", "--verify", "--strict", "--verbose=2"]
    if bundle:
        verify.append("--deep")
    if team is not None:
        if not re.fullmatch(r"[A-Z0-9]{10}", team):
            raise ValueError("Invalid Apple team ID")
        verify.append('-R=anchor apple generic and certificate leaf[field.1.2.840.113635.100.6.1.13] exists '
                      f'and certificate leaf[subject.OU] = "{team}"')
    subprocess.run(verify + [str(app)], check=True)
    report = subprocess.check_output(["/usr/bin/codesign", "--display", "--verbose=4", str(app)],
                                     stderr=subprocess.STDOUT, text=True)
    if team is not None:
        identity = developer_fields(report, team, disk_image=app.suffix == ".dmg")
        identity["certificate_sha256"] = certificate_sha256(app)
        if app.suffix == ".dmg":
            return identity
    else:
        identity = signature_fields(report)
    binary = app / "Contents/MacOS/onetagger" if bundle else app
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

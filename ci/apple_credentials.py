"""Decode OneTagger's two base64 transport values in the private signing folder."""

import base64
import binascii
import os
from pathlib import Path
import sys


def decode(value, name):
    try:
        decoded = base64.b64decode("".join(value.splitlines()), validate=True)
    except (ValueError, binascii.Error):
        raise ValueError(f"Expected base64 for {name}") from None
    if not decoded:
        raise ValueError(f"Empty {name}")
    return decoded


def stage(directory, p12_value, p8_value):
    # Reject the wrong transport, double encoding and swapped inputs before
    # creating either file. security import and notarytool validate the keys.
    p12 = decode(p12_value, "APPLE_CERTIFICATE_P12")
    pem = decode(p8_value, "APPLE_API_KEY_P8")
    lines = pem.splitlines()
    if not p12.startswith(b"\x30"):
        raise ValueError("Expected a binary PKCS#12 container")
    if (len(lines) < 3 or lines[0] != b"-----BEGIN PRIVATE KEY-----"
            or lines[-1] != b"-----END PRIVATE KEY-----"):
        raise ValueError("Expected one PEM private key in APPLE_API_KEY_P8")
    try:
        body = b"".join(lines[1:-1]).decode("ascii")
    except UnicodeDecodeError:
        raise ValueError("Invalid PEM body") from None
    if not decode(body, "PEM body").startswith(b"\x30"):
        raise ValueError("Expected a PKCS#8 key")
    for name, data in (("identity.p12", p12), ("notary.p8", pem)):
        with (directory / name).open("xb") as output:
            output.write(data)


if __name__ == "__main__":
    os.umask(0o077)
    stage(Path(sys.argv[1]), os.environ["APPLE_CERTIFICATE_P12"], os.environ["APPLE_API_KEY_P8"])

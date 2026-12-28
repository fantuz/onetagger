"""Validate the release credential formats in memory without writing or logging them."""

import base64
import binascii
import os


def decode(value, name):
    try:
        decoded = base64.b64decode("".join(value.splitlines()), validate=True)
    except (ValueError, binascii.Error):
        raise ValueError(f"Expected base64 for {name}") from None
    if not decoded:
        raise ValueError(f"Empty {name}")
    return decoded


def validate(p12_value, p8_value):
    # Reject the wrong transport, double encoding and swapped inputs before
    # importing either credential. Apple tools validate the actual keys.
    p12 = decode(p12_value, "APPLE_CERTIFICATE_P12")
    pem = (p8_value.encode("utf-8") if p8_value.startswith("-----BEGIN PRIVATE KEY-----")
           else decode(p8_value, "APPLE_API_KEY_P8"))
    lines = pem.splitlines()
    if not p12.startswith(b"\x30"):
        raise ValueError("Expected a binary PKCS#12 container in APPLE_CERTIFICATE_P12")
    if (len(lines) < 3 or lines[0] != b"-----BEGIN PRIVATE KEY-----"
            or lines[-1] != b"-----END PRIVATE KEY-----"):
        raise ValueError("Expected one PEM private key in APPLE_API_KEY_P8")
    try:
        body = b"".join(lines[1:-1]).decode("ascii")
    except UnicodeDecodeError:
        raise ValueError("Invalid APPLE_API_KEY_P8 PEM body") from None
    if not decode(body, "APPLE_API_KEY_P8 PEM body").startswith(b"\x30"):
        raise ValueError("Expected a PKCS#8 key in APPLE_API_KEY_P8")


if __name__ == "__main__":
    try:
        validate(os.environ["APPLE_CERTIFICATE_P12"], os.environ["APPLE_API_KEY_P8"])
    except ValueError as exc:
        raise SystemExit(str(exc)) from None

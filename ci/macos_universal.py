"""Inspect the same native inputs and Universal 2 outputs on macOS and Linux."""

import hashlib
import json
import struct
import subprocess
import sys
import zipfile


MACOS_ARCHES = {"macos-intel": ("x86_64", 0x01000007), "macos-arm64": ("arm64", 0x0100000C)}
CPUS = {cpu: arch for arch, cpu in MACOS_ARCHES.values()}
MINIMUM = {"x86_64": "10.12", "arm64": "11.0"}
UNIVERSAL = "macos-universal"
APP_BINARY = "OneTagger.app/Contents/MacOS/onetagger"
CLI_BINARY = "onetagger-cli"
PLIST = "OneTagger.app/Contents/Info.plist"


def digest(data):
    return hashlib.sha256(data).hexdigest()


def thin_arch(data):
    if len(data) < 32:
        raise ValueError("Truncated Mach-O header")
    magic, cpu, _, kind = struct.unpack_from("<IIII", data)
    if magic != 0xFEEDFACF or cpu not in CPUS or kind != 2:
        raise ValueError("Expected a native 64-bit Mach-O executable")
    return CPUS[cpu]


def slices(data):
    """Reject mixed-up CPU headers, overlaps, extra slices and out-of-bounds ranges."""
    if len(data) < 8:
        raise ValueError("Truncated universal binary")
    magic, count = struct.unpack_from(">II", data)
    if magic not in (0xCAFEBABE, 0xCAFEBABF) or count != 2:
        raise ValueError("Expected a universal binary with exactly two slices")
    layout = struct.Struct(">IIIII" if magic == 0xCAFEBABE else ">IIQQII")
    end = 8 + count * layout.size
    if len(data) < end:
        raise ValueError("Truncated universal index")
    regions = []
    result = {}
    for pos in range(8, end, layout.size):
        cpu, subtype, offset, size, align, *reserved = layout.unpack_from(data, pos)
        if (cpu not in CPUS or CPUS[cpu] in result or offset < end or offset + size > len(data)
                or align > 30 or offset % (1 << align) or any(reserved)
                or any(offset < b and a < offset + size for a, b in regions)):
            raise ValueError("Invalid or overlapping universal slices")
        part = memoryview(data)[offset:offset + size]
        if thin_arch(part) != CPUS[cpu] or struct.unpack_from("<I", part, 8)[0] != subtype:
            raise ValueError("Universal index disagrees with Mach-O architecture")
        result[CPUS[cpu]] = digest(part)
        regions.append((offset, offset + size))
    return result


def read_plist(data):
    if len(data) > 1024 * 1024:
        raise ValueError("Oversized property list")
    if sys.platform == "darwin":
        # Avoid a dependency on the host Python's Expat extension on Tahoe.
        out = subprocess.check_output(["/usr/bin/plutil", "-convert", "json", "-o", "-", "-"], input=data)
        return json.loads(out)
    import plistlib
    return plistlib.loads(data)


def shared_plist(inputs):
    """Only the original minimum OS differs between native builds."""
    common = None
    for arch, minimum in MINIMUM.items():
        info = inputs[arch].copy()
        value = info.pop("LSMinimumSystemVersion", None)
        if (value not in (minimum, minimum + ".0") or "LSMinimumSystemVersionByArchitecture" in info
                or (common is not None and info != common)):
            raise ValueError("Native bundle properties or deployment targets disagree")
        common = info
    return dict(common, LSMinimumSystemVersion=MINIMUM["x86_64"], LSMinimumSystemVersionByArchitecture=MINIMUM)


def native_evidence(root):
    """Called only after verification of the four original Build manifests."""
    evidence = {}
    resources = None
    info = {}
    for platform, (arch, _) in MACOS_ARCHES.items():
        folder = root / ("onetagger-" + platform)
        manifest = (folder / f"release-manifest-{platform}.json").read_bytes()
        hashes = json.loads(manifest)["sha256"]
        app, cli = f"OneTagger-{platform}.zip", f"OneTagger-{platform}-cli.zip"
        inputs = {}
        for name, binary in ((app, APP_BINARY), (cli, CLI_BINARY)):
            with zipfile.ZipFile(folder / name) as archive:
                data = archive.read(binary)
                if thin_arch(data) != arch:
                    raise ValueError("Native input has the wrong Mach-O architecture")
                inputs[binary] = digest(data)
                if name == app:
                    info[arch] = read_plist(archive.read(PLIST))
                    files = {n: digest(archive.read("OneTagger.app/Contents/" + n))
                             for n in ("PkgInfo", "Resources/icon.icns")}
                    if resources is not None and resources != files:
                        raise ValueError("Native app resources differ")
                    resources = files
        evidence[arch] = {"manifest_sha256": digest(manifest), "input_sha256": {n: hashes[n] for n in (app, cli)},
                          "tested_sha256": inputs}
    return evidence, shared_plist(info), resources


def verify_join(payload, evidence):
    """Check both raw slices against the tested files before Developer ID signing."""
    for binary in (APP_BINARY, CLI_BINARY):
        actual = slices((payload / binary).read_bytes())
        expected = {arch: evidence[arch]["tested_sha256"][binary] for arch in MINIMUM}
        if actual != expected:
            raise ValueError("Joined executable differs from the tested native builds")


def join(paths, output):
    """Join on a Mac. Verify the result with both Apple's tools and the independent reader."""
    def run(*args):
        subprocess.run(["/usr/bin/lipo", *args], check=True, timeout=120)
    run("-create", *[paths[a] for a in MINIMUM], "-output", output)
    output.chmod(0o755)
    hashes = slices(output.read_bytes())
    for arch, native in paths.items():
        extracted = native.with_suffix(".extracted")
        run(output, "-thin", arch, "-output", extracted)
        if hashes[arch] != digest(native.read_bytes()) or extracted.read_bytes() != native.read_bytes():
            raise ValueError(f"lipo changed the tested {arch} executable")

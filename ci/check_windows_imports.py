"""Check that shipped Windows executables can use the static MSVC runtime."""

import argparse
import os
from pathlib import Path
import re
import subprocess


REDISTRIBUTABLE = re.compile(r"^(?:vcruntime|msvcp|msvcr|concrt|vccorlib|vcomp|vcamp|mfc[m]?)\d", re.IGNORECASE)
DLL_NAME = re.compile(r"^[ \t]+([A-Za-z0-9_.-]+\.dll)[ \t]*$", re.IGNORECASE | re.MULTILINE)


def check_imports(dumpbin: str, binary: Path) -> None:
    output = subprocess.check_output([dumpbin, "/IMPORTS", str(binary)], text=True, errors="replace")
    imports = sorted({name.lower() for name in DLL_NAME.findall(output)})
    if not imports:
        raise SystemExit(f"Could not read PE imports for {binary}")
    print(f"{binary.name} imports: {', '.join(imports)}", flush=True)
    dynamic = [name for name in imports if REDISTRIBUTABLE.match(name)]
    if dynamic:
        raise SystemExit(f"{binary} needs MSVC Redistributable DLLs: {', '.join(dynamic)}")


def check_opus_runtime(dumpbin: str, build: Path) -> None:
    # A mixed CRT can link without importing a Redistributable DLL. Inspect
    # the default library directives in the bundled Opus objects themselves.
    archives = sorted(build.glob("opusic-sys*/**/out/lib/opus.lib"))
    if not archives:
        raise SystemExit(f"Missing bundled opus.lib under {build}")
    for archive in archives:
        output = subprocess.check_output(
            [dumpbin, "/NOLOGO", "/DIRECTIVES", str(archive)], text=True, errors="replace"
        )
        runtimes = set(re.findall(r'/DEFAULTLIB:"?(LIBCMTD?|MSVCRTD?)\b', output.upper()))
        if runtimes != {"LIBCMT"}:
            raise SystemExit(f"{archive} expected LIBCMT, got {sorted(runtimes)}")
        print(f"{archive} uses the static MSVC runtime")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--opus-build", type=Path, help="Release build directory containing bundled Opus")
    parser.add_argument("binaries", type=Path, nargs="+")
    args = parser.parse_args()
    vswhere = Path(os.environ["ProgramFiles(x86)"]) / "Microsoft Visual Studio/Installer/vswhere.exe"
    tools = subprocess.check_output([
        str(vswhere), "-latest", "-products", "*", "-requires",
        "Microsoft.VisualStudio.Component.VC.Tools.x86.x64",
        "-find", r"VC\Tools\MSVC\**\bin\Hostx64\x64\dumpbin.exe",
    ], text=True).splitlines()
    if not tools:
        raise SystemExit("Visual Studio DUMPBIN is required to verify Windows executables")
    if args.opus_build is not None:
        check_opus_runtime(tools[0], args.opus_build)
    for binary in args.binaries:
        check_imports(tools[0], binary)


if __name__ == "__main__":
    main()

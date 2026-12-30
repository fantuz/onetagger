"""Choose the hosted runners a workflow run may use.

Draft pull requests run on Linux and Windows x86-64 runners only. macOS
runners and ARM runners or targets wait until the pull request is marked
ready for review. Pushes, ready pull requests and manual runs keep every
platform.

Usage in a workflow step: set PLATFORMS to a JSON list of matrix entries and
DRAFT to "true" or "false". The step writes `matrix={"include": [...]}` to
GITHUB_OUTPUT for `strategy.matrix: ${{ fromJSON(...) }}`.
"""
import json
import os
import re
import sys

ARM_TOKENS = {"arm", "arm64", "aarch64", "armv7", "armv8", "armhf"}


def scarce(entry):
    """True for a matrix entry that needs a macOS runner or an ARM runner or target."""
    if str(entry.get("os", "")).strip().lower().startswith("macos"):
        return True
    tokens = set()
    for value in entry.values():
        tokens.update(re.split(r"[^a-z0-9]+", str(value).lower()))
    return bool(tokens & ARM_TOKENS)


def select(platforms, draft):
    """Return (kept, skipped) matrix entries for this run."""
    if not isinstance(platforms, list) or not platforms or not all(isinstance(p, dict) for p in platforms):
        raise ValueError("PLATFORMS must be a non-empty JSON list of matrix entries")
    if not draft:
        return list(platforms), []
    kept = [p for p in platforms if not scarce(p)]
    skipped = [p for p in platforms if scarce(p)]
    if not kept:
        raise ValueError("A draft pull request would run no platform; keep a Linux or Windows x86-64 entry")
    return kept, skipped


def main(environ=os.environ):
    draft = environ.get("DRAFT", "").strip().lower()
    if draft not in ("true", "false"):
        raise SystemExit("DRAFT must be true or false")
    kept, skipped = select(json.loads(environ["PLATFORMS"]), draft == "true")
    matrix = json.dumps({"include": kept}, separators=(",", ":"))
    with open(environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as output:
        output.write(f"matrix={matrix}\n")
    label = lambda p: p.get("name") or p.get("os") or json.dumps(p)
    print("Platforms for this run: " + ", ".join(label(p) for p in kept))
    if skipped and environ.get("GITHUB_STEP_SUMMARY"):
        with open(environ["GITHUB_STEP_SUMMARY"], "a", encoding="utf-8") as summary:
            summary.write("### Draft pull request\n\nmacOS and ARM jobs were not started: "
                          + ", ".join(label(p) for p in skipped)
                          + ". Mark the pull request ready for review to run them.\n")


if __name__ == "__main__":
    try:
        main()
    except (ValueError, KeyError, json.JSONDecodeError) as error:
        sys.exit(f"Cannot select platforms: {error}")

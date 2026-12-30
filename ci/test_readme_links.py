"""README links, badge targets and headings must exist in the repository.

Badges and buttons are HTML inside the README, which GitHub does not check.
The published guide on GitHub Pages (gh-pages branch) also links to README
headings, so those anchors must keep working when the README changes.
"""
from pathlib import Path
import re
import subprocess
import unittest

ROOT = Path(__file__).resolve().parent.parent
# Headings that https://fantuz.github.io/onetagger/ links to.
GUIDE_ANCHORS = {"installing", "identify-and-check-a-local-audio-file"}


def slug(heading):
    """GitHub's anchor for a Markdown heading."""
    text = re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", heading.strip())
    text = re.sub(r"[^\w\- ]", "", text.lower())
    return text.replace(" ", "-")


def anchors(markdown):
    """Return the heading anchors of a Markdown document, numbering repeats."""
    found, counts, fenced = set(), {}, False
    for line in markdown.splitlines():
        if line.lstrip().startswith("```"):
            fenced = not fenced
            continue
        match = None if fenced else re.match(r"^#{1,6}\s+(.*?)\s*#*\s*$", line)
        if match:
            base = slug(match.group(1))
            count = counts.get(base, 0)
            counts[base] = count + 1
            found.add(base if count == 0 else f"{base}-{count}")
    return found


def link_targets(markdown):
    """Return every link and image target in Markdown and inline HTML."""
    targets = re.findall(r"\]\(\s*<?([^)\s>]+)>?(?:\s+\"[^\"]*\")?\s*\)", markdown)
    targets += re.findall(r"""\b(?:href|src)\s*=\s*['"]([^'"]+)['"]""", markdown)
    return targets


def broken_links(document, tracked):
    """List local links in `document` whose file or heading does not exist."""
    text = (ROOT / document).read_text(encoding="utf-8")
    problems = []
    for target in link_targets(text):
        if re.match(r"^[a-z][a-z0-9+.-]*:", target, re.IGNORECASE) or target.startswith("//"):
            continue
        path, _, fragment = target.partition("#")
        path = path.split("?")[0]
        if path:
            resolved = (ROOT / document).parent.joinpath(path).resolve()
            relative = resolved.relative_to(ROOT).as_posix() if resolved.is_relative_to(ROOT) else None
            if relative is None or not (relative in tracked or any(p.startswith(relative + "/") for p in tracked)):
                problems.append(f"{target}: no tracked file {path}")
                continue
        else:
            resolved = ROOT / document
        if fragment and resolved.suffix == ".md" and fragment not in anchors(resolved.read_text(encoding="utf-8")):
            problems.append(f"{target}: no heading #{fragment}")
    return problems


def tracked_files():
    output = subprocess.check_output(["git", "ls-files", "-z"], cwd=ROOT)
    return set(output.decode().split("\0")) - {""}


class ReadmeLinkTests(unittest.TestCase):
    def test_readme_links_badges_and_headings_exist(self):
        self.assertEqual(broken_links("README.md", tracked_files()), [])

    def test_published_guide_anchors_exist(self):
        found = anchors((ROOT / "README.md").read_text(encoding="utf-8"))
        self.assertEqual(sorted(GUIDE_ANCHORS - found), [])

    def test_slug_matches_github_headings(self):
        self.assertEqual(slug("macOS (Intel or Apple Silicon)"), "macos-intel-or-apple-silicon")
        self.assertEqual(slug("Read-only catalog lookup"), "read-only-catalog-lookup")
        self.assertEqual(slug("Developer ID and notarization"), "developer-id-and-notarization")
        self.assertEqual(slug("Files, providers and plugins"), "files-providers-and-plugins")
        self.assertEqual(anchors("## Notes\n```\n## Not a heading\n```\n## Notes\n"), {"notes", "notes-1"})

    def test_reports_missing_files_and_headings(self):
        sample = ROOT / "ci" / "readme-link-sample.md"
        sample.write_text("# Sample\n[ok](#sample) [gone](#missing)\n"
                          "<a href='../README.md#installing'>x</a> <img src='missing.png'>\n"
                          "[web](https://example.com/#nothing) [readme](../README.md#no-such-heading)\n",
                          encoding="utf-8")
        try:
            tracked = tracked_files() | {"ci/readme-link-sample.md"}
            self.assertEqual(broken_links("ci/readme-link-sample.md", tracked), [
                "#missing: no heading #missing",
                "../README.md#no-such-heading: no heading #no-such-heading",
                "missing.png: no tracked file missing.png",
            ])
        finally:
            sample.unlink()


if __name__ == "__main__":
    unittest.main()

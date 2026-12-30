"""Draft pull requests must not start any GitHub Actions job.

The checks read the workflow files with a small indentation reader so they need
only the Python standard library, like the other tests in this directory.
"""
from pathlib import Path
import re
import unittest

WORKFLOWS = Path(__file__).resolve().parent.parent / ".github" / "workflows"
PR_TYPES = ["opened", "synchronize", "reopened", "ready_for_review"]
GUARD = "github.event_name != 'pull_request' || !github.event.pull_request.draft"


def _block(lines, start, indent):
    """Return the lines nested deeper than `indent` after line `start`."""
    body = []
    for line in lines[start + 1:]:
        if line.strip() and not line.lstrip().startswith("#"):
            if len(line) - len(line.lstrip()) <= indent:
                break
        body.append(line)
    return body


def _children(lines, indent):
    """Map each `key:` at exactly `indent` spaces to its nested lines."""
    found = {}
    for i, line in enumerate(lines):
        match = re.match(r"^( *)([A-Za-z0-9_-]+):(.*)$", line)
        if match and len(match.group(1)) == indent:
            found[match.group(2)] = (match.group(3).strip(), _block(lines, i, indent))
    return found


def _value(inline, nested):
    """Return a scalar written inline or as a folded block (`>-`)."""
    if inline in (">", ">-", "|", "|-"):
        return " ".join(line.strip() for line in nested if line.strip())
    return inline


def draft_problems(text):
    """List the ways a workflow would use a runner for a draft pull request."""
    lines = text.splitlines()
    top = _children(lines, 0)
    triggers = _children(top.get("on", ("", []))[1], 2)
    if "pull_request" not in triggers:
        return []
    problems = []
    pr_options = _children(triggers["pull_request"][1], 4)
    types = pr_options.get("types", ("", []))[0]
    listed = [item.strip() for item in types.strip("[]").split(",") if item.strip()]
    if listed != PR_TYPES:
        problems.append(f"pull_request types must be [{', '.join(PR_TYPES)}], found {types or 'the default'}")
    for name, (_, body) in _children(top.get("jobs", ("", []))[1], 2).items():
        keys = _children(body, 4)
        condition = _value(*keys["if"]) if "if" in keys else ""
        root = "needs" not in keys
        gate = "always()" in condition or "!cancelled()" in condition
        if (root or gate) and GUARD not in condition:
            kind = "root job" if root else "job that runs after skipped needs"
            problems.append(f"{kind} {name} does not skip draft pull requests")
    return problems


class DraftPullRequestTests(unittest.TestCase):
    def test_every_pull_request_workflow_skips_drafts(self):
        checked = []
        for path in sorted(WORKFLOWS.glob("*.yml")):
            text = path.read_text(encoding="utf-8")
            with self.subTest(workflow=path.name):
                self.assertEqual(draft_problems(text), [])
            if "pull_request" in _children(_children(text.splitlines(), 0).get("on", ("", []))[1], 2):
                checked.append(path.name)
        # Fail loudly if the reader stops recognising the pull request workflows.
        self.assertTrue({"build.yml", "dependency-security.yml", "homebrew.yml",
                         "provider-pipeline.yml", "practice-links.yml"} <= set(checked), checked)

    def test_required_checks_gate_skips_drafts_but_still_runs_after_failures(self):
        text = (WORKFLOWS / "build.yml").read_text(encoding="utf-8")
        jobs = _children(_children(text.splitlines(), 0)["jobs"][1], 2)
        condition = _value(*_children(jobs["checks"][1], 4)["if"])
        self.assertEqual(condition, f"always() && ({GUARD})")

    def test_pushes_tags_schedules_and_manual_runs_are_not_filtered(self):
        for path in sorted(WORKFLOWS.glob("*.yml")):
            lines = path.read_text(encoding="utf-8").splitlines()
            for name, (_, body) in _children(_children(lines, 0).get("jobs", ("", []))[1], 2).items():
                keys = _children(body, 4)
                if "if" in keys and "pull_request.draft" in _value(*keys["if"]):
                    with self.subTest(workflow=path.name, job=name):
                        # The draft flag is read only after the event name says
                        # this run is for a pull request.
                        self.assertIn(GUARD, _value(*keys["if"]))

    def test_reader_reports_each_way_a_draft_could_use_a_runner(self):
        workflow = """name: Example
on:
  push:
    branches: [master]
  pull_request:
  workflow_dispatch:
jobs:
  first:
    runs-on: ubuntu-24.04
    steps: []
  second:
    needs: first
    runs-on: ubuntu-24.04
    steps: []
  gate:
    if: always()
    needs: [first, second]
    runs-on: ubuntu-24.04
    steps: []
"""
        self.assertEqual(draft_problems(workflow), [
            "pull_request types must be [opened, synchronize, reopened, ready_for_review], found the default",
            "root job first does not skip draft pull requests",
            "job that runs after skipped needs gate does not skip draft pull requests",
        ])

    def test_reader_accepts_a_guarded_workflow_with_a_folded_condition(self):
        workflow = f"""name: Example
on:
  pull_request:
    types: [opened, synchronize, reopened, ready_for_review]
    paths:
      - 'Formula/**'
jobs:
  first:
    # Comments between keys are ignored.
    if: >-
      {GUARD}
    runs-on: ubuntu-24.04
    steps: []
  second:
    needs: first
    runs-on: ubuntu-24.04
    steps: []
"""
        self.assertEqual(draft_problems(workflow), [])

    def test_workflows_without_pull_request_triggers_are_ignored(self):
        self.assertEqual(draft_problems("on:\n  push:\njobs:\n  a:\n    runs-on: x\n"), [])
        self.assertEqual(draft_problems("on:\n  pull_request_target:\n    types: [closed]\n"
                                        "jobs:\n  a:\n    runs-on: x\n"), [])


if __name__ == "__main__":
    unittest.main()

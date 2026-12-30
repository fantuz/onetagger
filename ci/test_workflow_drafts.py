"""Draft pull requests may use Linux and Windows x86-64 runners only.

The checks read the workflow files with a small indentation reader so they need
only the Python standard library, like the other tests in this directory.
"""
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile
import textwrap
import unittest

from draft_platforms import main as select_main, scarce, select

WORKFLOWS = Path(__file__).resolve().parent.parent / ".github" / "workflows"
PR_TYPES = ["opened", "synchronize", "reopened", "ready_for_review"]
GUARD = "github.event_name != 'pull_request' || !github.event.pull_request.draft"
DRAFT_FLAG = "${{ github.event_name == 'pull_request' && github.event.pull_request.draft }}"
PLANNED = re.compile(r"^\$\{\{\s*fromJSON\(needs\.([A-Za-z0-9_-]+)\.outputs\.([A-Za-z0-9_-]+)\)\s*\}\}$")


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
    """Map each `key:` at exactly `indent` spaces to (inline value, nested lines)."""
    found = {}
    for i, line in enumerate(lines):
        match = re.match(r"^( *)(- )?([A-Za-z0-9_-]+):(.*)$", line)
        if match and not match.group(2) and len(match.group(1)) == indent:
            found[match.group(3)] = (match.group(4).strip(), _block(lines, i, indent))
    return found


def _value(inline, nested):
    """Return a scalar written inline, quoted, folded (`>-`) or literal (`|`)."""
    if inline.startswith(">"):
        return " ".join(line.strip() for line in nested if line.strip())
    if inline.startswith("|"):
        return textwrap.dedent("\n".join(nested)).strip("\n") + "\n"
    if len(inline) > 1 and inline[0] == inline[-1] and inline[0] in "'\"":
        return inline[1:-1]
    return inline


def workflow(name):
    return _children((WORKFLOWS / name).read_text(encoding="utf-8").splitlines(), 0)


def jobs(top):
    return {name: _children(body, 4) for name, (_, body) in _children(top.get("jobs", ("", []))[1], 2).items()}


def triggers(top):
    return _children(top.get("on", ("", []))[1], 2)


def literal_runners(job):
    """Runner labels a job names without a matrix, or from a literal matrix."""
    runs_on = _value(*job["runs-on"]) if "runs-on" in job else ""
    if "${{" not in runs_on:
        return [runs_on] if runs_on else []
    matrix = _children(job.get("strategy", ("", []))[1], 6).get("matrix")
    if matrix is None or matrix[0]:
        return []
    labels = re.findall(r"^\s*-?\s*os:\s*(\S+)\s*$", "\n".join(matrix[1]), re.MULTILINE)
    inline = _children(matrix[1], 8).get("os", ("", []))[0]
    return labels + [item.strip() for item in inline.strip("[]").split(",") if item.strip()]


def steps_of(job):
    """Split a job's `steps:` list into one key map per step."""
    chunks = []
    for line in job.get("steps", ("", []))[1]:
        if line.startswith("      - "):
            chunks.append(["        " + line[8:]])
        elif chunks:
            chunks[-1].append(line)
    return [_children(chunk, 8) for chunk in chunks]


def planned_platforms(top, job):
    """The PLATFORMS list behind a `fromJSON(needs.<job>.outputs.<name>)` matrix."""
    matrix = _children(job.get("strategy", ("", []))[1], 6).get("matrix", ("", []))[0]
    found = PLANNED.match(matrix)
    if not found:
        return None
    planner = jobs(top)[found.group(1)]
    output = _value(*_children(planner["outputs"][1], 6)[found.group(2)])
    step_id = re.match(r"^\$\{\{\s*steps\.([A-Za-z0-9_-]+)\.outputs\.matrix\s*\}\}$", output).group(1)
    step = next(step for step in steps_of(planner) if _value(*step.get("id", ("", []))) == step_id)
    env = _children(step["env"][1], 10)
    assert _value(*step["run"]) == "python3 ci/draft_platforms.py", step["run"]
    assert _value(*env["DRAFT"]) == DRAFT_FLAG, env["DRAFT"]
    return json.loads(_value(*env["PLATFORMS"]))


def draft_problems(text, called=None):
    """List the ways a workflow could request a macOS or ARM runner for a draft."""
    top = _children(text.splitlines(), 0)
    if "pull_request" not in triggers(top):
        return []
    problems, limits_drafts = [], False
    for name, job in jobs(top).items():
        condition = _value(*job["if"]) if "if" in job else ""
        guarded = GUARD in condition
        limits_drafts |= guarded
        uses = _value(*job["uses"]) if "uses" in job else ""
        if uses.startswith("./") and called is not None:
            nested = draft_problems(called(uses), None) if not guarded else []
            problems += [f"{name} -> {problem}" for problem in nested]
            continue
        platforms = planned_platforms(top, job)
        if platforms is not None:
            limits_drafts = True
            if any(scarce(p) for p in select(platforms, True)[0]):
                problems.append(f"job {name} plans a macOS or ARM runner for drafts")
            continue
        runners = literal_runners(job)
        if "${{" in (_value(*job["runs-on"]) if "runs-on" in job else "") and not runners and not guarded:
            problems.append(f"job {name} chooses its runner in a way this test cannot read")
        if any(scarce({"os": label}) for label in runners) and not guarded:
            problems.append(f"job {name} requests a macOS or ARM runner for drafts")
    types = _children(triggers(top)["pull_request"][1], 4).get("types", ("", []))[0]
    listed = [item.strip() for item in types.strip("[]").split(",") if item.strip()]
    if limits_drafts and listed != PR_TYPES:
        problems.append(f"pull_request types must be [{', '.join(PR_TYPES)}], found {types or 'the default'}")
    return problems


def read_called(uses):
    return (WORKFLOWS.parent.parent / uses).read_text(encoding="utf-8")


class DraftPullRequestTests(unittest.TestCase):
    def test_no_pull_request_workflow_requests_mac_or_arm_runners_for_drafts(self):
        checked = []
        for path in sorted(WORKFLOWS.glob("*.yml")):
            text = path.read_text(encoding="utf-8")
            with self.subTest(workflow=path.name):
                self.assertEqual(draft_problems(text, read_called), [])
            if "pull_request" in triggers(_children(text.splitlines(), 0)):
                checked.append(path.name)
        # Fail loudly if the reader stops recognising the pull request workflows.
        self.assertTrue({"build.yml", "dependency-security.yml", "homebrew.yml",
                         "provider-pipeline.yml", "practice-links.yml"} <= set(checked), checked)

    def test_planned_matrices_keep_every_platform_outside_drafts(self):
        build = workflow("build.yml")
        native = planned_platforms(build, jobs(build)["build"])
        self.assertEqual([(p["name"], p["os"], p["artifact"]) for p in native], [
            ("Linux x64", "ubuntu-24.04", "linux-x64"), ("Windows x64", "windows-2022", "windows-x64"),
            ("macOS Intel", "macos-15-intel", "macos-intel"), ("macOS ARM64", "macos-26", "macos-arm64")])
        self.assertEqual(select(native, False)[0], native)
        self.assertEqual([p["artifact"] for p in select(native, True)[0]], ["linux-x64", "windows-x64"])
        pipeline = workflow("provider-pipeline.yml")
        scheduler = planned_platforms(pipeline, jobs(pipeline)["scheduler"])
        self.assertEqual([p["os"] for p in select(scheduler, False)[0]], ["ubuntu-24.04", "windows-2022", "macos-15-intel"])
        self.assertEqual([p["os"] for p in select(scheduler, True)[0]], ["ubuntu-24.04", "windows-2022"])

    def test_linux_only_workflows_keep_their_default_triggers(self):
        for name in ("dependency-security.yml", "practice-links.yml"):
            with self.subTest(workflow=name):
                options = _children(triggers(workflow(name))["pull_request"][1], 4)
                self.assertNotIn("types", options)
                self.assertTrue(all("if" not in job for job in jobs(workflow(name)).values()))

    def run_gate(self, draft, **results):
        build = workflow("build.yml")
        gate = jobs(build)["checks"]
        self.assertEqual(_value(*gate["if"]), "always()")
        script = _value(*steps_of(gate)[0]["run"])
        env = {"FRONTEND": "success", "UI": "success", "LOCALIZATION": "success", "BUILD": "success",
               "MACOS_COMPATIBILITY": "success", "RELEASE_ASSETS": "success", "DRAFT": draft}
        env.update(results)
        with tempfile.NamedTemporaryFile() as summary:
            env.update(PATH=os.environ["PATH"], GITHUB_STEP_SUMMARY=summary.name)
            result = subprocess.run(["bash", "-e", "-c", script], env=env, capture_output=True, text=True)
            return result.returncode, Path(summary.name).read_text()

    def test_required_checks_pass_for_a_complete_draft_and_fail_on_missing_platforms(self):
        mac_skipped = {"MACOS_COMPATIBILITY": "skipped", "RELEASE_ASSETS": "skipped"}
        self.assertEqual(self.run_gate("false"), (0, ""))
        code, summary = self.run_gate("true", **mac_skipped)
        self.assertEqual(code, 0)
        self.assertIn("ready for review", summary)
        # Outside drafts the macOS check and release assets are required.
        self.assertNotEqual(self.run_gate("false", **mac_skipped)[0], 0)
        self.assertNotEqual(self.run_gate("false", RELEASE_ASSETS="skipped")[0], 0)
        # In a draft every Linux and Windows job must still pass.
        for job in ("FRONTEND", "UI", "LOCALIZATION", "BUILD"):
            with self.subTest(job=job):
                self.assertNotEqual(self.run_gate("true", **mac_skipped, **{job: "failure"})[0], 0)
                self.assertNotEqual(self.run_gate("true", **mac_skipped, **{job: "skipped"})[0], 0)
        # A draft whose macOS jobs failed or ran unexpectedly is not accepted either.
        self.assertNotEqual(self.run_gate("true", MACOS_COMPATIBILITY="failure", RELEASE_ASSETS="skipped")[0], 0)
        self.assertNotEqual(self.run_gate("true")[0], 0)

    def test_mac_jobs_with_fixed_runners_skip_drafts(self):
        build = jobs(workflow("build.yml"))
        for name in ("macos-compatibility", "release-assets"):
            self.assertEqual(_value(*build[name]["if"]), GUARD)
        self.assertEqual(_value(*jobs(workflow("homebrew.yml"))["source-install"]["if"]), GUARD)

    def test_reader_reports_each_way_a_draft_could_use_a_mac_runner(self):
        text = """name: Example
on:
  pull_request:
jobs:
  linux:
    runs-on: ubuntu-24.04
  mac:
    runs-on: macos-15
  matrix:
    runs-on: ${{ matrix.os }}
    strategy:
      matrix:
        os: [ubuntu-24.04, macos-15-intel]
  arm:
    runs-on: ubuntu-24.04-arm
  guarded:
    if: github.event_name != 'pull_request' || !github.event.pull_request.draft
    runs-on: macos-26
  computed:
    runs-on: ${{ inputs.runner }}
"""
        self.assertEqual(draft_problems(text), [
            "job mac requests a macOS or ARM runner for drafts",
            "job matrix requests a macOS or ARM runner for drafts",
            "job arm requests a macOS or ARM runner for drafts",
            "job computed chooses its runner in a way this test cannot read",
            "pull_request types must be [opened, synchronize, reopened, ready_for_review], found the default",
        ])

    def test_reader_follows_planned_matrices_and_reusable_workflows(self):
        text = f"""on:
  pull_request:
    types: [opened, synchronize, reopened, ready_for_review]
jobs:
  plan:
    runs-on: ubuntu-24.04
    outputs:
      matrix: ${{{{ steps.platforms.outputs.matrix }}}}
    steps:
      - name: Select
        id: platforms
        env:
          DRAFT: {DRAFT_FLAG}
          PLATFORMS: '[{{"os": "windows-2022"}}, {{"os": "macos-26"}}]'
        run: python3 ci/draft_platforms.py
  native:
    needs: plan
    runs-on: ${{{{ matrix.os }}}}
    strategy:
      matrix: ${{{{ fromJSON(needs.plan.outputs.matrix) }}}}
  nested:
    uses: ./called.yml
"""
        called = "on:\n  pull_request:\njobs:\n  mac:\n    runs-on: macos-15\n"
        self.assertEqual(draft_problems(text, lambda _: called), ["nested -> job mac requests a macOS or ARM runner for drafts"])


class PlatformSelectionTests(unittest.TestCase):
    def test_mac_and_arm_entries_are_scarce(self):
        for entry in [{"os": "macos-15"}, {"os": "macos-26"}, {"os": "macos-15-intel"}, {"os": "macOS-latest"},
                      {"os": "ubuntu-24.04-arm"}, {"os": "windows-11-arm"}, {"os": "ubuntu-24.04", "target": "aarch64-unknown-linux-gnu"},
                      {"os": "ubuntu-24.04", "arch": "arm64"}, {"name": "Linux ARMv7", "os": "ubuntu-24.04"}]:
            with self.subTest(entry=entry):
                self.assertTrue(scarce(entry))
        for entry in [{"os": "ubuntu-24.04"}, {"os": "windows-2022", "name": "Windows x64"},
                      {"os": "ubuntu-24.04", "name": "Warm cache", "arch": "x86_64"}]:
            with self.subTest(entry=entry):
                self.assertFalse(scarce(entry))

    def test_selection_and_outputs(self):
        platforms = [{"name": "Linux x64", "os": "ubuntu-24.04"}, {"name": "macOS ARM64", "os": "macos-26"}]
        with tempfile.TemporaryDirectory() as directory:
            output, summary = Path(directory, "output"), Path(directory, "summary")
            env = {"PLATFORMS": json.dumps(platforms), "GITHUB_OUTPUT": str(output), "GITHUB_STEP_SUMMARY": str(summary)}
            select_main(env | {"DRAFT": "true"})
            select_main(env | {"DRAFT": "false"})
            self.assertEqual(output.read_text().splitlines(), [
                'matrix={"include":[{"name":"Linux x64","os":"ubuntu-24.04"}]}',
                "matrix=" + json.dumps({"include": platforms}, separators=(",", ":"))])
            self.assertIn("macOS ARM64", summary.read_text())
            with self.assertRaises(SystemExit):
                select_main(env | {"DRAFT": ""})
        with self.assertRaises(ValueError):
            select([{"os": "macos-15"}], True)
        with self.assertRaises(ValueError):
            select([], False)


if __name__ == "__main__":
    unittest.main()

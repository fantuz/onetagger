"""Release and Git Data API fixtures for the Homebrew pin workflow."""

import base64
import unittest
from unittest.mock import Mock
from urllib.error import HTTPError

import homebrew_pin as pin

SOURCE = "a" * 40
BASE = "b" * 40
BRANCH = "automation/homebrew-v1.10.0"
DECL = '  url "https://github.com/fantuz/onetagger.git", tag: "v1.2.0", revision: "' + BASE + '"\n'
FORMULA = DECL + '  revision 1\n  resource "example" do\n    revision 1\n  end\n'


def contents(text):
    return {"encoding": "base64", "content": base64.b64encode(text.encode()).decode()}


class PinTests(unittest.TestCase):
    def setUp(self):
        self.release = {"tag_name": "v1.10.0", "target_commitish": SOURCE, "draft": False, "prerelease": False,
                        "published_at": "2026-11-01", "body": f"<!-- onetagger-release:{SOURCE} -->"}
        self.candidate = {"parents": [{"sha": BASE}], "tree": {"sha": "expected tree"}}
        self.responses = {
            "branches/master": {"commit": {"sha": BASE, "commit": {"tree": {"sha": "base tree"}}}},
            "releases?per_page=100&page=1": [self.release],
            "releases/tags/v1.10.0": self.release,
            "git/ref/tags/v1.10.0": {"object": {"type": "tag", "sha": "annotated"}},
            "git/tags/annotated": {"object": {"type": "commit", "sha": SOURCE}},
            f"contents/VERSION?ref={SOURCE}": contents("1.10.0\n"),
            f"contents/VERSION?ref={BASE}": contents("1.11.0\n"),
            f"contents/Formula/onetagger.rb?ref={BASE}": contents(FORMULA),
            f"compare/{SOURCE}...{BASE}": {"status": "ahead"},
            "git/commits/candidate": self.candidate,
        }
        self.writes = []

    def api(self, path, method="GET", data=None):
        if method == "GET":
            if path == "git/ref/heads/" + BRANCH and path not in self.responses:
                raise HTTPError(path, 404, "Not Found", {}, None)
            return self.responses[path]
        self.assertEqual(method, "POST")
        self.writes.append((path, data))
        if path == "git/trees":
            return {"sha": "expected tree"}
        if path == "git/commits":
            return {"sha": "candidate"}
        self.assertEqual((path, data), ("git/refs", {"ref": "refs/heads/" + BRANCH, "sha": "candidate"}))
        self.responses["git/ref/heads/" + BRANCH] = {"object": {"sha": "candidate"}}

    def test_selects_highest_published_version_across_pages(self):
        preview = {**self.release, "tag_name": "v99.0.0", "prerelease": True}
        api = Mock(side_effect=[[preview] * 100, [self.release, {**preview, "draft": True, "prerelease": False},
                               {**self.release, "tag_name": "v1.9.0"}, {**self.release, "tag_name": "nightly"}]])
        self.assertEqual(pin.newest_version(api), "1.10.0")

    def test_rejects_draft_preview_moved_tag_and_mismatched_version(self):
        for changes in [{"draft": True}, {"prerelease": True}, {"published_at": None}, {"body": ""},
                        {"target_commitish": "master"}, {"tag_name": "v1.2.0"}]:
            with self.subTest(changes=changes):
                self.responses["releases/tags/v1.10.0"] = {**self.release, **changes}
                with self.assertRaises(ValueError):
                    pin.published_source(self.api, "1.10.0")
        self.responses["releases/tags/v1.10.0"] = self.release
        self.responses["git/tags/annotated"]["object"]["sha"] = BASE
        with self.assertRaisesRegex(ValueError, "release source"):
            pin.published_source(self.api, "1.10.0")
        self.responses["git/tags/annotated"]["object"]["sha"] = SOURCE
        self.responses[f"contents/VERSION?ref={SOURCE}"] = contents("1.2.0")
        with self.assertRaisesRegex(ValueError, "VERSION"):
            pin.published_source(self.api, "1.10.0")

    def test_change_resets_only_recipe_revision_and_refuses_repin_or_rollback(self):
        target = pin.updated_formula(FORMULA, "1.10.0", SOURCE)
        self.assertEqual(target, FORMULA.replace("v1.2.0", "v1.10.0").replace(BASE, SOURCE).replace("  revision 1\n", "", 1))
        self.assertEqual(pin.updated_formula(FORMULA, "1.2.0", BASE), FORMULA)
        for version in ("1.2.0", "1.1.0"):
            with self.assertRaises(ValueError):
                pin.updated_formula(FORMULA, version, SOURCE)

    def test_preview_and_already_current_make_no_writes(self):
        self.assertIn("Dry run", pin.prepare(self.api, "master", False)[1])
        self.responses[f"contents/Formula/onetagger.rb?ref={BASE}"] = contents(pin.updated_formula(FORMULA, "1.10.0", SOURCE))
        self.assertIn("already pins", pin.prepare(self.api, "master", True)[1])
        self.responses[f"compare/{SOURCE}...{BASE}"] = {"status": "diverged"}
        with self.assertRaisesRegex(ValueError, "history"):
            pin.prepare(self.api, "master", True)
        self.assertEqual(self.writes, [])

    def test_creates_one_formula_commit_and_reuses_it_after_unrelated_change(self):
        output, _ = pin.prepare(self.api, "master", True)
        self.assertEqual(output, {"base": "master", "branch": BRANCH, "tag": "v1.10.0"})
        self.assertEqual([path for path, _ in self.writes], ["git/trees", "git/commits", "git/refs"])
        self.assertEqual(self.writes[0][1], {"base_tree": "base tree", "tree": [{"path": "Formula/onetagger.rb",
                         "mode": "100644", "type": "blob", "content": pin.updated_formula(FORMULA, "1.10.0", SOURCE)}]})
        self.assertEqual(self.writes[1][1]["parents"], [BASE])
        self.writes.clear()
        self.assertEqual(pin.prepare(self.api, "master", True)[0], output)
        self.candidate["parents"] = [{"sha": "older"}]
        self.responses[f"compare/older...{BASE}"] = {"status": "ahead"}
        self.responses["contents/Formula/onetagger.rb?ref=older"] = contents(FORMULA)
        self.responses["git/commits/older"] = {"tree": {"sha": "older tree"}}
        self.assertEqual(pin.prepare(self.api, "master", True)[0], output)
        self.assertEqual([path for path, _ in self.writes], ["git/trees", "git/trees"])
        self.assertEqual(self.writes[-1][1]["base_tree"], "older tree")
        self.candidate["tree"]["sha"] = "unrelated changes"
        with self.assertRaisesRegex(ValueError, "existing candidate differs"):
            pin.prepare(self.api, "master", True)
        self.responses["contents/Formula/onetagger.rb?ref=older"] = contents(FORMULA + "# local change")
        with self.assertRaisesRegex(ValueError, "existing candidate differs"):
            pin.prepare(self.api, "master", True)
        self.assertEqual([path for path, _ in self.writes], ["git/trees"] * 3)

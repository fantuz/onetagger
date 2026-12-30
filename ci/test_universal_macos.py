"""Universal release checks. Synthetic executable bytes are never run."""

import copy
import os
from pathlib import Path
import struct
import tempfile
import unittest
from unittest.mock import patch

import macos_universal as universal
import notarize_macos
import release
from test_release import FakeGitHub, PARENT, REPO, RUN, SOURCE, VERSION, fat, make_artifacts, thin


class UniversalTests(unittest.TestCase):
    def test_tag_push_selects_only_the_matching_successful_build(self):
        api = FakeGitHub()
        env = dict(GITHUB_SHA=SOURCE, GITHUB_REF="refs/tags/v" + VERSION, GITHUB_REF_PROTECTED="true",
                   GITHUB_EVENT_NAME="push", GITHUB_REPOSITORY=REPO, RELEASE_DEFAULT_BRANCH="master",
                   AUTOMATIC_RELEASE="true")
        with tempfile.TemporaryDirectory() as tmp:
            output = Path(tmp) / "outputs"
            with (patch.dict(os.environ, dict(env, GITHUB_OUTPUT=str(output)), clear=True),
                  patch.object(release, "GitHub", return_value=api),
                  patch.object(release, "checked_version", return_value=VERSION),
                  patch.object(release, "summary"), patch("sys.argv", ["release.py", "plan"])):
                for wrong in (None, {"type": "commit", "sha": PARENT}):
                    api.tag = wrong
                    with self.assertRaises(ValueError):
                        release.main()
                api.tag = {"type": "commit", "sha": SOURCE}
                for name, value in (("GITHUB_SHA", PARENT), ("GITHUB_REF_PROTECTED", "false"),
                                    ("GITHUB_REF", "refs/heads/master"), ("GITHUB_REF", "refs/tags/v1.0.0")):
                    with patch.dict(os.environ, {name: value}), self.assertRaises(ValueError):
                        release.main()
                self.assertFalse(output.exists())
                release.main()
                self.assertIn("run_id=" + RUN, output.read_text())
                self.assertIn("source=" + SOURCE, output.read_text())
                self.assertFalse(api.writes)

    def test_both_header_widths_exact_slices(self):
        for magic in (0xCAFEBABE, 0xCAFEBABF):
            actual = universal.slices(fat(fmt=magic))
            self.assertEqual(actual, {a: universal.digest(thin(a)) for a in universal.MINIMUM})

    def test_reject_truncated_extra_overlapping_or_substituted_slices(self):
        data = fat()
        for bad in (b"", thin("arm64"), data[:16], data[:-1]):
            with self.assertRaises(ValueError):
                universal.slices(bad)
        for offset, value in ((4, 3), (8, 12), (16, 0), (20, 0), (24, 100), (28, 0x01000007),
                              (32, 3), (36, 48), (40, 0xffffffff), (48, 0)):
            changed = bytearray(data)
            struct.pack_into(">I", changed, offset, value)
            with self.subTest(offset=offset), self.assertRaises(ValueError):
                universal.slices(changed)

    def test_join_rechecks_developer_id_inputs_independently(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            make_artifacts(root)
            evidence, info, _ = universal.native_evidence(root)
            payload = root / "joined"
            for binary, label in ((universal.APP_BINARY, b"app"), (universal.CLI_BINARY, b"cli")):
                item = payload / binary
                item.parent.mkdir(exist_ok=True, parents=True)
                item.write_bytes(fat(label))
            import plistlib
            (payload / universal.PLIST).write_bytes(plistlib.dumps(info))
            for resource in ("PkgInfo", "Resources/icon.icns"):
                item = payload / "OneTagger.app/Contents" / resource
                item.parent.mkdir(exist_ok=True, parents=True)
                item.write_bytes(b"fixture")
            self.assertEqual(notarize_macos.check_payload(root, payload), evidence)
            for path in (universal.CLI_BINARY, universal.APP_BINARY, "OneTagger.app/Contents/PkgInfo", "extra"):
                with self.subTest(item=path):
                    item = payload / path
                    original = item.read_bytes() if item.exists() else None
                    item.write_bytes(fat(b"changed"))
                    with self.assertRaises(ValueError):
                        notarize_macos.check_payload(root, payload)
                    if original is None:
                        item.unlink()
                    else:
                        item.write_bytes(original)

    def test_join_verifies_lipo_output_and_extractions(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            inputs = {arch: root / arch for arch in universal.MINIMUM}
            for arch, item in inputs.items():
                item.write_bytes(thin(arch))
            output = root / "joined"

            def lipo(args, **kwargs):
                self.assertEqual(args[0], "/usr/bin/lipo")
                target = args[-1]
                target.write_bytes(fat() if "-create" in args else thin(args[3]))

            with patch.object(universal.subprocess, "run", side_effect=lipo):
                universal.join(inputs, output)
                inputs["arm64"].write_bytes(thin("arm64", b"different"))
                with self.assertRaises(ValueError):
                    universal.join(inputs, output)

    def test_compatible_per_cpu_minima_only(self):
        native = {a: {"LSMinimumSystemVersion": v, "CFBundleVersion": "1"} for a, v in universal.MINIMUM.items()}
        info = universal.shared_plist(native)
        self.assertEqual(info["LSMinimumSystemVersionByArchitecture"], universal.MINIMUM)
        self.assertEqual(info["LSMinimumSystemVersion"], "10.12")
        for key, value in (("LSMinimumSystemVersion", "15.0"), ("CFBundleVersion", "2"),
                           ("LSMinimumSystemVersionByArchitecture", {})):
            changed = copy.deepcopy(native)
            changed["arm64"][key] = value
            with self.subTest(key=key), self.assertRaises(ValueError):
                universal.shared_plist(changed)

    def test_package_inputs_match_the_version_and_tag_workflow(self):
        root = Path(__file__).resolve().parents[1]
        workflow = (root / ".github/workflows/release.yml").read_text(encoding="utf-8")
        self.assertIn("tags: ['v*']", workflow)
        self.assertNotIn("workflow_run:", workflow)
        self.assertIn("github.ref_protected", workflow)
        self.assertIn("PLATFORM: macos-universal", workflow)
        self.assertEqual(workflow.count("environment: apple-signing"), 1)
        for image in ("macos-15-intel", "macos-15", "macos-26"):
            self.assertIn("{runner: " + image + ",", workflow)

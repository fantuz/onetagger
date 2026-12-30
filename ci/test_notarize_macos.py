"""Exercise the protected release boundary offline with synthetic archives."""

import hashlib
import json
import os
from pathlib import Path
import stat
import tempfile
import unittest
from unittest.mock import patch
from uuid import uuid4
import zipfile

import macos_signature
import notarize_macos as signing
import release
from test_release import FakeGitHub, PARENT, REPO, RUN, SOURCE, VERSION, make_artifacts


class SigningTests(unittest.TestCase):
    def test_keychain_and_selected_identity_are_checked(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder).resolve() / "fixture.keychain-db"
            path.touch()
            env = dict(APPLE_KEYCHAIN=str(path), APPLE_SIGN_ID="a" * 40, APPLE_TEAM_ID="A012345678")
            with patch.dict(os.environ, env):
                self.assertEqual(signing.signing_environment(), (path, "a" * 40, "A012345678"))
                for name, bad in (("APPLE_KEYCHAIN", "relative"), ("APPLE_KEYCHAIN", str(path.parent)),
                                  ("APPLE_SIGN_ID", "bad"), ("APPLE_TEAM_ID", "team")):
                    with patch.dict(os.environ, {name: bad}), self.assertRaises(ValueError):
                        signing.signing_environment()

    def test_verify_requires_the_selected_leaf_and_checks_every_architecture(self):
        with patch.object(macos_signature.subprocess, "run", side_effect=RuntimeError) as run:
            with self.assertRaises(RuntimeError):
                macos_signature.verified_identity(Path("cli"), "A012345678", fingerprint="b" * 40)
            args = run.call_args.args[0]
            self.assertIn("--all-architectures", args)
            self.assertIn('certificate leaf = H"' + "b" * 40 + '"', args[-2])
            self.assertIn('subject.OU] = "A012345678"', args[-2])
            self.assertIn("1.2.840.113635.100.6.1.13", args[-2])

    def test_archive_size_and_entry_limits_apply_before_extraction(self):
        from release_tools import checked_files
        from unittest.mock import Mock
        archive = Mock()
        entry = zipfile.ZipInfo("onetagger-cli")
        entry.file_size = 512 * 1024 * 1024 + 1
        archive.infolist.return_value = [entry]
        with self.assertRaisesRegex(ValueError, "oversized"):
            checked_files(archive, {"onetagger-cli"})
        entry.file_size = 32
        archive.infolist.return_value = [entry, entry]
        with self.assertRaisesRegex(ValueError, "Too many"):
            checked_files(archive, {"onetagger-cli"})

    def test_each_build_input_checked_before_signing(self):
        with tempfile.TemporaryDirectory() as tmp:
            files = Path(tmp)
            make_artifacts(files)
            for platform, (arch, _) in signing.MACOS_ARCHES.items():
                directory = files / ("onetagger-" + platform)
                manifest = directory / f"release-manifest-{platform}.json"
                identity = json.loads(manifest.read_text())["macos_signing"]
                with (self.subTest(platform=platform),
                      patch.object(signing, "verified_identity", return_value=identity) as check,
                      patch.object(signing, "architecture", return_value=arch) as cpu):
                    app, cli, source = signing.stage_pair(platform, directory, files / platform)
                    self.assertTrue(app.is_dir() and cli.is_file())
                    self.assertEqual(source, manifest)
                    check.assert_called_once_with(app)
                    cpu.assert_called_once_with(cli)
                    cpu.return_value = "other"
                    with self.assertRaisesRegex(ValueError, "input identity"):
                        signing.stage_pair(platform, directory, files / (platform + "-changed"))

    @patch("macos_signature.subprocess.run")
    def test_fingerprint_comes_from_leaf_and_temporary_files_are_removed(self, run):
        def extract(args, *, cwd, check, timeout):
            self.assertTrue(check)
            self.assertEqual(args[:3], ["/usr/bin/codesign", "--display", "--extract-certificates"])
            self.assertTrue(Path(args[3]).is_absolute())
            (Path(cwd) / "codesign0").write_bytes(b"leaf")
            (Path(cwd) / "codesign1").write_bytes(b"issuer")
        run.side_effect = extract
        self.assertEqual(macos_signature.certificate_sha256(Path("OneTagger.app")),
                         hashlib.sha256(b"leaf").hexdigest())
        self.assertFalse(Path(run.call_args.kwargs["cwd"]).exists())

    def test_developer_identity_requires_secure_timestamp_team_and_runtime(self):
        report = (f"Identifier={signing.BUNDLE_ID}\nCodeDirectory v=20500 size=1397 flags=0x10000(runtime)\n"
                  "Authority=Developer ID Application: Example (A012345678)\nTimestamp=Dec 18, 2026\n"
                  "TeamIdentifier=A012345678\nCDHash=" + "a" * 40 + "\n")
        identity = macos_signature.developer_fields(report, "A012345678")
        self.assertEqual(identity["signature"], "developer-id")
        self.assertEqual(identity["identifier"], signing.BUNDLE_ID)
        for field in ("Timestamp", "runtime", "Developer ID Application", "TeamIdentifier", "CDHash"):
            with self.subTest(field=field), self.assertRaises(ValueError):
                macos_signature.developer_fields(report.replace(field, "absent"), "A012345678")
        with self.assertRaises(ValueError):
            macos_signature.developer_fields(report, "B012345678")
        with self.assertRaises(ValueError):
            macos_signature.signature_fields(report)

    @patch("notarize_macos.run")
    def test_hardened_timestamped_signing_and_apple_events_only_for_app(self, run):
        for app in (False, True):
            signing.sign("item", "temporary", "fingerprint", app=app)
            command = run.call_args.args
            self.assertIn("runtime", command)
            self.assertIn("--timestamp", command)
            self.assertEqual("--entitlements" in command, app)
            self.assertEqual(signing.BUNDLE_ID + ".cli" in command, not app)
            self.assertNotIn("--deep", command)

    @patch("notarize_macos.run")
    @patch("notarize_macos.subprocess.check_output")
    def test_submission_must_have_a_real_uuid_and_final_acceptance(self, output, _run):
        identifier = str(uuid4())
        for status in ("Invalid", "In Progress", "Rejected", "Accepted"):
            output.return_value = json.dumps({"id": identifier, "status": status})
            with self.subTest(status=status), patch("builtins.print"):
                if status == "Accepted":
                    self.assertEqual(signing.submit(Path("payload"), "temporary"), identifier)
                else:
                    with self.assertRaises(ValueError):
                        signing.submit(Path("payload"), "temporary")
        self.assertIn("onetagger-notary", output.call_args.args[0])
        for invalid in (None, "", "00000000-0000-0000-0000-000000000000"):
            output.return_value = json.dumps({"id": invalid, "status": "Accepted"})
            with self.assertRaises(ValueError):
                signing.submit(Path("payload"), "temporary")

    def test_archive_rejects_hidden_extras_directories_links_and_missing_tickets(self):
        from release_tools import APP_FILES, STAPLED_FILES, checked_files
        with tempfile.TemporaryDirectory() as tmp:
            archive = Path(tmp) / "app.zip"
            for extra, mode in (("__MACOSX/extra", stat.S_IFREG), ("../", stat.S_IFDIR),
                                ("OneTagger.app/Contents/Frameworks/unexpected", stat.S_IFREG),
                                ("OneTagger.app/Contents/", stat.S_IFLNK)):
                with zipfile.ZipFile(archive, "w") as package:
                    for name in STAPLED_FILES:
                        package.writestr(name, b"fixture")
                    entry = zipfile.ZipInfo(extra)
                    entry.external_attr = (mode | 0o755) << 16
                    package.writestr(entry, b"" if extra.endswith("/") else b"test")
                with self.subTest(extra=extra), zipfile.ZipFile(archive) as package, self.assertRaises(ValueError):
                    checked_files(package, STAPLED_FILES)
            for absent in ("Contents/CodeResources", "Contents/_CodeSignature/CodeResources"):
                with zipfile.ZipFile(archive, "w") as package:
                    for name in STAPLED_FILES - {"OneTagger.app/" + absent}:
                        package.writestr(name, b"fixture")
                with zipfile.ZipFile(archive) as package:
                    with self.assertRaises(ValueError):
                        checked_files(package, STAPLED_FILES)
                    if absent == "Contents/CodeResources":
                        checked_files(package, APP_FILES)

    def test_staging_only_copies_expected_regular_executable(self):
        with tempfile.TemporaryDirectory() as tmp:
            archive = Path(tmp) / "cli.zip"
            payload = Path(tmp) / "payload"
            for name, mode in [("../bad", stat.S_IFREG), ("onetagger-cli", stat.S_IFLNK)]:
                with zipfile.ZipFile(archive, "w") as package:
                    entry = zipfile.ZipInfo(name)
                    entry.external_attr = (mode | 0o755) << 16
                    package.writestr(entry, b"fixture")
                with self.assertRaises(ValueError):
                    signing.unpack_build(archive, {"onetagger-cli"}, payload)
                self.assertFalse(payload.exists())
            with zipfile.ZipFile(archive, "w") as package:
                package.writestr("onetagger-cli", b"fixture")
            signing.unpack_build(archive, {"onetagger-cli"}, payload)
            self.assertEqual((payload / "onetagger-cli").read_bytes(), b"fixture")


class SigningSourceTests(unittest.TestCase):
    def setUp(self):
        self.github = FakeGitHub()
        self.github.tag = {"type": "commit", "sha": SOURCE}
        self.plan, _ = release.plan_release(self.github, RUN, REPO, "master")
        self.origin = {"id": 123, "head_sha": SOURCE}
        self.artifact = {"id": 1234, "name": f"onetagger-signed-{RUN}-1", "expired": False,
                         "workflow_run": self.origin}
        self.run = dict(self.origin, head_repository={"full_name": REPO}, head_branch="v" + VERSION,
                        event="push", status="completed", path=".github/workflows/release.yml")

    def read(self, path):
        if path == "actions/artifacts/1234":
            return self.artifact
        if path == "actions/runs/123":
            return self.run
        return self.github(path)

    def check(self, artifact="", **extra):
        env = dict(GITHUB_SHA=SOURCE, RELEASE_SHA=SOURCE, GITHUB_REF="refs/tags/v" + VERSION, GITHUB_REF_PROTECTED="true",
                   GITHUB_EVENT_NAME="workflow_dispatch")
        with (patch.dict(os.environ, {**env, **extra}), patch("release.checked_version", return_value=VERSION),
              patch("release.subprocess.check_output", return_value=SOURCE)):
            return release.signing_source(self.read, self.plan, REPO, artifact)

    def test_signing_only_on_protected_tag_for_approved_master_revision(self):
        self.assertIsNone(self.check())
        for key, value in (("GITHUB_SHA", PARENT), ("RELEASE_SHA", PARENT),
                           ("GITHUB_REF", "refs/heads/master"), ("GITHUB_REF_PROTECTED", "false"),
                           ("GITHUB_REF", "refs/tags/v1.7.2"), ("GITHUB_EVENT_NAME", "pull_request")):
            with self.subTest(key=key), self.assertRaises(ValueError):
                self.check(**{key: value})
        for tag in (None, {"type": "commit", "sha": PARENT}):
            with patch.object(self.github, "tag", tag), self.assertRaises(ValueError):
                self.check()
        self.github.release = {"draft": True}
        with self.assertRaisesRegex(ValueError, "Resume"):
            self.check()
        self.assertEqual(self.check("1234"), 123)

    def test_cannot_reuse_untrusted_artifact(self):
        with self.assertRaises(ValueError):
            self.check("1234", GITHUB_EVENT_NAME="workflow_run")
        for owner, change in (
            (self.artifact, {"expired": True}), (self.artifact, {"name": "onetagger-signed-41-1"}),
            (self.origin, {"head_sha": PARENT}), (self.run, {"head_sha": PARENT}),
            (self.run, {"event": "pull_request"}), (self.run, {"head_branch": "other"}),
            (self.run, {"path": ".github/workflows/build.yml"}),
            (self.run, {"head_repository": {"full_name": "other/onetagger"}}),
        ):
            with self.subTest(change=change), patch.dict(owner, change), self.assertRaises(ValueError):
                self.check("1234")


if __name__ == "__main__":
    unittest.main()

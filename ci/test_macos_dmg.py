"""Offline release image regressions. No credentials, network or disk mounts."""

from contextlib import nullcontext
from pathlib import Path
import subprocess
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import call, patch
from uuid import uuid4

import macos_dmg as dmg
from macos_signature import developer_fields
import notarize_macos as signing


class ImageTests(unittest.TestCase):
    def test_compressed_drag_install_image_uses_only_the_app_and_shortcut(self):
        image = Path("OneTagger-macos-intel.dmg")
        with (patch.object(dmg, "run") as run, patch.object(Path, "symlink_to") as link):
            dmg.create_image("source.app", image)
        link.assert_called_once_with("/Applications", target_is_directory=True)
        create = run.call_args_list[1].args
        source = create[create.index("-srcfolder") + 1]
        self.assertEqual(run.call_args_list[0], call("/usr/bin/ditto", "source.app", source / dmg.APP))
        self.assertEqual(create[:2], (dmg.HDIUTIL, "create"))
        self.assertEqual(create[create.index("-format") + 1], "UDZO")
        self.assertEqual(create[-1], image)

    def test_timestamped_image_signature_does_not_relax_executable_requirements(self):
        report = (f"Identifier={signing.BUNDLE_ID}.dmg\nCodeDirectory v=20500 flags=0x0(none)\n"
                  "Authority=Developer ID Application: Example (A012345678)\nTimestamp=Dec 18, 2026\n"
                  "TeamIdentifier=A012345678\nCDHash=" + "b" * 40 + "\n")
        fields = developer_fields(report, "A012345678", disk_image=True)
        self.assertEqual(fields["identifier"], signing.BUNDLE_ID + ".dmg")
        with self.assertRaises(ValueError):
            developer_fields(report, "A012345678")
        with self.assertRaises(ValueError):
            developer_fields(report.replace("Timestamp", "absent"), "A012345678", disk_image=True)

    def test_image_is_submitted_directly_and_hashed_after_stapling(self):
        archive = Path("OneTagger-macos-arm64.zip")
        image = archive.with_suffix(".dmg")
        token = str(uuid4())
        identity = {"identifier": signing.BUNDLE_ID + ".dmg"}
        with (patch.object(signing, "create_image") as create,
              patch.object(signing, "run") as run,
              patch.object(signing, "verified_identity", return_value=identity),
              patch.object(signing, "submit_file", return_value=token) as submit,
              patch.object(signing, "sha256", side_effect=["image", "app"])):
            result = signing.sign_image("app", archive, "temporary", "fingerprint", "A012345678")
            create.assert_called_once_with("app", image)
            submit.assert_called_once_with(image, "temporary")
            self.assertIn("--timestamp", run.call_args_list[0].args)
            self.assertIn(identity["identifier"], run.call_args_list[0].args)
            self.assertEqual(run.call_args_list[-2:], [
                call("/usr/bin/xcrun", "stapler", "staple", image),
                call("/usr/bin/xcrun", "stapler", "validate", image)])
            self.assertEqual(result["notarization"], {"id": token, "status": "Accepted", "stapled": image.name})
            self.assertEqual((result["sha256"], result["app_zip_sha256"]), ("image", "app"))

    def test_mounted_app_and_shortcut_must_match_the_zip(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            original = root / "zip" / dmg.APP
            mount = root / "volume"
            mounted = mount / dmg.APP
            shortcut = mount / "Applications"
            for directory in (original, mounted):
                directory.mkdir(parents=True)
                (directory / "icon.icns").write_bytes(b"same icon")
            shortcut.touch()
            image = root / "OneTagger-macos-intel.dmg"
            identity = {"team_id": "A012345678", "disk_image": {"identity": {}}}
            with (patch.object(dmg, "mounted_read_only", return_value=nullcontext(mount)),
                  patch.object(dmg, "run") as run,
                  patch.object(dmg, "check_disk_image"),
                  patch.object(dmg, "verified_identity", return_value={}),
                  patch.object(Path, "is_symlink", lambda p: p == shortcut),
                  patch.object(dmg.os, "readlink", return_value="/Applications") as target):
                dmg.verify_image(image, original, signing=identity)
                for item in (image, mounted):
                    self.assertIn(call("/usr/bin/xcrun", "stapler", "validate", item), run.call_args_list)
                    self.assertTrue(any(c.args[0] == "/usr/sbin/spctl" and c.args[-1] == item
                                        for c in run.call_args_list))
                target.return_value = "/tmp"
                with self.assertRaisesRegex(ValueError, "shortcut"):
                    dmg.verify_image(image, original, signing=identity)
                target.return_value = "/Applications"
                (mounted / "icon.icns").write_bytes(b"different icon")
                with self.assertRaisesRegex(ValueError, "differs"):
                    dmg.verify_image(image, original, signing=identity)

    def test_writable_mount_or_failed_inspection_still_detaches(self):
        for flags in (0, 1):
            with (self.subTest(flags=flags), patch.object(Path, "is_mount", return_value=True),
                  patch.object(dmg.os, "ST_RDONLY", 1, create=True),
                  patch.object(dmg.os, "statvfs", return_value=SimpleNamespace(f_flag=flags), create=True),
                  patch.object(dmg, "run", side_effect=[None, subprocess.CalledProcessError(1, "detach"), None]) as run):
                with self.assertRaisesRegex(ValueError, "failed check" if flags else "read-only"):
                    with dmg.mounted_read_only(Path("image.dmg")):
                        raise ValueError("failed check")
                mount = run.call_args_list[0].args[-2]
                self.assertIn("-readonly", run.call_args_list[0].args)
                self.assertEqual(run.call_args_list[1:], [call(dmg.HDIUTIL, "detach", mount),
                                                         call(dmg.HDIUTIL, "detach", "-force", mount)])
                self.assertFalse(mount.exists())


if __name__ == "__main__":
    unittest.main()

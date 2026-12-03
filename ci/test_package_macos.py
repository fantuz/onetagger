"""Check macOS release metadata parsing on every CI platform."""

import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

from macos_signature import signature_fields, verified_identity
from package_macos import check_binary, macos_minimum, main


ARM_BUILD = """example:
Load command 10
      cmd LC_BUILD_VERSION
  cmdsize 32
 platform MACOS
    minos 11.0
      sdk 26.5
   ntools 1
     tool LD
  version 1234.5
"""

INTEL_BUILD = """example:
Load command 10
      cmd LC_VERSION_MIN_MACOSX
  cmdsize 16
  version 10.12
      sdk 15.5
"""

LIBRARIES = "example:\n\t/usr/lib/libSystem.B.dylib (compatibility version 1.0.0, current version 1.0.0)\n"


class MacOSPackageTest(unittest.TestCase):
    def test_native_minimums(self):
        self.assertEqual(macos_minimum(ARM_BUILD), "11.0")
        self.assertEqual(macos_minimum(INTEL_BUILD), "10.12")
        self.assertEqual(macos_minimum(ARM_BUILD.replace("MACOS", "1")), "11.0")

    def test_missing_conflicting_and_non_macos_minimums(self):
        for report in ("", ARM_BUILD + INTEL_BUILD, ARM_BUILD.replace("MACOS", "IOSSIMULATOR"),
                       ARM_BUILD.replace("11.0", "11.beta"), INTEL_BUILD.replace("MACOSX", "IPHONEOS")):
            with self.subTest(report=report), self.assertRaises(ValueError):
                macos_minimum(report)

    def test_expected_architecture_minimum_and_dylibs(self):
        binary = Path("onetagger-cli")
        for arch, info, target, libs, error in (
            ("arm64", ARM_BUILD, "11.0.0", LIBRARIES, None),
            ("arm64", ARM_BUILD, None, LIBRARIES, None),
            ("x86_64", INTEL_BUILD, None, LIBRARIES, "expected arm64"),
            ("arm64 x86_64", ARM_BUILD, "11", LIBRARIES, "single"),
            ("arm64", ARM_BUILD, "11.0.1", LIBRARIES, "expected 11.0.1"),
            ("arm64", ARM_BUILD, "10.15", LIBRARIES, "expected 10.15"),
            ("arm64", ARM_BUILD, "11", LIBRARIES.replace("/usr/lib", "/opt/homebrew/lib"), "unbundled"),
        ):
            with self.subTest(arch=arch, target=target, libs=libs):
                with patch("subprocess.check_output", side_effect=[arch, info, libs]):
                    if error:
                        with self.assertRaisesRegex(ValueError, error):
                            check_binary(binary, "arm64", target)
                    else:
                        self.assertEqual(check_binary(binary, "arm64", target), "11.0")

    def test_tap_packager_uses_the_tagged_source_tree(self):
        cargo_metadata = {"packages": [{"name": "onetagger", "version": "2.6.4", "metadata": {
            "bundle": {"name": "OneTagger", "identifier": "com.marekkon5.onetagger", "copyright": "Example"}
        }}]}
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()
            binary = root / "target/release/onetagger"
            binary.parent.mkdir(parents=True)
            binary.write_bytes(b"tagged binary")
            (root / "assets").mkdir()
            (root / "assets/icon.icns").write_bytes(b"tagged icon")
            args = ["package_macos.py", "--source-root", str(root), "--arch", "arm64"]
            with patch("sys.argv", args), patch("package_macos.check_binary", return_value="15.0") as check:
                with patch("subprocess.check_output", return_value=json.dumps(cargo_metadata)) as cargo:
                    with patch("subprocess.run") as plutil, patch("builtins.print"):
                        main()
            self.assertEqual(cargo.call_args.kwargs["cwd"], root)
            self.assertEqual([call.args for call in check.call_args_list], [
                (binary, "arm64", None), (binary.with_name("onetagger-cli"), "arm64", None),
            ])
            plist = json.loads(plutil.call_args_list[0].kwargs["input"])
            self.assertEqual(plist["LSMinimumSystemVersion"], "15.0")
            self.assertEqual(plist["CFBundleVersion"], "2.6.4")
            self.assertIn("Terminal", plist["NSAppleEventsUsageDescription"])
            contents = root / "target/release/bundle/osx/OneTagger.app/Contents"
            self.assertEqual((contents / "MacOS/onetagger").read_bytes(), b"tagged binary")
            self.assertEqual((contents / "Resources/icon.icns").read_bytes(), b"tagged icon")

    def test_signed_code_directory(self):
        digest = "ABCDEF1234" * 4
        report = f"Identifier=com.marekkon5.onetagger\nSignature=adhoc\nCDHash={digest}\n"
        self.assertEqual(signature_fields(report), {
            "identifier": "com.marekkon5.onetagger", "signature": "adhoc", "cdhash": digest.lower(),
        })
        for invalid in (report.replace("adhoc", "unsigned"), report.replace(digest, digest[:-1]),
                        report.replace(digest, "x" * 40), report + f"CDHash={digest}\n",
                        report.replace("CDHash=", "CandidateCDHash sha256=")):
            with self.subTest(invalid=invalid), self.assertRaises(ValueError):
                signature_fields(invalid)

    def test_bundle_requires_a_resource_seal(self):
        with tempfile.TemporaryDirectory() as tmp:
            with self.assertRaisesRegex(ValueError, "missing signed bundle resources"):
                verified_identity(Path(tmp) / "OneTagger.app")


if __name__ == "__main__":
    unittest.main()

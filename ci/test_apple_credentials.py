"""Offline transport and cleanup checks using disposable synthetic inputs."""

import base64
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest

from apple_credentials import stage


def encode(value):
    return base64.b64encode(value).decode("ascii")


CONTAINER = b"\x30synthetic container"
PEM = b"-----BEGIN PRIVATE KEY-----\n" + base64.b64encode(b"\x30synthetic") + b"\n-----END PRIVATE KEY-----\n"
CI = Path(__file__).resolve().parent


class CredentialTests(unittest.TestCase):
    def test_release_secrets_are_scoped_to_the_single_protected_step(self):
        workflow = (CI.parent / ".github/workflows/release.yml").read_text(encoding="utf-8")
        before, signing = workflow.split("  sign:\n", 1)
        job, after = signing.split("  qualify:\n", 1)
        self.assertIn("    environment: apple-signing\n", job)
        steps = job.split("\n      - ")
        protected = [step for step in steps if "secrets.APPLE_" in step]
        self.assertEqual(len(protected), 1)
        self.assertIn("bash ci/apple-keychain.sh", protected[0])
        self.assertEqual(protected[0].count("secrets.APPLE_"), 7)
        self.assertNotIn("secrets.APPLE_", before + after)
        self.assertLess(job.index("--preflight"), job.index("secrets.APPLE_"))

    def test_base64_files_are_restored_exactly_once(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            stage(root, encode(CONTAINER), encode(PEM) + "\n")
            self.assertEqual((root / "identity.p12").read_bytes(), CONTAINER)
            self.assertEqual((root / "notary.p8").read_bytes(), PEM)
            with self.assertRaises(FileExistsError):
                stage(root, encode(CONTAINER), encode(PEM))

    def test_reject_malformed_raw_swapped_and_double_encoded_values_without_writing(self):
        for p12, p8 in (("", encode(PEM)), ("%%%", encode(PEM)), (encode(PEM), encode(CONTAINER)),
                        (encode(CONTAINER), PEM.decode()), (encode(CONTAINER), encode(PEM + PEM)),
                        (encode(CONTAINER), encode(encode(PEM).encode())),
                        (encode(CONTAINER), encode(PEM.replace(b"MHN", b"!?!"))),
                        (encode(CONTAINER), encode(PEM.replace(b"MHN", b"YWJ")))):
            with self.subTest(), tempfile.TemporaryDirectory() as folder:
                root = Path(folder)
                with self.assertRaises(ValueError) as error:
                    stage(root, p12, p8)
                self.assertNotIn("synthetic", str(error.exception))
                self.assertEqual(list(root.iterdir()), [])

    @unittest.skipUnless(shutil.which("bash"), "Bash required for the keychain harness")
    def test_private_directory_and_keychain_cleanup(self):
        # Exercise the actual traps with stand-ins for the tools. No real
        # keychain, source download, network connection or signing involved.
        harness = r'''
set -u
export RUNNER_TEMP="$(mktemp -d)"
trap 'rmdir "$RUNNER_TEMP"' EXIT
export GITHUB_ACTIONS=true GITHUB_REPOSITORY=fantuz/onetagger GITHUB_REF=refs/heads/master
export GITHUB_EVENT_NAME=workflow_run RELEASE_SHA=aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
export GITHUB_SHA=$RELEASE_SHA APPLE_SIGN_ID=$RELEASE_SHA APPLE_TEAM_ID=A012345678
export APPLE_CERTIFICATE_PASSWORD=fixture APPLE_CERTIFICATE_P12=container APPLE_API_KEY_P8=key
export APPLE_API_KEY_ID=id APPLE_API_ISSUER=issuer
uname() { echo Darwin; }
git() { echo "$RELEASE_SHA"; }
private_env() { ! env | grep -qE '^APPLE_(CERTIFICATE|API_)'; }
python3() {
    if [[ $1 == ci/apple_credentials.py ]]; then
        touch "$2/identity.p12" "$2/notary.p8"
        [[ $FAIL != decode ]] || return 41
    else
        [[ $1 == ci/notarize_macos.py && -f "$APPLE_KEYCHAIN" ]]
        private_env
        [[ $FAIL != sign ]] || return 42
    fi
}
curl() { touch "$private/issuer.cer"; }
shasum() { cat >/dev/null; }
openssl() { echo fixture; }
security() {
    private_env || return 96
    case "$1" in
        create-keychain) touch "$APPLE_KEYCHAIN" ;;
        import) [[ $FAIL != import ]] || return 43 ;;
        list-keychains) return 97 ;;
        find-identity) echo "1) $RELEASE_SHA \"Developer ID Application: Fixture\"" ;;
        delete-keychain) rm "$APPLE_KEYCHAIN"; touch "$RUNNER_TEMP/deleted" ;;
    esac
}
xcrun() { [[ $FAIL != notary ]] || return 44; }
(source ci/apple-keychain.sh python3 ci/notarize_macos.py)
status=$?
if [[ -f "$RUNNER_TEMP/deleted" ]]; then echo deleted; rm "$RUNNER_TEMP/deleted"; fi
[[ -z "$(ls -A "$RUNNER_TEMP")" ]] || exit 95
exit "$status"
'''
        for point, status in (("ok", 0), ("decode", 41), ("sign", 42), ("import", 43), ("notary", 44)):
            with self.subTest(point=point):
                env = {k: v for k, v in os.environ.items() if k in ("PATH", "TEMP", "TMP", "SYSTEMROOT")}
                result = subprocess.run(["bash", "-c", harness], env={**env, "FAIL": point},
                                        cwd=CI.parent, capture_output=True, text=True, timeout=20)
                self.assertEqual(result.returncode, status, result.stderr)
                self.assertEqual(result.stdout.strip(), "" if point == "decode" else "deleted")
                self.assertNotIn("fixture", result.stderr)

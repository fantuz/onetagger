"""Offline transport and cleanup checks using disposable synthetic inputs."""

import base64
import os
from pathlib import Path
import shutil
import subprocess
import unittest

from apple_credentials import validate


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

    def test_base64_transport_passes_without_returning_any_key_material(self):
        self.assertIsNone(validate(encode(CONTAINER), encode(PEM) + "\n"))
        self.assertIsNone(validate(encode(CONTAINER), PEM.decode().rstrip()))
        self.assertIsNone(validate(encode(CONTAINER), PEM.decode().replace("\n", "\r\n")))

    def test_reject_malformed_swapped_and_double_encoded_values_without_writing(self):
        for p12, p8 in (("", encode(PEM)), ("%%%", encode(PEM)), (encode(PEM), encode(CONTAINER)),
                        (encode(CONTAINER), (PEM + PEM).decode()), (encode(CONTAINER), encode(PEM + PEM)),
                        (encode(CONTAINER), encode(encode(PEM).encode())),
                        (encode(CONTAINER), encode(PEM.replace(b"MHN", b"!?!"))),
                        (encode(CONTAINER), encode(PEM.replace(b"MHN", b"YWJ")))):
            with self.subTest():
                with self.assertRaises(ValueError) as error:
                    validate(p12, p8)
                self.assertNotIn("synthetic", str(error.exception))

    @unittest.skipUnless(shutil.which("bash"), "Bash required for the keychain harness")
    def test_key_check_skips_unsupported_tools_but_never_retries_an_invalid_key(self):
        # Model macOS with LibreSSL first. No keys or Apple tools are involved.
        harness = r'''
set -euo pipefail
source ci/store_notary_key.sh
unsupported() {
    if [[ "$*" == 'pkey -help' ]]; then echo ' -pubcheck' >&2; return 1; fi
    echo 'unsupported tool received the key' >> "$log"
    return 1
}
supported() {
    if [[ "$*" == 'pkey -help' ]]; then echo ' -check   Check key consistency' >&2; return 0; fi
    [[ "$*" == 'pkey -check -noout -in fixture -passin pass:' ]] || return 1
    echo checked >> "$log"
    return "$status"
}
log=$(mktemp)
trap 'rm -f "$log"' EXIT
status=0
check_notary_key fixture unsupported supported
[[ $(cat "$log") == checked ]]
: > "$log"
if check_notary_key fixture unsupported; then exit 2; fi
[[ ! -s $log ]]
status=1
if check_notary_key fixture supported supported; then exit 3; fi
[[ $(cat "$log") == checked ]]
'''
        result = subprocess.run(["bash", "-c", harness], cwd=CI.parent, capture_output=True, text=True, timeout=20)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("pkey -check", result.stderr)

    @unittest.skipUnless(shutil.which("bash"), "Bash required for the keychain harness")
    def test_private_directory_and_keychain_cleanup(self):
        # Exercise the actual traps with stand-ins for the tools. No real
        # keychain, source download, network connection or signing involved.
        harness = r'''
set -u
export RUNNER_TEMP="$(mktemp -d)"
trap 'rmdir "$RUNNER_TEMP"' EXIT
export GITHUB_ACTIONS=true GITHUB_REPOSITORY=fantuz/onetagger GITHUB_REF="refs/tags/v$(cat VERSION)" GITHUB_REF_PROTECTED=true
export GITHUB_EVENT_NAME=push RELEASE_SHA=aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
export GITHUB_SHA=$RELEASE_SHA APPLE_SIGN_ID=$RELEASE_SHA APPLE_TEAM_ID=A012345678
export APPLE_CERTIFICATE_PASSWORD=fixture APPLE_CERTIFICATE_P12=0container
export APPLE_API_KEY_P8=$'-----BEGIN PRIVATE KEY-----\nfixture\n-----END PRIVATE KEY-----'
export APPLE_API_KEY_ID=id APPLE_API_ISSUER=issuer
uname() { echo Darwin; }
git() { echo "$RELEASE_SHA"; }
private_env() { ! env | grep -qE '^APPLE_(CERTIFICATE|API_)'; }
python3() {
    if [[ $1 == ci/apple_credentials.py ]]; then
        [[ $FAIL != decode ]] || return 41
    else
        [[ $1 == ci/notarize_macos.py && -f "$APPLE_KEYCHAIN" ]]
        private_env
        [[ $FAIL != sign ]] || return 42
    fi
}
curl() { touch "$private/issuer.cer"; }
shasum() { cat >/dev/null; }
openssl() {
    if [[ $1 != pkey ]]; then echo fixture
    elif [[ $2 == -help ]]; then echo ' -check   Check key consistency' >&2
    elif [[ $2 == -noout ]]; then cat >/dev/null
    else grep -q '^fixture$' "$5"
    fi
}
hdiutil() {
    case "$1" in
        create) cat >/dev/null; [[ "$*" == *"-encryption AES-256 -stdinpass"* ]] || return 90; touch "$image" ;;
        attach) cat >/dev/null; [[ $FAIL != attach ]] || return 45 ;;
        detach) [[ ! -f "$volume/AuthKey.p8" ]] || return 94 ;;
        *) return 93 ;;
    esac
}
stat() { if [[ "$3" == "$volume" && $FAIL != mount ]]; then echo 2; else echo 1; fi; }
base64() { [[ $1 == -D ]] && cat; }
security() {
    private_env || return 96
    case "$1" in
        create-keychain) touch "$APPLE_KEYCHAIN" ;;
        import) [[ $FAIL != import ]] || return 43 ;;
        list-keychains)
            if [[ $FAIL == snapshot && $# == 3 ]]; then return 97; fi
            if [[ $# == 3 ]]; then echo '    "/fixture/search path"'
            elif [[ ${!#} != '/fixture/search path' ]]; then return 98
            fi ;;
        find-identity) echo "1) $RELEASE_SHA \"Developer ID Application: Fixture\"" ;;
        delete-keychain) rm "$APPLE_KEYCHAIN"; touch "$RUNNER_TEMP/deleted" ;;
    esac
}
xcrun() {
    [[ "$*" == *"--key $volume/AuthKey.p8 "* && "$*" != *"--no-validate"* ]] || return 98
    grep -q '^fixture$' "$volume/AuthKey.p8" || return 99
    [[ $FAIL != notary ]] || return 44
}
(source ci/apple-keychain.sh python3 ci/notarize_macos.py)
status=$?
if [[ -f "$RUNNER_TEMP/deleted" ]]; then echo deleted; rm "$RUNNER_TEMP/deleted"; fi
[[ -z "$(ls -A "$RUNNER_TEMP")" ]] || exit 95
exit "$status"
'''
        for point, status in (("ok", 0), ("decode", 41), ("sign", 42), ("import", 43), ("notary", 44),
                              ("attach", 45), ("mount", 1), ("snapshot", 1)):
            with self.subTest(point=point):
                env = {k: v for k, v in os.environ.items() if k in ("PATH", "TEMP", "TMP", "SYSTEMROOT")}
                result = subprocess.run(["bash", "-c", harness], env={**env, "FAIL": point},
                                        cwd=CI.parent, capture_output=True, text=True, timeout=20)
                self.assertEqual(result.returncode, status, result.stderr)
                self.assertEqual(result.stdout.strip(), "" if point == "decode" else "deleted")
                self.assertNotIn("fixture", result.stderr)

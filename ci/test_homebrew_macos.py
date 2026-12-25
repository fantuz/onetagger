"""Exercise the actual Homebrew bootstrap without a tap, network or Mac."""

from pathlib import Path
import shutil
import subprocess
import unittest


SCRIPT = Path(__file__).with_suffix(".sh").read_text(encoding="utf-8")
PIN = "4851c1f19466880a685aafb3241e4b20328a0c72"

# No external command is on PATH. Stop at the first tap of the application,
# before the real script creates a source archive or installs anything.
FIXTURE = r"""
PATH=/no-external-commands
GITHUB_SHA=fixture GITHUB_WORKSPACE=/source RUNNER_ENVIRONMENT=github-hosted
unset HOMEBREW_NO_INSTALL_FROM_API
machine=$2 scenario=$3 tapped=0 attempts=0 head=old
set -- "$1" "$2"
[[ "$scenario" != existing ]] || tapped=1
[[ "$scenario" != local ]] || RUNNER_ENVIRONMENT=self-hosted
uname() { echo "$machine"; }
sw_vers() { echo 15; }
sleep() { echo "sleep $1"; }
brew() {
  case "$*" in
    "tap --force homebrew/core")
      echo "core tap"
      [[ "$HOMEBREW_NO_INSTALL_FROM_API" == 1 && "$HOMEBREW_NO_AUTO_UPDATE" == 1 ]] || return 1
      tapped=1 ;;
    "--repository homebrew/core") echo "/mock core" ;;
    "tap fantuz/onetagger file:///source")
      echo "application tap ${HOMEBREW_NO_INSTALL_FROM_API:-api}"
      return 42 ;;
    *) return 99 ;;
  esac
}
git() {
  [[ "$tapped" == 1 && "$1" == -C && "$2" == "/mock core" ]] || return 99
  shift 2
  case "$*" in
    "fetch --no-tags --depth=1 origin "*)
      echo "fetch $5"
      attempts=$((attempts + 1))
      [[ "$scenario" != network && ( "$scenario" != retry || "$attempts" -gt 1 ) ]] ;;
    "checkout --detach "*)
      [[ "$scenario" == mismatch ]] || head=$3 ;;
    "rev-parse HEAD") echo "$head" ;;
    *) return 99 ;;
  esac
}
"""


@unittest.skipUnless(shutil.which("bash"), "Homebrew shell checks need Bash")
class HomebrewBootstrapTests(unittest.TestCase):
    def bootstrap(self, scenario, source="checkout", arch="x86_64"):
        return subprocess.run(
            ["bash", "--noprofile", "--norc", "-s", "--", source, arch, scenario],
            input=FIXTURE + SCRIPT, text=True, capture_output=True, timeout=10,
        )

    def test_intel_checkout_and_published_materialize_and_verify_core(self):
        for scenario, source in (("missing", "checkout"), ("existing", "published")):
            with self.subTest(source=source):
                result = self.bootstrap(scenario, source)
                self.assertEqual(result.returncode, 42, result.stderr)
                self.assertIn(f"core tap\nfetch {PIN}\nHomebrew/core {PIN}\napplication tap 1", result.stdout)

    def test_fetch_retry_is_bounded_and_wrong_revision_blocks_install(self):
        retry = self.bootstrap("retry")
        self.assertEqual(retry.returncode, 42, retry.stderr)
        self.assertEqual(retry.stdout.count("fetch "), 2)
        for scenario, attempts in (("network", 3), ("mismatch", 1), ("local", 0)):
            with self.subTest(scenario=scenario):
                result = self.bootstrap(scenario)
                self.assertEqual(result.returncode, 1, result.stderr)
                self.assertEqual(result.stdout.count("fetch "), attempts)
                self.assertNotIn("application tap", result.stdout)

    def test_apple_silicon_keeps_current_api(self):
        result = self.bootstrap("missing", "published", "arm64")
        self.assertEqual(result.returncode, 42, result.stderr)
        self.assertIn("application tap api", result.stdout)
        self.assertNotIn("core tap", result.stdout)

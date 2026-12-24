#!/usr/bin/env bash
# Source-install and exercise the formula on a GitHub-hosted macOS runner.
set -euo pipefail

if [[ $# != 2 || ( $1 != checkout && $1 != published ) || ( $2 != arm64 && $2 != x86_64 ) ]]; then
  echo 'Usage: bash ci/test_homebrew_macos.sh <checkout|published> <arm64|x86_64>' >&2
  exit 2
fi
source_mode=$1
arch=$2
if [[ "$(uname -m)" != "$arch" ]]; then
  echo "Expected native $arch, got $(uname -m)." >&2
  exit 1
fi
echo "Testing the $source_mode source with tap commit $GITHUB_SHA on macOS $(sw_vers -productVersion) ($arch)."

# The published pin is verified in a separate token-scoped workflow step.
# Build with Homebrew's deployment target and an isolated build directory.
unset GH_TOKEN GITHUB_TOKEN MACOSX_DEPLOYMENT_TARGET CARGO_TARGET_DIR
export HOMEBREW_NO_AUTO_UPDATE=1 HOMEBREW_NO_INSTALL_CLEANUP=1
formula=fantuz/onetagger/onetagger

if [[ "$arch" == x86_64 ]]; then
  # This changes the core tap's checkout. Keep it on disposable hosted Macs.
  if [[ ${RUNNER_ENVIRONMENT:-} != github-hosted ]]; then
    echo 'The Intel tap pin requires a GitHub-hosted macOS runner.' >&2
    exit 1
  fi
  # API-only images report a repository path even when the tap is absent.
  # Materialize it before asking Git for the Intel bottle definitions.
  export HOMEBREW_NO_INSTALL_FROM_API=1
  core_sha=4851c1f19466880a685aafb3241e4b20328a0c72
  retry_network() {
    local attempt
    for attempt in 1 2 3; do
      if "$@"; then return 0; fi
      if [[ "$attempt" == 3 ]]; then return 1; fi
      echo "Homebrew/core network step failed. Retrying in $((5 * attempt))s." >&2
      sleep "$((5 * attempt))"
    done
  }
  retry_network brew tap --force homebrew/core
  core="$(brew --repository homebrew/core)"
  retry_network git -C "$core" fetch --no-tags --depth=1 origin "$core_sha"
  git -C "$core" checkout --detach "$core_sha"
  head="$(git -C "$core" rev-parse HEAD)"
  if [[ "$head" != "$core_sha" ]]; then
    echo "Expected Homebrew/core $core_sha, got $head." >&2
    exit 1
  fi
  echo "Homebrew/core $head"
fi
# A tap cloned over Git contains only committed files, even when the shared
# native build runner has already populated target/, client/dist/ and dist/.
brew tap fantuz/onetagger "file://$GITHUB_WORKSPACE"
cd "$(brew --repository fantuz/onetagger)"
test "$(git rev-parse HEAD)" = "$GITHUB_SHA"
python3 ci/release_tools.py check

if [[ "$source_mode" == checkout ]]; then
  version="$(cat VERSION)"
  archive="$RUNNER_TEMP/onetagger-$version.tar.gz"
  git archive --format=tar.gz --prefix="onetagger-$version/" HEAD > "$archive"
  sha="$(shasum -a 256 "$archive" | cut -d ' ' -f 1)"
  git show HEAD:Formula/onetagger.rb | awk -v archive="$archive" -v sha="$sha" '
    /^  url[[:blank:]]/ { print "  url \"file://" archive "\""; print "  sha256 \"" sha "\""; next }
    { print }
  ' > Formula/onetagger.rb
fi

brew install --verbose --build-from-source "$formula"
brew test "$formula"
prefix="$(brew --prefix "$formula")"
app="$prefix/libexec/OneTagger.app"
cellar_app="$(cd "$app" && pwd -P)"
[[ "$(command -v onetagger)" -ef "$app/Contents/MacOS/onetagger" ]]
[[ "$(command -v onetagger-cli)" -ef "$prefix/bin/onetagger-cli" ]]
mkdir -p "$HOME/Applications"
ln -s "$app" "$HOME/Applications/OneTagger.app"
chmod -R a-w "$cellar_app"
/usr/bin/codesign --verify --deep --strict --verbose=2 "$cellar_app"
version="$(brew info --json=v2 "$formula" |
  python3 -c 'import json, sys; print(json.load(sys.stdin)["formulae"][0]["versions"]["stable"])')"
python3 ci/smoke_macos_package.py --app "$HOME/Applications/OneTagger.app" \
  --cli "$(command -v onetagger-cli)" --arch "$arch" --version "$version"
/usr/bin/codesign --verify --deep --strict --verbose=2 "$cellar_app"

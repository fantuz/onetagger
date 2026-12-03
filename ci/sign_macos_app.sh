#!/usr/bin/env bash
set -euo pipefail

if (( $# < 2 || $# > 3 )); then
    echo "Usage: $0 APP ARCHIVE [IDENTITY_JSON]" >&2
    exit 2
fi
app="$1"
archive="$2"
scratch="$(mktemp -d "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/onetagger-sign.XXXXXX")"
trap 'rm -rf "$scratch"' EXIT

/usr/bin/codesign --force --sign - --timestamp=none "$app"
/usr/bin/ditto -c -k --sequesterRsrc --keepParent "$app" "$archive"
/usr/bin/ditto -x -k "$archive" "$scratch"
shift 2
python3 "$(dirname "$0")/macos_signature.py" "$scratch/${app##*/}" "$@"

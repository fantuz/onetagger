#!/usr/bin/env bash
# Verify Apple's CLI accepts a piped PEM with the selected Xcode. No Apple
# account, network validation, real credentials or submission is involved.
set -euo pipefail
umask 077
dir=$(mktemp -d "$RUNNER_TEMP/onetagger-rehearsal.XXXXXXXX")
keychain="$dir/test.keychain-db"
cleanup() {
    if [[ -f "$keychain" ]]; then
        security delete-keychain "$keychain"
    fi
    rmdir "$dir"
}
trap cleanup EXIT
password=$(openssl rand -hex 32)
security create-keychain -p "$password" "$keychain"
security unlock-keychain -p "$password" "$keychain"
openssl ecparam -name prime256v1 -genkey -noout | openssl pkcs8 -topk8 -nocrypt |
    openssl pkey -check -noout >/dev/null
openssl ecparam -name prime256v1 -genkey -noout |
    openssl pkcs8 -topk8 -nocrypt |
    xcrun notarytool store-credentials onetagger-rehearsal --no-validate \
        --keychain "$keychain" --key /dev/stdin --key-id TESTONLY00 --issuer "$(uuidgen)"

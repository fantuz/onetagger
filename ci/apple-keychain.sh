#!/usr/bin/env bash
# Only the reviewed release job may import an identity on a fresh hosted Mac.
set +x
set -euo pipefail
umask 077
# Shell variables stay private. Only the decoder receives the transport values.
export -n APPLE_CERTIFICATE_P12 APPLE_CERTIFICATE_PASSWORD APPLE_API_KEY_P8
export -n APPLE_SIGN_ID APPLE_TEAM_ID APPLE_API_KEY_ID APPLE_API_ISSUER
[[ $(uname -s) == Darwin && ${GITHUB_ACTIONS:-} == true &&
   ${GITHUB_REPOSITORY:-} == fantuz/onetagger && ${GITHUB_REF:-} == "refs/tags/v$(cat VERSION)" &&
   ${GITHUB_REF_PROTECTED:-} == true &&
   ( ${GITHUB_EVENT_NAME:-} == push || ${GITHUB_EVENT_NAME:-} == workflow_dispatch ) &&
   ${RELEASE_SHA:-} =~ ^[0-9a-f]{40}$ && ${GITHUB_SHA:-} == "$RELEASE_SHA" &&
   $(git rev-parse HEAD) == "$RELEASE_SHA" && $(git rev-parse "$GITHUB_REF^{commit}") == "$RELEASE_SHA" &&
   ${1:-} == python3 &&
   ${2:-} == ci/notarize_macos.py ]] || {
    echo 'A protected OneTagger version tag is required.' >&2
    exit 1
}
: "${APPLE_CERTIFICATE_P12:?}" "${APPLE_CERTIFICATE_PASSWORD:?}" "${APPLE_TEAM_ID:?}" "${APPLE_SIGN_ID:?}"
: "${APPLE_API_ISSUER:?}" "${APPLE_API_KEY_ID:?}" "${APPLE_API_KEY_P8:?}"
[[ $APPLE_SIGN_ID =~ ^[0-9A-Fa-f]{40}$ && $APPLE_TEAM_ID =~ ^[A-Z0-9]{10}$ ]] || exit 1

# shellcheck source=ci/apple_signing_lib.sh
source ci/apple_signing_lib.sh
private=$(mktemp -d "$RUNNER_TEMP/onetagger-signing.XXXXXXXX")
export APPLE_KEYCHAIN="$private/onetagger.keychain-db"
cleanup() {
    local status=$?
    trap - EXIT HUP INT TERM
    keychain_search_list_restore "$private/search-list" >/dev/null 2>&1 || status=1
    if [[ -e "$APPLE_KEYCHAIN" ]]; then
        security delete-keychain "$APPLE_KEYCHAIN" >/dev/null 2>&1 || status=1
    fi
    rm -f "$private/identity.p12" "$private/issuer.cer" "$APPLE_KEYCHAIN" \
        "$private/search-list" "$private/search-list.tmp" || status=1
    rmdir "$private" || status=1
    exit "$status"
}
trap cleanup EXIT
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 143' TERM
APPLE_CERTIFICATE_P12="$APPLE_CERTIFICATE_P12" APPLE_API_KEY_P8="$APPLE_API_KEY_P8" \
    python3 ci/apple_credentials.py
# Reject damaged transport and unparseable key material before curl or security.
decode_p12 "$APPLE_CERTIFICATE_P12" "$private/identity.p12"
unset APPLE_CERTIFICATE_P12
unset notary_pem
decode_p8 "$APPLE_API_KEY_P8"
unset APPLE_API_KEY_P8

# Pin the public G2 intermediate. Never alter system trust settings.
curl --fail --silent --show-error --max-time 45 --retry 2 \
    https://www.apple.com/certificateauthority/DeveloperIDG2CA.cer -o "$private/issuer.cer"
(cd "$private" && echo 'f16cd3c54c7f83cea4bf1a3e6a0819c8aaa8e4a1528fd144715f350643d2df3a  issuer.cer' | shasum -a 256 -c -)
password=$(openssl rand -hex 32)
security create-keychain -p "$password" "$APPLE_KEYCHAIN"
# Two sequential Apple submissions can take up to 45 minutes each.
security set-keychain-settings -lut 7200 "$APPLE_KEYCHAIN"
security unlock-keychain -p "$password" "$APPLE_KEYCHAIN"
security import "$private/issuer.cer" -k "$APPLE_KEYCHAIN"
# The P12 stays password-encrypted until security imports it.
security import "$private/identity.p12" -P "$APPLE_CERTIFICATE_PASSWORD" -k "$APPLE_KEYCHAIN" -T /usr/bin/codesign
unset APPLE_CERTIFICATE_PASSWORD
rm -f "$private/identity.p12"
security set-key-partition-list -S apple-tool:,apple:,codesign: -s -k "$password" "$APPLE_KEYCHAIN" >/dev/null
unset password
# Prefer our intermediate for chain building. Signing tools also get an
# explicit keychain, and cleanup restores every original search path.
keychain_search_list_prepend "$APPLE_KEYCHAIN" "$private/search-list"
security find-identity -v -p codesigning "$APPLE_KEYCHAIN" |
    awk -v id="$APPLE_SIGN_ID" 'toupper($2) == toupper(id) && /"Developer ID Application: / { found=1 }
        END { exit !found }' || {
    echo 'No matching Developer ID Application signing identity in the temporary keychain.' >&2
    exit 1
}

source ci/store_notary_key.sh
printf '%s\n' "$notary_pem" |
    store_notary_key onetagger-notary "$APPLE_KEYCHAIN" "$APPLE_API_KEY_ID" "$APPLE_API_ISSUER"
unset notary_pem APPLE_API_ISSUER APPLE_API_KEY_ID

# The credential directory stays private. App resources and signatures must
# also be readable by other users of a shared /Applications installation.
umask 022
export APPLE_SIGN_ID APPLE_TEAM_ID
"$@"

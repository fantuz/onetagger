# Source this in the signing and offline rehearsal scripts. The function runs
# in a subshell with its own cleanup, so it cannot replace the keychain trap.
store_notary_key() (
    set +x
    set -euo pipefail
    umask 077
    local profile=$1 keychain=$2 key_id=$3 issuer=$4
    local dir image volume password attached=false
    case "$profile" in
        onetagger-notary) ;;
        onetagger-rehearsal) ;;
        *) return 1 ;;
    esac
    dir=$(mktemp -d "$RUNNER_TEMP/onetagger-api.XXXXXXXX")
    image="$dir/key.dmg"
    volume="$dir/volume"
    cleanup_image() {
        local status=$?
        trap - EXIT HUP INT TERM
        if [[ $attached == true ]]; then
            rm -f "$volume/AuthKey.p8" || status=1
            hdiutil detach -quiet "$volume" || hdiutil detach -quiet -force "$volume" || exit 1
        fi
        if [[ -d "$volume" ]]; then rmdir "$volume" || status=1; fi
        rm -f "$image" || status=1
        rmdir "$dir" || status=1
        exit "$status"
    }
    trap cleanup_image EXIT
    trap 'exit 129' HUP
    trap 'exit 130' INT
    trap 'exit 143' TERM
    # notarytool requires a regular file. Never write a plaintext PEM to
    # the runner's filesystem or pass the volume passphrase as an argument.
    password=$(openssl rand -hex 32)
    [[ -n $password ]]
    mkdir "$volume"
    printf '%s\0' "$password" | hdiutil create -quiet -size 32m -fs HFS+ -volname OneTaggerKey \
        -encryption AES-256 -stdinpass "$image"
    printf '%s\0' "$password" | hdiutil attach -quiet -nobrowse -noautoopen -stdinpass \
        -mountpoint "$volume" "$image"
    attached=true
    unset password
    parent_device=$(stat -f '%d' "$dir")
    volume_device=$(stat -f '%d' "$volume")
    [[ -n $volume_device && $parent_device != "$volume_device" ]] || exit 1
    cat > "$volume/AuthKey.p8"
    openssl pkey -check -noout -in "$volume/AuthKey.p8" >/dev/null
    if [[ $profile == onetagger-rehearsal ]]; then
        xcrun notarytool store-credentials "$profile" --no-validate --keychain "$keychain" \
            --key "$volume/AuthKey.p8" --key-id "$key_id" --issuer "$issuer" </dev/null
    else
        xcrun notarytool store-credentials "$profile" --keychain "$keychain" \
            --key "$volume/AuthKey.p8" --key-id "$key_id" --issuer "$issuer" </dev/null
    fi
)

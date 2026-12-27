use std::process::{Command, Stdio};

#[test]
fn inspection_cli_reads_synthetic_audio_and_creates_no_profile() {
    let profile = tempfile::tempdir().unwrap();
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../onetagger-player/test-fixtures/tone.flac");
    let mut child = Command::new(env!("CARGO_BIN_EXE_onetagger-cli"))
        .args(["inspect-file", "--json", "--check-audio"])
        .env("HOME", profile.path())
        .env("APPDATA", profile.path())
        .env("LOCALAPPDATA", profile.path())
        .env("XDG_DATA_HOME", profile.path())
        .env("XDG_CONFIG_HOME", profile.path())
        .current_dir(profile.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    serde_json::to_writer(
        child.stdin.take().unwrap(),
        &serde_json::json!({"path":path}),
    )
    .unwrap();
    let result = child.wait_with_output().unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let result: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(result["schema"], 1);
    assert_eq!(
        result["audio"],
        serde_json::json!({
            "status":"decoded","frames":88200,"channels":2,"sample_rate":44100,"checksum_verified":true
        })
    );
    assert_eq!(result["recognition"]["status"], "not_requested");
    assert_eq!(std::fs::read_dir(profile.path()).unwrap().count(), 0);
}

#[test]
fn integrity_rejects_truncation_damaged_pages_and_a_mismatched_flac_digest() {
    let root =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../onetagger-player/test-fixtures");
    let scratch = tempfile::tempdir().unwrap();
    for name in [
        "tone.wav",
        "tone.aiff",
        "tone.ogg",
        "tone.opus",
        "tone.mp3",
        "tone.flac",
        "tone-aac.m4a",
        "tone-alac.m4a",
    ] {
        let mut original = std::fs::read(root.join(name)).unwrap();
        let file = scratch.path().join(name);
        if name.ends_with(".m4a") {
            // Move the fixture's moov ahead of mdat and update its one chunk
            // offset. A final-byte cut now retains the entire valid index.
            let mdat = original.windows(4).position(|v| v == b"mdat").unwrap() - 4;
            let moov = original.windows(4).position(|v| v == b"moov").unwrap() - 4;
            let mut index = original.split_off(moov);
            let audio = original.split_off(mdat);
            let stco = index.windows(4).position(|v| v == b"stco").unwrap();
            assert_eq!(&index[stco + 8..stco + 12], &1u32.to_be_bytes());
            let offset = u32::from_be_bytes(index[stco + 12..stco + 16].try_into().unwrap())
                + index.len() as u32;
            index[stco + 12..stco + 16].copy_from_slice(&offset.to_be_bytes());
            original.extend(index);
            original.extend(audio);
            std::fs::write(&file, &original).unwrap();
            onetagger_player::verify_audio(&file).unwrap();
        }
        original.pop();
        std::fs::write(&file, original).unwrap();
        assert!(
            onetagger_player::verify_audio(&file).is_err(),
            "accepted truncated {name}"
        );
    }
    let file = scratch.path().join("changed.flac");
    let mut flac = std::fs::read(root.join("tone.flac")).unwrap();
    flac[26] ^= 1; // First byte of the STREAMINFO MD5.
    std::fs::write(&file, &flac).unwrap();
    assert!(onetagger_player::verify_audio(&file)
        .unwrap_err()
        .to_string()
        .contains("checksum"));
    flac[26..42].fill(0); // An encoder may omit the digest.
    std::fs::write(&file, flac).unwrap();
    assert!(
        !onetagger_player::verify_audio(&file)
            .unwrap()
            .checksum_verified
    );

    let mut ogg = std::fs::read(root.join("tone.ogg")).unwrap();
    let pages: Vec<_> = ogg
        .windows(4)
        .enumerate()
        .filter_map(|(i, v)| (v == b"OggS").then_some(i))
        .collect();
    let file = scratch.path().join("changed.ogg");
    std::fs::write(&file, &ogg[..*pages.last().unwrap()]).unwrap();
    assert!(onetagger_player::verify_audio(&file).is_err());
    ogg[pages[2] + 22] ^= 0xff;
    std::fs::write(&file, ogg).unwrap();
    assert!(onetagger_player::verify_audio(&file).is_err());
}

#[test]
fn mp3_verification_handles_headerless_cbr_trailing_tags_and_declared_frame_loss() {
    let fixture = include_bytes!("../../onetagger-player/test-fixtures/tone.mp3");
    let info = fixture.windows(4).position(|v| v == b"Info").unwrap();
    let scratch = tempfile::tempdir().unwrap();
    let path = scratch.path().join("test.mp3");
    // This generated MPEG-1 stereo fixture has a 128-kbit/s, 44.1 kHz
    // unpadded Info frame. Remove that frame and the preceding ID3v2 tag.
    let mut raw = fixture[(info - 36 + 417)..].to_vec();
    let mut legacy = [0; 128];
    legacy[..3].copy_from_slice(b"TAG");
    raw.extend(legacy);
    std::fs::write(&path, &raw).unwrap();
    assert!(onetagger_player::verify_audio(&path).is_ok());
    raw.remove(raw.len() - legacy.len() - 1);
    std::fs::write(&path, raw).unwrap();
    assert!(onetagger_player::verify_audio(&path).is_err());

    let mut miscount = fixture.to_vec();
    miscount[info + 11] += 1;
    std::fs::write(&path, miscount).unwrap();
    assert!(onetagger_player::verify_audio(&path)
        .unwrap_err()
        .to_string()
        .contains("declared MP3 frames"));
}

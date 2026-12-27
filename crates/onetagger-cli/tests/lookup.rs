use std::io::Write;
use std::process::{Command, Stdio};

#[test]
fn lookup_rejects_file_arguments_and_creates_no_user_profile_on_invalid_input() {
    let root = tempfile::tempdir().unwrap();
    for provider in [
        None,
        Some("musicbrainz"),
        Some("itunes"),
        Some("itunes-gb"),
        Some("deezer"),
        Some("discogs"),
        Some("beatport"),
        Some("spotify"),
        Some("jamendo"),
    ] {
        let mut args = vec!["lookup", "--json"];
        if let Some(provider) = provider {
            args.extend(["--provider", provider]);
        }
        let mut child = Command::new(env!("CARGO_BIN_EXE_onetagger-cli"))
            .args(args)
            .current_dir(root.path())
            .env("HOME", root.path())
            .env("XDG_DATA_HOME", root.path())
            .env("XDG_CONFIG_HOME", root.path())
            .env("APPDATA", root.path())
            .env("LOCALAPPDATA", root.path())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(br#"{"artist":"Test","title":"A track","path":"/original.mp3"}"#)
            .unwrap();
        let result = child.wait_with_output().unwrap();
        assert_eq!(result.status.code(), Some(1));
        assert!(result.stdout.is_empty());
        assert!(String::from_utf8_lossy(&result.stderr).contains("Expected a JSON object"));
        assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 0);
    }
}

#[test]
fn discovery_is_offline_profile_free_and_reports_only_credential_presence() {
    let root = tempfile::tempdir().unwrap();
    for (token, spotify_secret) in [
        ("", ""),
        ("local-test-value", ""),
        ("local-test-value", "local-test-secret"),
    ] {
        let result = Command::new(env!("CARGO_BIN_EXE_onetagger-cli"))
            .args(["lookup-providers", "--json"])
            .env("HOME", root.path())
            .env("APPDATA", root.path())
            .env("XDG_DATA_HOME", root.path())
            .env("XDG_CONFIG_HOME", root.path())
            .env("LOCALAPPDATA", root.path())
            .env("ONETAGGER_DISCOGS_TOKEN", token)
            .env("ONETAGGER_BEATPORT_TOKEN", token)
            .env("ONETAGGER_JAMENDO_CLIENT_ID", token)
            .env("ONETAGGER_SPOTIFY_CLIENT_ID", token)
            .env("ONETAGGER_SPOTIFY_CLIENT_SECRET", spotify_secret)
            .current_dir(root.path())
            .output()
            .unwrap();
        assert!(result.status.success());
        let text = String::from_utf8(result.stdout).unwrap();
        assert!(!text.contains("local-test-value") && !text.contains("local-test-secret"));
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["schema"], 1);
        assert_eq!(v["file_inspection"], 1);
        assert_eq!(v["beatport_id_lookup"], 1);
        let providers = v["providers"].as_array().unwrap();
        assert_eq!(providers.len(), 8);
        for id in [
            "musicbrainz",
            "itunes",
            "itunes-gb",
            "deezer",
            "discogs",
            "beatport",
            "spotify",
            "jamendo",
        ] {
            let row = providers.iter().find(|v| v["id"] == id).unwrap();
            let expected = match id {
                "spotify" => !token.is_empty() && !spotify_secret.is_empty(),
                "discogs" | "beatport" | "jamendo" => !token.is_empty(),
                _ => true,
            };
            assert_eq!(row["configured"], expected);
            let delay = match id {
                "musicbrainz" => Some(1_000),
                "itunes" | "itunes-gb" => Some(3_000),
                "deezer" => Some(500),
                _ => None,
            };
            assert_eq!(
                row.get("lookup_delay_ms"),
                delay.map(serde_json::Value::from).as_ref()
            );
        }
        assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 0);
    }
}

//! Local inspection is independent of catalog lookup and never writes tags.
use anyhow::{ensure, Context, Result};
use onetagger_autotag::{Shazam, ShazamNoMatch, ShazamTrack};
use onetagger_tag::{Field, Tag};
use same_file::Handle;
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

fn text(value: &str) -> Option<&str> {
    let value = value.trim();
    (!value.is_empty() && value.len() <= 512 && !value.chars().any(char::is_control))
        .then_some(value)
}

fn tags(path: &Path) -> Value {
    let mut tag = match Tag::load_file(path, false) {
        Ok(tag) => tag,
        Err(_) => return json!({"status":"unreadable"}),
    };
    let vorbis = matches!(tag, Tag::FLAC(_) | Tag::Vorbis(_));
    if !vorbis {
        // Commas can belong to a single artist, title or edition. Split only
        // native text values and preserve punctuation in the stored credit.
        tag.tag_mut().set_separator("\0");
    }
    let tag = tag.tag();
    let field = |f| {
        tag.get_field(f).and_then(|values| {
            let mut joined = String::new();
            for value in &values {
                if !joined.is_empty() {
                    joined.push_str(", ");
                }
                joined.push_str(text(value)?);
                if joined.len() > 512 {
                    return None;
                }
            }
            (!joined.is_empty()).then_some(joined)
        })
    };

    // OneTagger's Vorbis subtitle mapping and the Xiph VERSION convention
    // both describe editions. Keep conflicting evidence visible to callers.
    let mut editions = tag.get_field(Field::Version).unwrap_or_default();
    if vorbis {
        editions.extend(tag.get_raw("VERSION").unwrap_or_default());
    }
    let mut distinct: Vec<&str> = Vec::new();
    for value in &editions {
        if let Some(value) = text(value) {
            if !distinct.iter().any(|old| old.eq_ignore_ascii_case(value)) {
                distinct.push(value);
            }
        }
    }
    let version = distinct.join(" / ");
    let mut result = json!({"status":"read","artist":field(Field::Artist),"title":field(Field::Title),
        "version":text(&version),"isrc":field(Field::ISRC),"bpm":field(Field::BPM),"key":field(Field::Key)});
    if distinct.len() > 1 {
        result["version_conflict"] = true.into();
    }
    result
}

fn shazam_track_url(key: &str, url: &str) -> Option<String> {
    if key.starts_with('0')
        || !key.bytes().all(|byte| byte.is_ascii_digit())
        || key.parse::<u64>().is_err()
    {
        return None;
    }
    let url = url.split(['?', '#']).next()?;
    let path = url
        .strip_prefix("https://www.shazam.com/")
        .or_else(|| url.strip_prefix("https://shazam.com/"))?;
    let (route, path) = path.split_once('/')?;
    let (id, slug) = path.split_once('/')?;
    if !matches!(route, "song" | "track")
        || id != key
        || slug.len() > 200
        || !slug.bytes().any(|byte| byte.is_ascii_alphanumeric())
        || !slug
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        return None;
    }
    Some(format!("https://www.shazam.com/song/{id}/{slug}"))
}

fn recognition(result: Result<(ShazamTrack, u128)>) -> Value {
    match result {
        Ok((hit, _)) if text(&hit.title).is_some() && text(&hit.subtitle).is_some() => {
            let mut report = json!({
                "status": "matched",
                "artist": text(&hit.subtitle),
                "title": text(&hit.title),
                "isrc": hit.isrc.as_deref().and_then(text),
            });
            if let Some(genre) = hit
                .genres
                .as_ref()
                .and_then(|genres| genres.primary.as_deref())
                .and_then(text)
                .filter(|genre| genre.len() <= 128)
            {
                report["primary_genre"] = genre.into();
            }
            if let Some(url) = shazam_track_url(&hit.key, &hit.url) {
                report["track_url"] = url.into();
            }
            report
        }
        Err(e) if e.downcast_ref::<ShazamNoMatch>().is_some() => json!({"status":"no_match"}),
        _ => json!({"status":"unavailable"}),
    }
}

fn verify_audio(path: &Path) -> Value {
    match onetagger_player::verify_audio(path) {
        Ok(audio) => json!({
            "status": "decoded",
            "frames": audio.frames,
            "sample_rate": audio.sample_rate,
            "channels": audio.channels,
            "checksum_verified": audio.checksum_verified,
        }),
        Err(error) => json!({
            "status": "failed",
            "detail": error.to_string().chars().take(256).collect::<String>(),
        }),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    path: PathBuf,
}

pub(super) fn run(
    input: impl Read,
    output: impl Write,
    recognize: bool,
    check_audio: bool,
) -> Result<()> {
    inspect(
        input,
        output,
        check_audio,
        recognize.then_some(|path: &Path| Shazam::recognize_from_file(path)),
    )
}

fn inspect(
    input: impl Read,
    mut output: impl Write,
    check_audio: bool,
    recognize: Option<impl FnOnce(&Path) -> Result<(ShazamTrack, u128)>>,
) -> Result<()> {
    let mut bytes = vec![];
    input.take(65_537).read_to_end(&mut bytes)?;
    ensure!(bytes.len() <= 65_536, "File request exceeds 64 KiB");
    ensure!(
        bytes.iter().find(|b| !b.is_ascii_whitespace()) == Some(&b'{'),
        "Expected a JSON object"
    );
    let Request { path } = serde_json::from_slice(&bytes)?;
    let path = path.as_path();
    ensure!(path.is_absolute(), "Select an absolute file path");
    ensure!(
        fs::metadata(path)
            .context("Cannot access this file")?
            .is_file(),
        "Select a regular audio file"
    );
    let original = Handle::from_path(path)?;
    let before = original.as_file().metadata()?;
    let embedded = tags(path);
    let (audio, recognition) = match (check_audio, recognize) {
        // Verification and recognition use independent, read-only decoders. Overlap the
        // full decode with recognition without starting another Shazam request.
        (true, Some(lookup))
            if std::thread::available_parallelism().is_ok_and(|cores| cores.get() > 1) =>
        {
            std::thread::scope(|scope| -> Result<_> {
                let verification = std::thread::Builder::new()
                    .name("verify-audio".into())
                    .spawn_scoped(scope, || verify_audio(path));
                match verification {
                    Ok(worker) => {
                        let report = recognition(lookup(path));
                        let audio = worker
                            .join()
                            .map_err(|_| anyhow::anyhow!("Audio verification stopped"))?;
                        Ok((audio, report))
                    }
                    Err(_) => Ok((verify_audio(path), recognition(lookup(path)))),
                }
            })?
        }
        (check_audio, lookup) => (
            if check_audio {
                verify_audio(path)
            } else {
                json!({"status":"not_checked"})
            },
            lookup.map_or_else(
                || json!({"status":"not_requested"}),
                |lookup| recognition(lookup(path)),
            ),
        ),
    };
    let current = Handle::from_path(path).context("File disappeared during inspection")?;
    let after = current.as_file().metadata()?;
    ensure!(
        original == current
            && before.len() == after.len()
            && before.modified()? == after.modified()?,
        "File changed during inspection"
    );
    serde_json::to_writer(
        &mut output,
        &json!({"schema":1,"embedded":embedded,"recognition":recognition,"audio":audio}),
    )?;
    writeln!(output)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn inspect_path(path: &Path, check_audio: bool) -> Result<Value> {
        let request = json!({"path":path}).to_string();
        let mut output = vec![];
        run(request.as_bytes(), &mut output, false, check_audio)?;
        Ok(serde_json::from_slice(&output)?)
    }
    #[test]
    fn file_check_is_read_only_and_does_not_require_recognition_or_tags() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let source = include_bytes!("../../onetagger-player/test-fixtures/tone.wav");
        let path = dir.path().join("clip.wav");
        fs::write(&path, source)?;
        let quick = inspect_path(&path, false)?;
        assert_eq!(quick["audio"]["status"], "not_checked");
        assert_eq!(quick["recognition"]["status"], "not_requested");
        let full = inspect_path(&path, true)?;
        assert_eq!(full["audio"]["status"], "decoded", "{full}");
        assert!(full["audio"]["frames"].as_u64().unwrap() > 0);
        assert_eq!(fs::read(&path)?.as_slice(), source);
        fs::write(&path, &source[..source.len() / 2])?;
        assert_eq!(inspect_path(&path, true)?["audio"]["status"], "failed");
        assert!(inspect_path(dir.path(), false).is_err());
        assert!(inspect_path(Path::new("relative.wav"), false).is_err());
        Ok(())
    }

    #[test]
    fn embedded_and_recognized_identity_are_independent_and_keep_editions() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("test ü.flac");
        fs::write(
            &path,
            include_bytes!("../../onetagger-player/test-fixtures/tone.flac"),
        )?;
        let mut tag = Tag::load_file(&path, true)?;
        for (field, value) in [
            (Field::Artist, "Example Artist"),
            (Field::Title, "Sample"),
            (Field::Version, "Dub Mix"),
            (Field::ISRC, "USAAA2600001"),
            (Field::BPM, "128"),
            (Field::Key, "Am"),
        ] {
            tag.tag_mut().set_field(field, vec![value.into()], true);
        }
        tag.tag_mut().save_file(&path)?;
        drop(tag);
        let before = fs::read(&path)?;
        let request = json!({"path":path}).to_string();
        let mut output = vec![];
        inspect(
            request.as_bytes(),
            &mut output,
            true,
            Some(|_: &Path| {
                Ok((
                    serde_json::from_value(json!({
                        "title": "Sample (Radio Edit)", "subtitle": "Second Artist",
                        "key": "42", "sections": [],
                        "url": "https://shazam.com/track/42/sample-radio_edit?referrer=test#details",
                        "isrc": "USAAA2600002", "genres": {"primary": "  Electronic  "},
                    }))?,
                    2000,
                ))
            }),
        )?;
        let result: Value = serde_json::from_slice(&output)?;
        assert_eq!(
            result["embedded"],
            json!({"status":"read","artist":"Example Artist","title":"Sample",
            "version":"Dub Mix","isrc":"USAAA2600001","bpm":"128","key":"Am"})
        );
        assert_eq!(
            result["recognition"],
            json!({
                "status": "matched", "artist": "Second Artist", "title": "Sample (Radio Edit)",
                "isrc": "USAAA2600002", "primary_genre": "Electronic",
                "track_url": "https://www.shazam.com/song/42/sample-radio_edit",
            })
        );
        assert_eq!(result["audio"]["checksum_verified"], true);
        assert_eq!(fs::read(&path)?, before);

        for (error, expected) in [
            (ShazamNoMatch.into(), "no_match"),
            (anyhow::anyhow!("offline"), "unavailable"),
        ] {
            output.clear();
            inspect(
                request.as_bytes(),
                &mut output,
                false,
                Some(|_: &Path| Err(error)),
            )?;
            let result: Value = serde_json::from_slice(&output)?;
            assert_eq!(result["recognition"]["status"], expected);
            assert_eq!(result["embedded"]["version"], "Dub Mix");
        }
        Ok(())
    }

    #[test]
    fn invalid_or_absent_shazam_evidence_does_not_hide_a_match() -> Result<()> {
        let expected = json!({"status":"matched","artist":"Artist","title":"Song","isrc":null});
        for id in [
            "",
            "0",
            "042",
            "+42",
            " 42",
            "42/11",
            "４２",
            "18446744073709551616",
        ] {
            let payload = json!({
                "title": "Song", "subtitle": "Artist", "key": id,
                "sections": [], "url": format!("https://www.shazam.com/song/{id}/song"),
            });
            let hit = serde_json::from_value(payload.clone())?;
            assert_eq!(recognition(Ok((hit, 2000))), expected, "{id}");

            for genre in ["".to_owned(), "Elec\ntronic".to_owned(), "é".repeat(65)] {
                let mut payload = payload.clone();
                payload["genres"] = json!({"primary": genre});
                let hit = serde_json::from_value(payload)?;
                assert_eq!(recognition(Ok((hit, 2000))), expected);
            }
        }
        Ok(())
    }

    #[test]
    fn shazam_track_links_require_a_matching_id_and_a_safe_provider_slug() {
        let canonical = "https://www.shazam.com/song/6812477273/flower-in-a-hurricane";
        assert_eq!(
            shazam_track_url("6812477273", canonical).as_deref(),
            Some(canonical)
        );
        for url in [
            "",
            "http://www.shazam.com/song/42/song",
            "https://www.shazam.com.example.test/song/42/song",
            "https://www.shazam.com@example.test/song/42/song",
            "https://www.shazam.com:443/song/42/song",
            "https://www.shazam.com/album/42/song",
            "https://www.shazam.com/song/43/song",
            "https://www.shazam.com/song/042/song",
            "https://www.shazam.com/song/42",
            "https://www.shazam.com/track/42/",
            "https://www.shazam.com/song/42/-_",
            "https://www.shazam.com/song/42/one/two",
            "https://www.shazam.com/song/42/%2e%2e",
            "https://www.shazam.com/song/42/chanson-é",
        ] {
            assert_eq!(shazam_track_url("42", url), None, "{url}");
        }
        let too_long = format!("https://www.shazam.com/song/42/{}", "x".repeat(201));
        assert!(shazam_track_url("42", &too_long).is_none());
    }

    #[test]
    fn changed_files_and_invalid_requests_produce_no_partial_report() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("tone.wav");
        let fixture = include_bytes!("../../onetagger-player/test-fixtures/tone.wav");
        let request = json!({"path":path}).to_string();
        let mut output = vec![];
        for check_audio in [false, true] {
            fs::write(&path, fixture)?;
            let error = inspect(
                request.as_bytes(),
                &mut output,
                check_audio,
                Some(|path: &Path| {
                    fs::write(path, b"changed during inspection")?;
                    Err(anyhow::anyhow!("offline"))
                }),
            )
            .unwrap_err();
            assert!(error.to_string().contains("changed"));
            assert!(output.is_empty());
        }
        for request in [
            json!({"path":path,"recognize":true}).to_string(),
            json!([path]).to_string(),
            format!(r#"{{"path":{},"path":{}}}"#, json!(path), json!(path)),
            " ".repeat(65_537),
        ] {
            assert!(run(request.as_bytes(), &mut output, false, false).is_err());
        }
        assert!(output.is_empty());
        Ok(())
    }

    #[test]
    fn vorbis_version_and_subtitle_preserve_distinct_editions() -> Result<()> {
        let dir = tempfile::tempdir()?;
        for (name, bytes) in [
            (
                "test.flac",
                &include_bytes!("../../onetagger-player/test-fixtures/tone.flac")[..],
            ),
            (
                "test.ogg",
                &include_bytes!("../../onetagger-player/test-fixtures/tone.ogg")[..],
            ),
        ] {
            let path = dir.path().join(name);
            fs::write(&path, bytes)?;
            let mut tag = Tag::load_file(&path, true)?;
            tag.tag_mut()
                .set_raw("VERSION", vec!["Copper Dub".into()], true);
            tag.tag_mut().save_file(&path)?;
            let embedded = tags(&path);
            assert_eq!(embedded["version"], "Copper Dub");
            assert!(embedded.get("version_conflict").is_none());
            tag.tag_mut()
                .set_field(Field::Version, vec!["Radio Edit".into()], true);
            tag.tag_mut().save_file(&path)?;
            let embedded = tags(&path);
            assert_eq!(embedded["version"], "Radio Edit / Copper Dub");
            assert_eq!(embedded["version_conflict"], true);
        }
        Ok(())
    }

    #[test]
    fn punctuation_in_an_id3_edition_is_preserved() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("edit.mp3");
        fs::write(
            &path,
            include_bytes!("../../onetagger-player/test-fixtures/tone.mp3"),
        )?;
        let mut tag = Tag::load_file(&path, true)?;
        tag.tag_mut()
            .set_field(Field::Version, vec!["Live, Berlin".into()], true);
        tag.tag_mut().save_file(&path)?;
        let embedded = tags(&path);
        assert_eq!(embedded["version"], "Live, Berlin");
        assert!(embedded.get("version_conflict").is_none());
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn tags_after_a_large_sparse_wav_data_chunk_can_be_read_without_decoding() -> Result<()> {
        use std::io::{Seek, SeekFrom};
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("large.wav");
        let sample_bytes = 1_u32 << 31;
        let info = b"LIST\x12\x00\x00\x00INFOINAM\x06\x00\x00\x00Trial\0";
        let mut file = fs::File::create(&path)?;
        file.write_all(b"RIFF")?;
        file.write_all(&(36 + sample_bytes + info.len() as u32).to_le_bytes())?;
        file.write_all(
            b"WAVEfmt \x10\0\0\0\x01\0\x01\0\x44\xac\0\0\x88\x58\x01\0\x02\0\x10\0data",
        )?;
        file.write_all(&sample_bytes.to_le_bytes())?;
        file.seek(SeekFrom::Current(i64::from(sample_bytes)))?;
        file.write_all(info)?;
        drop(file);
        let result = inspect_path(&path, false)?;
        assert_eq!(result["embedded"]["title"], "Trial");
        assert_eq!(result["audio"]["status"], "not_checked");
        Ok(())
    }
}

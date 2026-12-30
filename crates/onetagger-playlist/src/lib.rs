#[macro_use] extern crate anyhow;

use anyhow::Error;
use std::path::{Component, Path, PathBuf};
use serde::{Serialize, Deserialize};
use base64::Engine;
use onetagger_tag::EXTENSIONS;
use url::Url;

pub const PLAYLIST_EXTENSIONS: [&str; 2] = ["m3u", "m3u8"];

// Playlist info from UI
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UIPlaylist {
    // base64
    pub data: String,
    pub filename: String,
    pub format: PlaylistFormat,
    #[serde(default, rename = "basePath", skip_serializing_if = "Option::is_none")]
    pub base_path: Option<PathBuf>,
}

impl UIPlaylist {
    pub fn get_files(&self) -> Result<Vec<PathBuf>, Error> {
        let files = match self.format {
            PlaylistFormat::M3U => {
                // Decode base64 from JS
                let bytes = base64::engine::general_purpose::STANDARD.decode(self.data.split_once(";base64,").ok_or(anyhow!("Invalid playlist data URL"))?.1.trim())?;
                let m3u = String::from_utf8(bytes)?;
                get_files_from_m3u(&m3u, None)
            }
        };
        // A browser upload does not supply its original parent directory.
        // An explicit host folder is the only base allowed for relative entries.
        let mut files: Vec<_> = files.into_iter().filter(|path| is_audio_file(path)).collect();
        if files.iter().all(|path| path.is_absolute()) {
            return Ok(files);
        }
        let base = self.base_path.as_deref().ok_or_else(|| anyhow!(
            "This uploaded playlist contains relative audio paths. Set a playlist folder on the OneTagger host, open the playlist by its path there, or upload absolute paths."
        ))?;
        if !base.is_absolute() || !base.is_dir() {
            return Err(anyhow!("The playlist folder must be an existing absolute directory on the OneTagger host."));
        }
        for path in &mut files {
            if !path.is_absolute() {
                // On Windows, rooted paths without a drive and drive-relative
                // paths can replace part of the base when passed to Path::join.
                if matches!(path.components().next(), Some(Component::Prefix(_) | Component::RootDir)) {
                    return Err(anyhow!("A playlist path uses a drive or root without an absolute path. Use fully qualified paths or ordinary relative paths."));
                }
                *path = base.join(&*path);
            }
        }
        Ok(files)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PlaylistFormat {
    M3U
}


/// Get files from any playlist format
pub fn get_files_from_playlist_file(path: impl AsRef<Path>) -> Result<Vec<PathBuf>, Error> {
    let path = path.as_ref();
    if !has_extension(path, &PLAYLIST_EXTENSIONS) {
        return Err(anyhow!("Unsupported playlist: {}", path.display()));
    }
    let data = std::fs::read_to_string(path)?;
    Ok(get_files_from_m3u(&data, path.parent().map(Path::to_owned)))
}

fn has_extension(path: &Path, extensions: &[&str]) -> bool {
    path.extension().and_then(|ext| ext.to_str())
        .is_some_and(|ext| extensions.iter().any(|known| ext.eq_ignore_ascii_case(known)))
}

pub fn is_audio_file(path: &Path) -> bool {
    has_extension(path, &EXTENSIONS)
}

/// Plain M3U entries are filesystem paths. Only file URIs have percent escapes.
/// macOS AppleDouble companions (`._name`) are left out.
pub fn get_files_from_m3u(m3u: &str, base_path: Option<PathBuf>) -> Vec<PathBuf> {
    let entries = m3u.trim_start_matches('\u{feff}').split(['\r', '\n']).filter_map(|entry| {
        if entry.trim().is_empty() || entry.starts_with('#') {
            return None;
        }
        if entry.get(..5).is_some_and(|prefix| prefix.eq_ignore_ascii_case("file:")) {
            // The URL parser normalizes a rootless "file:track.mp3" to a
            // rooted URL. A malformed file URI must not select another file.
            if !entry[5..].starts_with('/') {
                return None;
            }
            return Url::parse(entry).ok()?.to_file_path().ok();
        }
        if entry.split_once("://").is_some_and(|(scheme, _)| {
            scheme.len() > 1 && scheme.bytes().next().is_some_and(|c| c.is_ascii_alphabetic())
                && scheme.bytes().all(|c| c.is_ascii_alphanumeric() || b"+.-".contains(&c))
        }) {
            return None;
        }
        Some(base_path.as_deref().unwrap_or(Path::new("")).join(entry))
    });
    onetagger_tag::without_apple_double(entries, &"a playlist")
}

/// Generate an M3U playlist without re-copying earlier paths for every entry.
pub fn create_m3u_playlist(paths: &[PathBuf]) -> String {
    let mut playlist = String::from("#EXTM3U\r\n");
    for path in paths {
        let entry = path.to_string_lossy();
        if entry.starts_with('#') { playlist.push_str("./"); }
        playlist.push_str(&entry);
        playlist.push_str("\r\n");
    }
    playlist
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uploaded_playlist_rejects_relative_audio_even_if_it_exists_in_the_working_directory() {
        let relative = PathBuf::from("../onetagger-player/test-fixtures/tone.wav");
        let absolute = relative.canonicalize().unwrap();
        let exported = create_m3u_playlist(&[absolute.clone(), relative]);
        let ui = UIPlaylist { filename: "mix.m3u8".into(), format: PlaylistFormat::M3U, base_path: None,
            data: format!("data:audio/x-mpegurl;base64,{}", base64::engine::general_purpose::STANDARD.encode(&exported)) };
        assert!(ui.get_files().unwrap_err().to_string().contains("relative audio paths"));
        assert_eq!(get_files_from_m3u("tone.wav\r\n", Some(absolute.parent().unwrap().to_owned())), vec![absolute]);
    }

    #[test]
    fn uploaded_playlist_uses_only_an_explicit_host_folder_and_preserves_order() {
        let base = std::env::current_dir().unwrap();
        let absolute = base.join("literal%20 – 日本.flac");
        let uri = Url::from_file_path(base.join("escaped file.mp3")).unwrap();
        let entries = format!("#EXTM3U\r\nMix%20One – 日本.wav\nhttps://example.invalid/no.wav\n{}\n{uri}\nnotes.txt\n",
            absolute.display());
        let mut upload = UIPlaylist { filename: "mix.m3u8".into(), format: PlaylistFormat::M3U,
            data: format!("data:audio/x-mpegurl;base64,{}", base64::engine::general_purpose::STANDARD.encode(entries)),
            base_path: Some(PathBuf::from(".")) };
        assert!(upload.get_files().is_err(), "relative base cannot use the process working directory");
        upload.base_path = Some(base.join("Cargo.toml"));
        assert!(upload.get_files().is_err(), "a file cannot be a playlist folder");
        upload.base_path = Some(base.clone());
        assert_eq!(upload.get_files().unwrap(), vec![
            base.join("Mix%20One – 日本.wav"), absolute, base.join("escaped file.mp3"),
        ]);
    }

    #[cfg(windows)]
    #[test]
    fn uploaded_playlist_cannot_reinterpret_drive_relative_entries() {
        let base = std::env::current_dir().unwrap();
        for entry in [r"C:track.wav", r"\music\track.wav"] {
            let upload = UIPlaylist { filename: "mix.m3u8".into(), format: PlaylistFormat::M3U,
                data: format!("data:audio/x-mpegurl;base64,{}", base64::engine::general_purpose::STANDARD.encode(entry)),
                base_path: Some(base.clone()) };
            assert!(upload.get_files().is_err(), "{entry}");
        }
    }

    #[test]
    fn ordinary_paths_and_file_uris_round_trip_independently() {
        let root = std::env::current_dir().unwrap();
        let literal = root.join("Mix%20One – 日本.mp3");
        let space = root.join("Mix One – 日本.mp3");
        let paths = vec![literal.clone(), space.clone()];
        let exported = create_m3u_playlist(&paths);
        assert_eq!(exported, format!("#EXTM3U\r\n{}\r\n{}\r\n", literal.display(), space.display()));
        assert_eq!(get_files_from_m3u(&exported, None), paths);
        let uri = Url::from_file_path(&literal).unwrap();
        let inputs = format!("\u{feff}#EXTM3U\rMix%20One – 日本.mp3\r\n{uri}\nhttps://example.com/live.mp3\n");
        assert_eq!(get_files_from_m3u(&inputs, Some(root.clone())), vec![literal.clone(), literal]);
        assert!(get_files_from_m3u("file:track.mp3\nHTTPS://example.invalid/track.mp3\n", Some(root)).is_empty());
        let ui = UIPlaylist { filename: "mix.m3u8".into(), format: PlaylistFormat::M3U, base_path: None,
            data: format!("data:audio/x-mpegurl;base64,{}", base64::engine::general_purpose::STANDARD.encode(exported)) };
        assert_eq!(ui.get_files().unwrap(), paths);
    }

    #[test]
    fn apple_double_entries_are_skipped_from_host_and_uploaded_playlists() {
        // macOS "._" companions keep Finder metadata, not audio (#133).
        let root = std::env::current_dir().unwrap();
        let companion = Url::from_file_path(root.join("Crate").join("._Track.mp3")).unwrap();
        let entries = format!("#EXTM3U\r\n._Intro.mp3\r\nCrate/._Track.flac\r\n{companion}\r\n\
            Crate/Track.mp3\r\n.Hidden.mp3\r\nTrack._Remix.wav\r\n{}\r\n", root.join("._Outro.aiff").display());
        let expected = vec![root.join("Crate/Track.mp3"), root.join(".Hidden.mp3"), root.join("Track._Remix.wav")];
        assert_eq!(get_files_from_m3u(&entries, Some(root.clone())), expected);
        let upload = UIPlaylist { filename: "crate.m3u8".into(), format: PlaylistFormat::M3U, base_path: Some(root.clone()),
            data: format!("data:audio/x-mpegurl;base64,{}", base64::engine::general_purpose::STANDARD.encode(&entries)) };
        assert_eq!(upload.get_files().unwrap(), expected);
        let host = std::env::temp_dir().join(format!("onetagger-playlist-apple-double-{}", std::process::id()));
        std::fs::create_dir_all(&host).unwrap();
        let playlist = host.join("crate.m3u");
        std::fs::write(&playlist, "._Track.mp3\nTrack.mp3\n").unwrap();
        let files = get_files_from_playlist_file(&playlist);
        std::fs::remove_dir_all(&host).unwrap();
        assert_eq!(files.unwrap(), vec![host.join("Track.mp3")]);
    }
}

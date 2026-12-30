// TODO: Use log & anyhow somewhere
#[cfg(feature = "tag")]
#[macro_use] extern crate log;
#[cfg(feature = "tag")]
#[macro_use] extern crate anyhow;

use serde::{Serialize, Deserialize};
use std::path::PathBuf;
use std::time::Duration;
use anyhow::Error;

#[cfg(feature = "tag")]
use std::collections::HashMap;
#[cfg(feature = "tag")]
use std::path::Path;

#[cfg(feature = "tag")]
pub mod id3;
#[cfg(feature = "tag")]
pub mod flac;
#[cfg(feature = "tag")]
pub mod mp4;
#[cfg(feature = "tag")]
pub mod vorbis;
#[cfg(feature = "tag")]
mod wav;
#[cfg(feature = "tag")]
pub mod file_ops;

// Supported extensions
pub static EXTENSIONS : [&'static str; 11] = ["mp3", "flac", "aif", "aiff", "m4a", 
    "mp4", "wav", "ogg", "opus", "spx", "oga"];

/// True for a macOS AppleDouble companion (`._name`). A Mac writes one beside a
/// file copied to another filesystem to keep Finder metadata, so `._Track.mp3`
/// holds no audio despite its extension.
pub fn is_apple_double(path: &std::path::Path) -> bool {
    path.file_name().is_some_and(|name| name.as_encoded_bytes().starts_with(b"._"))
}

/// Leave AppleDouble companions out of a folder or playlist input and log how many were skipped.
#[cfg(feature = "tag")]
pub fn without_apple_double(files: impl IntoIterator<Item = PathBuf>, input: &dyn std::fmt::Display) -> Vec<PathBuf> {
    let mut skipped = 0usize;
    let files: Vec<PathBuf> = files.into_iter().filter(|path| {
        let companion = is_apple_double(path);
        skipped += usize::from(companion);
        !companion
    }).collect();
    if skipped > 0 {
        info!("Skipped {skipped} macOS AppleDouble file(s) (._*) in {input}");
    }
    files
}

#[cfg(feature = "tag")]
pub enum Tag {
    FLAC(flac::FLACTag),
    ID3(id3::ID3Tag),
    MP4(mp4::MP4Tag),
    Vorbis(vorbis::VorbisTag)
}

#[cfg(feature = "tag")]
impl Tag {
    pub fn load_file(path: impl AsRef<Path>, allow_new: bool) -> Result<Tag, Error> {
        let ext = path.as_ref().extension().ok_or(anyhow!("Missing extension"))?.to_ascii_lowercase();
        // FLAC
        if ext == "flac" {
            return Ok(Tag::FLAC(flac::FLACTag::load_file(path)?));
        }
        // MP4
        if ext == "m4a" || ext == "mp4" {
            return Ok(Tag::MP4(mp4::MP4Tag::load_file(path)?));
        }

        // Vorbis
        if ext == "ogg" || ext == "opus" || ext == "oga" || ext == "spx" {
            return Ok(Tag::Vorbis(vorbis::VorbisTag::load_file(path)?));
        }

        // ID3
        let tag = if allow_new {
            id3::ID3Tag::load_or_new(path)?
        } else {
            id3::ID3Tag::load_file(path)?
        };
        Ok(Tag::ID3(tag))
    }

    // Set proper separators for every format
    pub fn set_separators(&mut self, separators: &TagSeparators) {
        match self {
            Tag::FLAC(tag) => tag.set_separator(separators.vorbis.as_ref().unwrap_or(&String::new())),
            Tag::ID3(tag) => tag.set_separator(&separators.id3),
            Tag::MP4(tag) => tag.set_separator(&separators.mp4),
            Tag::Vorbis(tag) => tag.set_separator(separators.vorbis.as_ref().unwrap_or(&String::new())),
        }
    }

    // Get generic
    pub fn tag(&self) -> Box<&dyn TagImpl> {
        match self {
            Tag::FLAC(tag) => Box::new(tag),
            Tag::ID3(tag) => Box::new(tag),
            Tag::MP4(tag) => Box::new(tag),
            Tag::Vorbis(tag) => Box::new(tag),
        }
    }
    pub fn tag_mut(&mut self) -> Box<&mut dyn TagImpl> {
        match self {
            Tag::FLAC(tag) => Box::new(tag),
            Tag::ID3(tag) => Box::new(tag),
            Tag::MP4(tag) => Box::new(tag),
            Tag::Vorbis(tag) => Box::new(tag)
        }
    }

    // Get format
    pub fn format(&self) -> AudioFileFormat {
        match self {
            Tag::FLAC(_) => AudioFileFormat::FLAC,
            Tag::MP4(_) => AudioFileFormat::MP4,
            Tag::ID3(id3) => match id3.format {
                id3::ID3AudioFormat::MP3 => AudioFileFormat::MP3,
                id3::ID3AudioFormat::AIFF => AudioFileFormat::AIFF,
                id3::ID3AudioFormat::WAV => AudioFileFormat::WAV
            },
            Tag::Vorbis(_) => AudioFileFormat::OGG
        }
    }
}

#[cfg(feature = "tag")]
pub trait TagImpl {
    /// Write file to path, using Path because of object safety
    fn save_file(&mut self, path: &Path) -> Result<(), Error>;

    /// Since all formats right now support separators
    fn set_separator(&mut self, separator: &str);
    /// Get the separator
    fn get_separator(&self) -> Option<String>;

    /// Get all string tags
    fn all_tags(&self) -> HashMap<String, Vec<String>>;

    /// Set/Get dates
    fn get_date(&self) -> Option<TagDate>;
    fn set_date(&mut self, date: &TagDate, overwrite: bool);
    fn set_publish_date(&mut self, date: &TagDate, overwrite: bool);

    /// Get/Set rating as 1 - 5 stars value
    fn get_rating(&self) -> Option<u8>;
    fn set_rating(&mut self, rating: u8, overwrite: bool);

    /// Set/Get album art
    fn set_art(&mut self, kind: CoverType, mime: &str, description: Option<&str>, data: Vec<u8>);
    /// To not load all album arts
    fn has_art(&self) -> bool;
    fn get_art(&self) -> Vec<Picture>;
    fn remove_art(&mut self, kind: CoverType);

    /// Set/Get named field
    fn set_field(&mut self, field: Field, value: Vec<String>, overwrite: bool);
    fn get_field(&self, field: Field) -> Option<Vec<String>>;

    /// Set/Get by tag field name
    fn set_raw(&mut self, tag: &str, value: Vec<String>, overwrite: bool);
    fn get_raw(&self, tag: &str) -> Option<Vec<String>>;
    fn remove_raw(&mut self, tag: &str);

    /// Set lyrics. Returns whether the requested lyric field is available after the edit.
    fn set_lyrics(&mut self, lyrics: &Lyrics, synced: bool, overwrite: bool) -> bool;

    /// Set track number (because formats like MP3 and M4A use custom format)
    /// Track number is string because of platforms like discogs
    fn set_track_number(&mut self, track_number: &str, track_total: Option<u16>, overwrite: bool);

    /// Set whether the track is explicit
    fn set_explicit(&mut self, explicit: bool);
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TagSeparators {
    pub id3: String,
    pub vorbis: Option<String>,
    pub mp4: String
}

impl Default for TagSeparators {
    fn default() -> Self {
        TagSeparators {
            id3: ", ".to_string(),
            vorbis: None,
            mp4: ", ".to_string()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AudioFileFormat {
    FLAC, AIFF, MP3, MP4, WAV, OGG
}

impl AudioFileFormat {
    // Recognize format from extension
    pub fn from_extension(ext: &str) -> Option<AudioFileFormat> {
        match &ext.to_lowercase()[..] {
            "flac" => Some(AudioFileFormat::FLAC),
            "aiff" | "aif" => Some(AudioFileFormat::AIFF),
            "mp3" => Some(AudioFileFormat::MP3),
            "m4a" | "mp4" => Some(AudioFileFormat::MP4),
            "wav" => Some(AudioFileFormat::WAV),
            "ogg" | "opus" | "spx" | "oga" => Some(AudioFileFormat::OGG),
            _ => None
        }
    }
}

/// Tag fields from UI
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[repr(C)]
pub struct FrameName {
    pub id3: String,
    pub vorbis: String,
    pub mp4: String
}

impl FrameName {
    /// All formats the same Frame name
    pub fn same(name: &str) -> FrameName {
        FrameName {
            id3: name.to_string(),
            vorbis: name.to_string(),
            mp4: name.to_string()
        }
    }

    /// Shorthand for creating
    pub fn new(id3: &str, vorbis: &str, mp4: &str) -> FrameName {
        FrameName { id3: id3.to_string(), vorbis: vorbis.to_string(), mp4: mp4.to_string() }
    }

    /// Get raw value by format
    pub fn by_format(&self, format: &AudioFileFormat) -> String {
        match format.to_owned() {
            AudioFileFormat::AIFF => self.id3.to_string(),
            AudioFileFormat::MP3 => self.id3.to_string(),
            AudioFileFormat::WAV => self.id3.to_string(),
            AudioFileFormat::FLAC => self.vorbis.to_string(),
            AudioFileFormat::MP4 => self.mp4.to_string(),
            AudioFileFormat::OGG => self.vorbis.to_string()
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub kind: CoverType,
    pub data: Vec<u8>,
    pub description: String,
    pub mime: String
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub enum CoverType {
    CoverFront,
    CoverBack,
    Other,
    Artist,
    Icon,
    OtherIcon,
    Leaflet,
    Media,
    LeadArtist,
    Conductor,
    Band,
    Composer,
    Lyricist,
    RecordingLocation,
    DuringRecording,
    DuringPerformance,
    ScreenCapture,
    BrightFish,
    Illustration,
    BandLogo,
    PublisherLogo,
    Undefined
}

impl CoverType {
    // Get all the types
    pub fn types() -> [CoverType; 22] {
        [CoverType::CoverFront, CoverType::CoverBack, CoverType::Other, CoverType::Artist,
        CoverType::Icon, CoverType::OtherIcon, CoverType::Leaflet, CoverType::Media, CoverType::LeadArtist,
        CoverType::Conductor, CoverType::Band, CoverType::Composer, CoverType::Lyricist,
        CoverType::RecordingLocation, CoverType::DuringRecording, CoverType::DuringPerformance,
        CoverType::ScreenCapture, CoverType::BrightFish, CoverType::Illustration, CoverType::BandLogo,
        CoverType::PublisherLogo, CoverType::Undefined]
    }
}

#[derive(Debug, Clone)]
pub struct TagDate {
    pub year: i32,
    pub month: Option<u8>,
    pub day: Option<u8>
}

impl TagDate {
    // If has day and month
    pub fn has_md(&self) -> bool {
        self.month.is_some() && self.day.is_some()
    }

    /// Read a calendar date with year, month or day precision, optionally followed by a time.
    pub fn parse(value: &str) -> Option<Self> {
        let value = value.trim();
        let digits = |start: usize, end: usize| value.get(start..end)
            .filter(|text| text.bytes().all(|byte| byte.is_ascii_digit()));
        let year = digits(0, 4)?.parse().ok()?;
        if value.len() == 4 {
            return Some(Self { year, month: None, day: None });
        }
        let separator = *value.as_bytes().get(4)?;
        if !matches!(separator, b'-' | b'/') {
            return None;
        }
        let month: u8 = digits(5, 7)?.parse().ok()?;
        chrono::NaiveDate::from_ymd_opt(year, month.into(), 1)?;
        if value.len() == 7 {
            return Some(Self { year, month: Some(month), day: None });
        }
        if value.as_bytes().get(7) != Some(&separator)
            || !value.get(10..).is_some_and(|rest| rest.is_empty() || rest.starts_with(['T', ' ']))
        {
            return None;
        }
        let day: u8 = digits(8, 10)?.parse().ok()?;
        chrono::NaiveDate::from_ymd_opt(year, month.into(), day.into())?;
        Some(Self { year, month: Some(month), day: Some(day) })
    }
}

impl std::fmt::Display for TagDate {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{:04}", self.year)?;
        if let Some(month) = self.month {
            write!(formatter, "-{month:02}")?;
            if let Some(day) = self.day {
                write!(formatter, "-{day:02}")?;
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Field {
    Title,
    Artist,
    Album,
    AlbumArtist,
    Key,
    BPM,
    Genre,
    Style,
    Label,
    ISRC,
    CatalogNumber,
    Version,
    TrackNumber,
    Duration,
    Remixer,
    Mood,
    TrackTotal,
    DiscNumber,
}

impl Field {
    /// Get tag name by format
    pub fn by_format(&self, format: &AudioFileFormat) -> &'static str {
        match format {
            AudioFileFormat::FLAC => self.vorbis(),
            AudioFileFormat::AIFF => self.id3(),
            AudioFileFormat::WAV => self.id3(),
            AudioFileFormat::MP3 => self.id3(),
            AudioFileFormat::MP4 => self.mp4(),
            AudioFileFormat::OGG => self.vorbis(),
        }
    }

    /// Convert to ID3 frame name
    pub fn id3(&self) -> &'static str {
        match self {
            Field::Title => "TIT2",
            Field::Artist => "TPE1",
            Field::AlbumArtist => "TPE2",
            Field::Album => "TALB",
            Field::Key => "TKEY",
            Field::BPM => "TBPM",
            Field::Genre => "TCON",
            Field::Label => "TPUB",
            Field::Style => "STYLE",
            Field::ISRC => "TSRC",
            Field::CatalogNumber => "CATALOGNUMBER",
            Field::Version => "TIT3",
            Field::TrackNumber => "TRCK",
            Field::Duration => "TLEN",
            Field::Remixer => "TPE4",
            Field::Mood => "TMOO",
            Field::TrackTotal => "TRCK",
            Field::DiscNumber => "TPOS",
        }
    }

    /// Convert to VORBIS frame name
    pub fn vorbis(&self) -> &'static str {
        match self {
            Field::Title => "TITLE",
            Field::Artist => "ARTIST",
            Field::AlbumArtist => "ALBUMARTIST",
            Field::Album => "ALBUM",
            Field::Key => "INITIALKEY",
            Field::BPM => "BPM",
            Field::Genre => "GENRE",
            Field::Label => "PUBLISHER",
            Field::Style => "STYLE",
            Field::ISRC => "ISRC",
            Field::CatalogNumber => "CATALOGNUMBER",
            Field::Version => "SUBTITLE",
            Field::TrackNumber => "TRACKNUMBER",
            Field::Duration => "LENGTH",
            Field::Remixer => "REMIXER",
            Field::Mood => "MOOD",
            Field::TrackTotal => "TRACKTOTAL",
            Field::DiscNumber => "DISCNUMBER",
        }
    }

    /// Convert to MP4 frame name
    pub fn mp4(&self) -> &'static str {
        match self {
            Field::Title => "©nam",
            Field::Artist => "©ART",
            Field::AlbumArtist => "aART",
            Field::Album => "©alb",
            Field::BPM => "tmpo",
            Field::Genre => "©gen",
            Field::Label => "com.apple.iTunes:LABEL",
            Field::ISRC => "com.apple.iTunes:ISRC",
            Field::CatalogNumber => "com.apple.iTunes:CATALOGNUMBER",
            Field::Version => "desc",
            Field::TrackNumber => "trkn",
            Field::Remixer => "com.apple.iTunes:REMIXER",
            Field::Key => "com.apple.iTunes:initialkey",
            Field::Style => "com.apple.iTunes:STYLE",
            Field::Duration => "com.apple.iTunes:LENGTH",
            Field::Mood => "com.apple.iTunes:MOOD",
            Field::TrackTotal => "trkn",
            Field::DiscNumber => "disk",
        }
    }
}


#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "type")]
pub enum TagChange {
    Raw { tag: String, value: Vec<String> },
    Rating { value: u8 },
    Genre { value: Vec<String> },
    Remove { tag: String },
    RemovePicture { kind: CoverType },

    // For adding from UI
    #[cfg(feature = "tag")]
    AddPictureBase64 { kind: CoverType, description: String, data: String, mime: String },

    #[cfg(feature = "tag")]
    #[serde(rename = "id3TextValues")]
    ID3TextValues { tag: String, value: Vec<String> },

    #[cfg(feature = "tag")]
    #[serde(rename = "id3Comments")]
    ID3Comments { comments: Vec<id3::ID3Comment> },

    #[cfg(feature = "tag")]
    #[serde(rename = "id3UnsynchronizedLyrics")]
    ID3UnsynchronizedLyrics { lyrics: Vec<id3::ID3Comment> },

    #[cfg(feature = "tag")]
    #[serde(rename = "id3Popularimeter")]
    ID3Popularimeter { popm: id3::ID3Popularimeter }
}

/// Optional snapshots of editable Quick Tag values supplied by newer clients.
/// Older clients and edits outside these fields retain their existing behavior.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TagEditBaseline {
    rating: Option<u8>,
    genres: Option<Vec<String>>,
}

#[cfg(feature = "tag")]
#[derive(Debug, Serialize)]
#[serde(tag = "field", rename_all = "camelCase")]
pub enum TagEditConflict {
    Rating { baseline: u8, current: u8, desired: u8 },
    Genre { baseline: Vec<String>, current: Vec<String>, desired: Vec<String> },
}

#[cfg(feature = "tag")]
#[derive(Debug)]
pub struct TagEditConflicts(pub Vec<TagEditConflict>);

#[cfg(feature = "tag")]
impl std::fmt::Display for TagEditConflicts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Tags changed on disk before the save. ")?;
        for conflict in &self.0 {
            match conflict {
                TagEditConflict::Rating { baseline, current, desired } =>
                    write!(f, "Rating: was {baseline}, now {current}, your edit {desired}. ")?,
                TagEditConflict::Genre { baseline, current, desired } =>
                    write!(f, "Genre: was {baseline:?}, now {current:?}, your edit {desired:?}. ")?,
            }
        }
        write!(f, "Review the file on disk before reapplying your edits.")
    }
}

#[cfg(feature = "tag")]
impl std::error::Error for TagEditConflicts {}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TagChanges {
    changes: Vec<TagChange>,
    pub path: PathBuf,
    separators: TagSeparators,
    id3v24: bool,
    id3_comm_lang: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    baseline: Option<TagEditBaseline>,
}

#[cfg(feature = "tag")]
impl TagChanges {
    // Save all changes to file
    pub fn commit(&self) -> Result<Tag, Error> {
        use base64::Engine;
        
        // Match the editor: create only a missing ID3 tag, preserving parse/I/O errors.
        let mut tag_wrap = Tag::load_file(&self.path, true)?;
        tag_wrap.set_separators(&self.separators);

        // Check all guarded fields against the same on-disk read before
        // applying even an unguarded change. Do not retry conflicts implicitly.
        let (skip_rating, skip_genre) = self.preflight(*tag_wrap.tag())?;
        let effective = self.changes.iter().filter(|change| !matches!(
            (change, skip_rating, skip_genre),
            (TagChange::Rating { .. }, true, _) | (TagChange::Genre { .. }, _, true)
        ));
        if self.baseline.is_some() && effective.clone().next().is_none() {
            return Ok(tag_wrap);
        }

        // Format specific changes
        if let Tag::ID3(id3) = &mut tag_wrap {
            id3.set_id3v24(self.id3v24);
            if let Some(lang) = self.id3_comm_lang.as_ref() {
                if !lang.is_empty() {
                    id3.set_comm_lang(lang.to_string());
                }
            }

            for change in effective.clone().cloned() {
                match change {
                    TagChange::ID3TextValues { tag, value } => id3.set_native_text_values(&tag, value)?,
                    TagChange::ID3Comments {comments} => id3.set_comments(&comments),
                    TagChange::ID3UnsynchronizedLyrics {lyrics} => id3.set_unsync_lyrics(&lyrics),
                    TagChange::ID3Popularimeter {popm} => id3.set_popularimeter(&popm),
                    _ => {}
                }
            }
        }

        // MP4 doesn't have any way to distinguish between artwork types so abstraction to do that
        // Not very efficient, but rarely used and should work
        if let Tag::MP4(mp4) = &mut tag_wrap {
            // Get album art indexes
            let mut indicies: Vec<usize> = effective.clone().filter_map(|c| match c {
                TagChange::RemovePicture {kind} => CoverType::types().iter().position(|k| k == kind),
                _ => None
            }).collect();
            // Last to first
            indicies.sort();
            indicies.reverse();
            let types = CoverType::types();
            for i in indicies {
                mp4.remove_art(types[i].to_owned());
            };
        }

        let format = tag_wrap.format();
        let tag = tag_wrap.tag_mut();
        // Match changes
        for change in effective.cloned() {
            match change {
                TagChange::Raw {tag: t, value} => tag.set_raw(&t, value, true),
                TagChange::Rating {value} => tag.set_rating(value, true),
                TagChange::Genre {value} => tag.set_field(Field::Genre, value, true),
                TagChange::Remove {tag: t} => tag.remove_raw(&t),
                TagChange::RemovePicture {kind} => if format != AudioFileFormat::MP4 { tag.remove_art(kind) },
                TagChange::AddPictureBase64 {kind, description, data, mime} => tag.set_art(kind, &mime, Some(&description), base64::engine::general_purpose::STANDARD.decode(&data)?),
                _ => {}
            }
        }
        // Save
        tag.save_file(self.path.as_path())?;

        Ok(tag_wrap)
    }

    fn preflight(&self, tag: &dyn TagImpl) -> Result<(bool, bool), Error> {
        let Some(original) = self.baseline.as_ref() else { return Ok((false, false)); };
        let mut conflicts = Vec::new();
        let mut skip_rating = false;
        let mut skip_genre = false;
        let mut checked_rating = false;
        let mut checked_genre = false;

        for change in &self.changes {
            match change {
                TagChange::Rating { value } if original.rating.is_some() => {
                    ensure!(!checked_rating, "A guarded save can edit rating only once");
                    ensure!(*value <= 5, "Rating must be between 0 and 5");
                    checked_rating = true;
                    let baseline = original.rating.unwrap_or_default();
                    let current = tag.get_rating().unwrap_or_default();
                    skip_rating = current == *value;
                    if !skip_rating && current != baseline {
                        conflicts.push(TagEditConflict::Rating { baseline, current, desired: *value });
                    }
                }
                TagChange::Genre { value } if original.genres.is_some() => {
                    ensure!(!checked_genre, "A guarded save can edit genre only once");
                    checked_genre = true;
                    let baseline = original.genres.as_deref().unwrap_or_default();
                    let current = tag.get_field(Field::Genre).unwrap_or_default();
                    skip_genre = current == *value;
                    if !skip_genre && current != baseline {
                        conflicts.push(TagEditConflict::Genre {
                            baseline: baseline.to_vec(), current, desired: value.clone(),
                        });
                    }
                }
                _ => {}
            }
        }
        if !conflicts.is_empty() {
            return Err(TagEditConflicts(conflicts).into());
        }
        Ok((skip_rating, skip_genre))
    }
}


#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
#[repr(C)]
pub struct Lyrics {
    /// Double vec for paragraph separation
    pub paragraphs: Vec<Vec<LyricsLine>>,
    pub language: String,
}

impl Lyrics {
    /// Join into text
    pub fn text(&self) -> String {
        self.paragraphs.iter().map(|p| 
            p.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n")
        ).collect::<Vec<_>>().join("\n\n")
    }

    /// Parse MM:SS.ms (optionally just SS.ms)
    pub fn parse_lrc_timestamp(input: &str) -> Result<Duration, Error> {
        let mut minutes = 0;
        let parts = input.split(":").collect::<Vec<_>>();
        let seconds = if parts.len() == 2 {
            minutes = parts[0].parse::<u32>()?;
            parts[1].parse::<f32>()?
        } else {
            parts[0].parse()?
        };
        return Ok(Duration::from_secs_f32(seconds + minutes as f32 * 60.0))
    }

    /// Are the lyrics synced?
    pub fn synced(&self) -> bool {
        self.iter_lines().any(|line| line.start.is_some())
    }

    /// Iterate over lines
    pub fn iter_lines(&self) -> impl Iterator<Item = &LyricsLine> {
        self.paragraphs.iter().flatten()
    }

    /// Iterate over lines (owned)
    pub fn into_iter_lines(self) -> impl Iterator<Item = LyricsLine> {
        self.paragraphs.into_iter().flatten()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
#[repr(C)]
pub struct LyricsLine {
    pub text: String,
    pub start: Option<Duration>,
    pub end: Option<Duration>,
    /// Optional
    pub parts: Vec<LyricsLinePart>
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
#[repr(C)]
pub struct LyricsLinePart {
    pub text: String,
    pub start: Option<Duration>,
    pub end: Option<Duration>
}



#[cfg(all(test, feature = "tag"))]
mod commit_tests {
    use super::*;
    use std::fs;

    fn changes(path: PathBuf) -> TagChanges {
        TagChanges {
            path, changes: vec![TagChange::Raw { tag: "TIT2".into(), value: vec!["First title".into()] }],
            separators: TagSeparators::default(), id3v24: true, id3_comm_lang: None, baseline: None,
        }
    }

    fn fixture(path: &Path, name: &str) {
        fs::copy(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../onetagger-player/test-fixtures").join(name),
            path,
        ).unwrap();
        let mut tag = Tag::load_file(path, true).unwrap();
        let tag = tag.tag_mut();
        tag.set_field(Field::Title, vec!["Original title".into()], true);
        tag.set_field(Field::Genre, vec!["House".into()], true);
        tag.set_rating(2, true);
        tag.save_file(path).unwrap();
    }

    fn guarded(path: &Path) -> TagChanges {
        let mut edit = changes(path.to_owned());
        edit.baseline = Some(TagEditBaseline { rating: Some(2), genres: Some(vec!["House".into()]) });
        edit.changes = vec![TagChange::Rating { value: 4 }, TagChange::Genre { value: vec!["Techno".into()] }];
        edit
    }

    #[test]
    fn guarded_save_reports_all_conflicts_without_writing_any_fields() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("track.mp3");
        fixture(&path, "tone.mp3");
        let mut pending = guarded(&path);
        pending.changes.insert(0, TagChange::Raw {tag: "TIT2".into(), value: vec!["Pending title".into()]});
        let mut external = Tag::load_file(&path, false).unwrap();
        external.tag_mut().set_rating(5, true);
        external.tag_mut().set_field(Field::Genre, vec!["Disco".into()], true);
        external.tag_mut().save_file(&path).unwrap();
        let expected = fs::read(&path).unwrap();
        let error = pending.commit().err().unwrap();
        let conflicts = &error.downcast_ref::<TagEditConflicts>().unwrap().0;
        assert!(matches!(&conflicts[..], [
            TagEditConflict::Rating { baseline: 2, current: 5, desired: 4 },
            TagEditConflict::Genre { baseline, current, desired }
        ] if baseline == &["House"] && current == &["Disco"] && desired == &["Techno"]));
        assert_eq!(fs::read(&path).unwrap(), expected);
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn guarded_save_preserves_unrelated_edits_and_does_not_rewrite_identical_values() {
        for name in ["tone.mp3", "tone.wav", "tone.aiff", "tone.flac", "tone.ogg", "tone.opus", "tone-aac.m4a", "tone-alac.m4a"] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join(name);
            fixture(&path, name);
            let pending = guarded(&path);
            let mut external = Tag::load_file(&path, false).unwrap();
            external.tag_mut().set_field(Field::Title, vec!["New external title".into()], true);
            // Only genre differs from the requested value when the checked save arrives.
            external.tag_mut().set_rating(4, true);
            external.tag_mut().save_file(&path).unwrap();
            let saved = pending.commit().unwrap();
            assert_eq!(saved.tag().get_rating(), Some(4), "{name}");
            assert_eq!(saved.tag().get_field(Field::Title).unwrap(), vec!["New external title"], "{name}");
            assert_eq!(saved.tag().get_field(Field::Genre).unwrap(), vec!["Techno"], "{name}");
            let expected = fs::read(&path).unwrap();
            let modified = fs::metadata(&path).unwrap().modified().unwrap();
            pending.commit().unwrap();
            assert_eq!(fs::read(&path).unwrap(), expected, "{name}");
            assert_eq!(fs::metadata(&path).unwrap().modified().unwrap(), modified, "{name}");
        }
    }

    #[test]
    fn guarded_save_detects_genre_conflict_even_while_rating_is_safe() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("track.flac");
        fixture(&path, "tone.flac");
        let pending = guarded(&path);
        let mut external = Tag::load_file(&path, false).unwrap();
        external.tag_mut().set_field(Field::Genre, vec!["Disco".into()], true);
        external.tag_mut().save_file(&path).unwrap();
        let expected = fs::read(&path).unwrap();
        assert!(matches!(&pending.commit().err().unwrap().downcast_ref::<TagEditConflicts>().unwrap().0[..],
            [TagEditConflict::Genre { .. }]));
        assert_eq!(fs::read(&path).unwrap(), expected);
        // A client without a baseline can still save with the existing wire format.
        let mut legacy = pending;
        legacy.baseline = None;
        let saved = legacy.commit().unwrap();
        assert_eq!(saved.tag().get_rating(), Some(4));
        assert_eq!(saved.tag().get_field(Field::Genre).unwrap(), vec!["Techno"]);
    }

    #[test]
    fn rating_edits_preserve_popm_owners_counters_and_clear_the_wmp_mirror() {
        use ::id3::{Tag as DiskTag, TagLike, Version, frame::Popularimeter};
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("multi-owner.mp3");
        fs::write(&path, [0u8; 64]).unwrap();
        let mut disk = DiskTag::new();
        for (user, rating, counter) in [("Deck A", 128, 37), ("Deck B", 192, 81), ("no@email", 51, 12)] {
            disk.add_frame(Popularimeter { user: user.into(), rating, counter });
        }
        disk.write_to_path(&path, Version::Id3v24).unwrap();
        for (stars, expected, mirror) in [(4, Some(4), Some("192")), (0, None, None), (2, Some(2), Some("64"))] {
            let mut edit = changes(path.clone());
            edit.changes = vec![TagChange::Rating { value: stars }];
            edit.commit().unwrap();
            let on_disk = Tag::load_file(&path, false).unwrap();
            assert_eq!(on_disk.tag().get_rating(), expected);
            assert_eq!(on_disk.tag().get_raw("RATING WMP"), mirror.map(|s| vec![s.to_owned()]));
            let disk = DiskTag::read_from_path(&path).unwrap();
            let mut frames: Vec<_> = disk.frames().filter_map(|f| f.content().popularimeter())
                .map(|p| (p.user.as_str(), p.rating, p.counter)).collect();
            frames.sort();
            assert_eq!(frames, vec![("Deck A", 128, 37), ("Deck B", 192, 81), ("no@email", stars * 51, 12)]);
        }
    }

    #[test]
    fn editor_can_commit_first_id3_tag_without_losing_audio_payload() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("untagged.mp3");
        let audio = [0u8; 64];
        fs::write(&path, audio).unwrap();
        assert!(Tag::load_file(&path, true).is_ok());
        changes(path.clone()).commit().unwrap();
        assert_eq!(Tag::load_file(&path, false).unwrap().tag().get_field(Field::Title).unwrap(), vec!["First title"]);
        assert!(fs::read(path).unwrap().ends_with(&audio));
    }

    #[test]
    fn editor_round_trips_native_id3_values_with_literal_punctuation() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("artists.mp3");
        let audio = [0x7fu8; 64];
        fs::write(&path, audio).unwrap();
        let artists = vec!["Artist, Jr.".to_owned(), "Second Artist".to_owned()];
        let mut edit = changes(path.clone());
        edit.changes = vec![TagChange::ID3TextValues { tag: "TPE1".into(), value: artists.clone() }];
        edit.commit().unwrap();
        changes(path.clone()).commit().unwrap();
        let reopened = id3::ID3Tag::load_file(&path).unwrap();
        assert_eq!(reopened.get_field(Field::Artist).unwrap(), artists);
        assert_eq!(reopened.native_text_values()["TPE1"], artists);
        assert!(fs::read(path).unwrap().ends_with(&audio));
    }

    #[test]
    fn editor_commit_preserves_corrupt_files_and_does_not_create_missing_files() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("missing.mp3");
        assert!(changes(path.clone()).commit().is_err());
        assert!(!path.exists());
        let corrupt = b"ID3\x05\x00\x00\x00\x00\x00\x06broken";
        fs::write(&path, corrupt).unwrap();
        assert!(changes(path.clone()).commit().is_err());
        assert_eq!(fs::read(path).unwrap(), corrupt);
    }

    #[test]
    fn non_id3_lyrics_fill_replace_and_retain_across_saves() {
        let directory = tempfile::tempdir().unwrap();
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../onetagger-player/test-fixtures");
        for (name, field) in [("tone.flac", "LYRICS"), ("tone.ogg", "LYRICS"), ("tone-aac.m4a", "©lyr")] {
            let path = directory.path().join(name);
            fs::copy(fixtures.join(name), &path).unwrap();
            for (text, overwrite, expected) in [
                ("First line", false, "First line"),
                ("Ignored line", false, "First line"),
                ("Replacement", true, "Replacement"),
            ] {
                let mut file = Tag::load_file(&path, true).unwrap();
                let lyrics = Lyrics {
                    language: "en".into(),
                    paragraphs: vec![vec![LyricsLine {
                        start: Some(Duration::from_secs(1)), end: None, text: text.into(), parts: vec![],
                    }]],
                };
                let tag = file.tag_mut();
                assert!(!tag.set_lyrics(&lyrics, true, true), "{name}");
                assert!(tag.set_lyrics(&lyrics, false, overwrite), "{name}");
                tag.save_file(&path).unwrap();
                let saved = Tag::load_file(&path, true).unwrap();
                assert_eq!(saved.tag().get_raw(field).unwrap(), [expected], "{name}");
            }
        }
    }

    #[test]
    fn date_parsing_preserves_precision_and_validates_unicode_and_calendar_values() {
        for (input, expected) in [
            ("1981", "1981"), ("1981-12", "1981-12"), ("2024/02/29", "2024-02-29"),
            ("2024-02-29T00:00:00+00:00", "2024-02-29"),
        ] {
            assert_eq!(TagDate::parse(input).unwrap().to_string(), expected);
        }
        for invalid in ["202é-08-09", "2023-02-29", "2024-13", "2024-02-31", "2024-02雪"] {
            assert!(TagDate::parse(invalid).is_none(), "{invalid}");
        }
        let directory = tempfile::tempdir().unwrap();
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../onetagger-player/test-fixtures");
        for (name, field) in [("tone.flac", "DATE"), ("tone.ogg", "DATE"), ("tone-alac.m4a", "©day")] {
            let path = directory.path().join(name);
            fs::copy(fixtures.join(name), &path).unwrap();
            for value in ["2024-02", "2024-02-29", "202é-08-09"] {
                let mut tags = Tag::load_file(&path, true).unwrap();
                tags.tag_mut().set_raw(field, vec![value.into()], true);
                tags.tag_mut().save_file(&path).unwrap();
                assert_eq!(
                    Tag::load_file(&path, true).unwrap().tag().get_date().map(|date| date.to_string()),
                    TagDate::parse(value).map(|date| date.to_string()), "{name}: {value}"
                );
            }
        }
    }

    #[test]
    fn speex_tags_round_trip_without_a_playback_decoder() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("voice.spx");
        fs::copy(Path::new(env!("CARGO_MANIFEST_DIR")).join("../onetagger-player/test-fixtures/tone.spx"), &path).unwrap();
        let mut file = Tag::load_file(&path, true).unwrap();
        file.tag_mut().set_field(Field::Title, vec!["Spoken sample".into()], true);
        file.tag_mut().save_file(&path).unwrap();
        assert_eq!(Tag::load_file(&path, false).unwrap().tag().get_field(Field::Title).unwrap(), ["Spoken sample"]);
    }
}

#[cfg(all(test, feature = "tag"))]
mod apple_double_tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn only_names_starting_with_dot_underscore_are_apple_double() {
        for path in ["._Track.mp3", "/music/Crate/._Track.flac", "._", "C:/Music/._Mix.WAV"] {
            assert!(is_apple_double(Path::new(path)), "{path}");
        }
        for path in ["Track.mp3", ".Hidden.mp3", "Track._Remix.mp3", "/music/._Crate/Track.mp3", "_.mp3", ""] {
            assert!(!is_apple_double(Path::new(path)), "{path}");
        }
        let kept = without_apple_double([PathBuf::from("a/._x.mp3"), PathBuf::from("a/x.mp3"), PathBuf::from("a/._y.flac")], &"a");
        assert_eq!(kept, vec![PathBuf::from("a/x.mp3")]);
    }

    #[cfg(unix)]
    #[test]
    fn names_that_are_not_utf8_are_checked_by_bytes() {
        use std::os::unix::ffi::OsStrExt;
        assert!(is_apple_double(Path::new(std::ffi::OsStr::from_bytes(b"._\xff.mp3"))));
        assert!(!is_apple_double(Path::new(std::ffi::OsStr::from_bytes(b"\xff._.mp3"))));
    }
}

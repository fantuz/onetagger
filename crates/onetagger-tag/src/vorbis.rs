use std::collections::HashMap;
use anyhow::Error;
use lofty::config::{ParseOptions, WriteOptions};
use lofty::file::{AudioFile, FileType};
use lofty::ogg::{tag::VorbisComments, OggPictureStorage, OpusFile, SpeexFile, VorbisFile};
use lofty::picture::{MimeType, PictureInformation, PictureType};
use lofty::probe::Probe;
use lofty::tag::TagExt;
use std::path::Path;

use crate::{Lyrics, Picture};
use crate::{Field, TagDate, CoverType, TagImpl};

const COVER_TYPES: [(PictureType, CoverType); 21] = [
    (PictureType::Other, CoverType::Other),
    (PictureType::Icon, CoverType::Icon),
    (PictureType::OtherIcon, CoverType::OtherIcon),
    (PictureType::CoverFront, CoverType::CoverFront),
    (PictureType::CoverBack, CoverType::CoverBack),
    (PictureType::Leaflet, CoverType::Leaflet),
    (PictureType::Media, CoverType::Media),
    (PictureType::LeadArtist, CoverType::LeadArtist),
    (PictureType::Artist, CoverType::Artist),
    (PictureType::Conductor, CoverType::Conductor),
    (PictureType::Band, CoverType::Band),
    (PictureType::Composer, CoverType::Composer),
    (PictureType::Lyricist, CoverType::Lyricist),
    (PictureType::RecordingLocation, CoverType::RecordingLocation),
    (PictureType::DuringRecording, CoverType::DuringRecording),
    (PictureType::DuringPerformance, CoverType::DuringPerformance),
    (PictureType::ScreenCapture, CoverType::ScreenCapture),
    (PictureType::BrightFish, CoverType::BrightFish),
    (PictureType::Illustration, CoverType::Illustration),
    (PictureType::BandLogo, CoverType::BandLogo),
    (PictureType::PublisherLogo, CoverType::PublisherLogo),
];

pub struct VorbisTag {
    tag: VorbisComments,
    separator: Option<String>
}

impl VorbisTag {
    /// Load from path
    pub fn load_file(path: impl AsRef<Path>) -> Result<VorbisTag, Error> {
        // Ogg extensions can identify more than one codec. Keep the native
        // comments intact: generic Tag conversion can remap ratings and keys.
        let probe = Probe::open(path)?.guess_file_type()?;
        let codec = probe.file_type();
        let mut reader = probe.into_inner();
        let options = ParseOptions::default();
        let tag = match codec {
            Some(FileType::Vorbis) => VorbisFile::read_from(&mut reader, options)?.remove_vorbis_comments(),
            Some(FileType::Opus) => OpusFile::read_from(&mut reader, options)?.remove_vorbis_comments(),
            Some(FileType::Speex) => SpeexFile::read_from(&mut reader, options)?.remove_vorbis_comments(),
            _ => return Err(anyhow!("Expected Ogg Vorbis, Opus or Speex")),
        };
        Ok(VorbisTag { tag, separator: None })
    }

    /// Set date in vorbis to tag
    fn set_date_inner(&mut self, tag: &str, date: &TagDate, overwrite: bool) {
        if overwrite || self.get_raw(tag).is_none() {
            self.tag.insert(tag.to_string(), date.to_string());
        }
    }

    /// CoverType -> PictureType
    fn picture_type(&self, cover_type: &CoverType) -> PictureType {
        COVER_TYPES.iter().find(|(_, c)| c == cover_type).map(|i| i.0).unwrap_or(PictureType::Other)
    }
    /// PictureType -> CoverType
    fn cover_type(&self, picture_type: &PictureType) -> CoverType {
        COVER_TYPES.iter().find(|(p, _)| p == picture_type).map(|i| i.1.clone()).unwrap_or(CoverType::Other)
    }
}


impl TagImpl for VorbisTag {
    fn save_file(&mut self, path: &Path) -> Result<(), Error> {
        crate::file_ops::atomic_update(path, |staged| {
            // TagExt also accepts FLAC. Keep the staged Ogg parse check in
            // case the destination changed since the editor opened it.
            Self::load_file(staged)?;
            // Lofty 0.25 aligns even tiny padded comments to an entire Ogg
            // page. Retain the unpadded packets written by 0.22.
            self.tag.save_to_path(staged, WriteOptions::default().preferred_padding(0))?;
            Ok(())
        })
    }

    fn set_separator(&mut self, separator: &str) {
        if separator.is_empty() {
            self.separator = None;
        } else {
            self.separator = Some(separator.replace("\\0", "\0"))
        }
    }

    fn all_tags(&self) -> HashMap<String, Vec<String>> {
        let mut out = HashMap::new();
        for (key, _) in self.tag.items() {
            if out.contains_key(key) {
                continue;
            }
            if let Some(values) = self.get_raw(key) {
                out.insert(key.to_string(), values);
            }
        }
        out
    }

    fn get_date(&self) -> Option<TagDate> {
        TagDate::parse(self.get_raw("DATE")?.first()?)
    }

    fn set_date(&mut self, date: &TagDate, overwrite: bool) {
        self.set_date_inner("DATE", date, overwrite);
    }

    fn set_publish_date(&mut self, date: &TagDate, overwrite: bool) {
        self.set_date_inner("ORIGINALDATE", date, overwrite);
    }

    fn get_rating(&self) -> Option<u8> {
        let rating = self.get_raw("RATING")?.first()?.parse::<i32>().ok()? / 20;
        if rating <= 5 {
            if rating == 0 {
               return Some(1)
            }
            return Some(rating as u8)
        }
        None
    }

    fn set_rating(&mut self, rating: u8, overwrite: bool) {
        let value = (rating * 20).to_string();
        if rating > 0 {
            self.set_raw("RATING", vec![value], overwrite);
        } else {
            self.remove_raw("RATING");
        }

        // Rating WMP
        if overwrite || self.get_raw("RATING WMP").is_none() {
            self.remove_raw("RATING WMP");
            if rating > 0 {
                let value = match rating {
                    1 => 1,
                    5 => 255,
                    i => (i - 1) * 64
                };
                self.set_raw("RATING WMP", vec![value.to_string()], overwrite);
            }
        }
    }

    fn set_art(&mut self, kind: CoverType, mime: &str, description: Option<&str>, data: Vec<u8>) {
        let kind = self.picture_type(&kind);
        let mut picture = lofty::picture::Picture::unchecked(data)
            .pic_type(kind)
            .mime_type(MimeType::from_str(mime.trim()));
        if let Some(description) = description {
            picture = picture.description(description.to_owned());
        }
        let picture = picture.build();
        // Check the replacement before removing the previous cover.
        let info = match PictureInformation::from_picture(&picture) {
            Ok(info) => info,
            Err(e) => {
                error!("Error reading picture for Vorbis tag: {e}");
                return;
            }
        };
        self.tag.remove_picture_type(kind);
        if let Err(e) = self.tag.insert_picture(picture, Some(info)) {
            error!("Error adding picture to Vorbis tag: {e}");
        }
    }

    fn has_art(&self) -> bool {
        !self.tag.pictures().is_empty()
    }

    fn get_art(&self) -> Vec<Picture> {
        self.tag.pictures().iter().map(
            |(p, _)| crate::Picture {
                kind: self.cover_type(&p.pic_type()),
                description: p.description().map(String::from).unwrap_or(String::new()),
                data: p.data().to_vec(),
                mime: p.mime_type().unwrap_or(&MimeType::Jpeg).to_string()
            }
        ).collect()
    }

    fn remove_art(&mut self, kind: CoverType) {
        self.tag.remove_picture_type(self.picture_type(&kind));
    }

    fn set_field(&mut self, field: Field, value: Vec<String>, overwrite: bool) {
        self.set_raw(field.vorbis(), value, overwrite);
    }

    fn get_field(&self, field: Field) -> Option<Vec<String>> {
        self.get_raw(field.vorbis())
    }

    fn set_raw(&mut self, tag: &str, value: Vec<String>, overwrite: bool) {
        if overwrite || self.tag.get(&tag).is_none() || self.tag.get_all(tag).next().is_none() {
            self.tag.remove(tag).for_each(|_| {});
            
            // Separator override
            if let Some(separator) = &self.separator {
                self.tag.push(tag.to_string(), value.join(separator));
                return;
            }
            
            for value in value {
                self.tag.push(tag.to_string(), value);
            }
        }
    }

    fn get_raw(&self, tag: &str) -> Option<Vec<String>> {
        let mut values = self.tag.get_all(tag).collect::<Vec<_>>();
        if values.is_empty() {
            return None;
        }

        // Separator override
        if values.len() == 1 && self.separator.is_some() {
            values = values[0].split(self.separator.as_ref().unwrap()).collect();
        }

        Some(values.into_iter().map(|v| v.to_string()).collect())
    }

    fn remove_raw(&mut self, tag: &str) {
        self.tag.remove(tag).for_each(|i| drop(i));
    }

    fn set_lyrics(&mut self, lyrics: &Lyrics, synced: bool, overwrite: bool) -> bool {
        if synced {
            warn!("Vorbis doesn't support synchronized lyrics!");
            return false;
        }
        if overwrite || self.get_raw("LYRICS").is_none() {
            self.tag.insert("LYRICS".to_string(), lyrics.text());
        }
        true
    }

    fn set_track_number(&mut self, track_number: &str, track_total: Option<u16>, overwrite: bool) {
        self.set_field(Field::TrackNumber, vec![track_number.to_string()], overwrite);
        if let Some(total) = track_total {
            self.set_field(Field::TrackTotal, vec![total.to_string()], overwrite);
        }
    }

    fn set_explicit(&mut self, explicit: bool) {
        let mut comments: Vec<_> = self.get_raw("COMMENT").unwrap_or(vec![]).into_iter().filter(|i| i != "Explicit").collect();
        if explicit {
            comments.push("Explicit".to_string());
        }
        self.set_raw("COMMENT", comments, true);
    }

    fn get_separator(&self) -> Option<String> {
        self.separator.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::Engine;

    #[test]
    fn native_ogg_comments_and_art_survive_repeated_edits() {
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../onetagger-player/test-fixtures");
        let dir = tempfile::tempdir().unwrap();
        // A one-pixel PNG, independent of any library or artwork provider.
        let pixel = base64::engine::general_purpose::STANDARD
            .decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=")
            .unwrap();
        for (source, name) in [("tone.ogg", "test.ogg"), ("tone.opus", "test.oga"), ("tone.spx", "test.spx")] {
            let path = dir.path().join(name);
            let original_size = std::fs::copy(fixtures.join(source), &path).unwrap();
            let mut tag = VorbisTag::load_file(&path).unwrap();
            assert!(!tag.has_art(), "{name}");
            tag.set_rating(4, true);
            tag.set_raw("CUSTOM DJ FIELD", vec!["first".into(), "second".into()], true);
            tag.set_art(CoverType::CoverFront, "image/png", Some("Front"), pixel.clone());
            tag.save_file(&path).unwrap();
            assert!(path.metadata().unwrap().len() < original_size + 4096, "unexpected padding in {name}");

            let mut tag = VorbisTag::load_file(&path).unwrap();
            assert!(tag.has_art(), "{name}");
            tag.set_art(CoverType::CoverFront, "image/png", None, vec![]);
            assert_eq!(tag.get_art(), vec![Picture {
                kind: CoverType::CoverFront, mime: "image/png".into(),
                description: "Front".into(), data: pixel.clone(),
            }], "{name}");
            tag.remove_art(CoverType::CoverFront);
            tag.set_field(Field::Title, vec!["Updated".into()], true);
            tag.save_file(&path).unwrap();

            let tag = VorbisTag::load_file(&path).unwrap();
            assert!(!tag.has_art(), "{name}");
            assert_eq!(tag.get_field(Field::Title).unwrap(), ["Updated"], "{name}");
            assert_eq!(tag.get_rating(), Some(4), "{name}");
            assert_eq!(tag.get_raw("RATING WMP").unwrap(), ["192"], "{name}");
            assert_eq!(tag.get_raw("CUSTOM DJ FIELD").unwrap(), ["first", "second"], "{name}");
        }
    }

    #[test]
    fn ogg_save_refuses_a_replaced_non_ogg_file() {
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../onetagger-player/test-fixtures");
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("changed.ogg");
        let mut tag = VorbisTag::load_file(fixtures.join("tone.ogg")).unwrap();
        let original = std::fs::read(fixtures.join("tone.flac")).unwrap();
        std::fs::write(&path, &original).unwrap();
        assert!(tag.save_file(&path).is_err());
        assert!(std::fs::read(&path).unwrap() == original);
    }
}

use std::path::{Path, PathBuf};
use anyhow::Error;
use lofty::file::{AudioFile, FileType, TaggedFileExt};
use lofty::probe::Probe;
use rodio::Source;
use crate::AudioSource;

pub struct OGGSource { path: PathBuf, duration: u128, codec: FileType }
impl OGGSource {
    pub fn new(path: impl AsRef<Path>) -> Result<Self, Error> {
        // .ogg and .oga can carry Vorbis, Opus or Speex. Match the stream
        // header so renamed files keep the same duration and playback rules.
        let file = Probe::open(&path)?.guess_file_type()?.read()?;
        if !matches!(file.file_type(), FileType::Vorbis | FileType::Opus | FileType::Speex) {
            return Err(anyhow!("Expected Ogg Vorbis, Opus or Speex"));
        }
        Ok(Self { path: path.as_ref().into(), duration: file.properties().duration().as_millis(), codec: file.file_type() })
    }
}
impl AudioSource for OGGSource {
    fn duration(&self) -> u128 { self.duration }
    fn get_source(&self) -> Result<Box<dyn Source + Send>, Error> {
        if self.codec == FileType::Speex {
            return Err(anyhow!("This build supports tag editing only for Speex audio"));
        }
        crate::file_source(&self.path, self.duration)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ogg_codec_and_duration_follow_the_stream_header() {
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("test-fixtures");
        let dir = tempfile::tempdir().unwrap();
        for (source, name, codec) in [
            ("tone.ogg", "vorbis.oga", FileType::Vorbis),
            ("tone.opus", "opus.ogg", FileType::Opus),
            ("tone.spx", "speex.ogg", FileType::Speex),
        ] {
            let path = dir.path().join(name);
            let original = fixtures.join(source);
            std::fs::copy(&original, &path).unwrap();
            let renamed = OGGSource::new(path).unwrap();
            assert_eq!(renamed.codec, codec);
            assert!(renamed.duration() > 0);
            assert_eq!(renamed.duration(), OGGSource::new(original).unwrap().duration());
        }
    }
}

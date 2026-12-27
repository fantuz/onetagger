use std::path::{Path, PathBuf};
use anyhow::Error;
use rodio::Source;
use crate::AudioSource;

pub struct MP4Source { path: PathBuf, duration: u128 }
impl MP4Source {
    pub fn new(path: impl AsRef<Path>) -> Result<Self, Error> {
        let duration = crate::playback_duration(path.as_ref())?;
        Ok(Self { path: path.as_ref().into(), duration })
    }
}
impl AudioSource for MP4Source {
    fn duration(&self) -> u128 { self.duration }
    fn get_source(&self) -> Result<Box<dyn Source + Send>, Error> { crate::file_source(&self.path, self.duration) }
}

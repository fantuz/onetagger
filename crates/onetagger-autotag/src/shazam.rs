use anyhow::Error;
use std::path::Path;
use std::sync::LazyLock;
use std::thread::Builder;
use std::time::Duration;
use onetagger_player::rodio::source::UniformSourceIterator;
use serde::{Serialize, Deserialize};
use songrec::{DecodedSignature, SignatureGenerator};
use onetagger_player::{AudioSources, sample_to_pcm16};
use onetagger_platforms::RequestCache;

static RECOGNITIONS: LazyLock<RequestCache<Vec<u8>, ShazamTrack>> = LazyLock::new(RequestCache::default);

pub struct Shazam;

#[derive(Debug)]
pub struct ShazamNoMatch;

impl std::fmt::Display for ShazamNoMatch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Shazam returned no matches!")
    }
}

impl std::error::Error for ShazamNoMatch {}

impl Shazam {
    /// Recognize song on Shazam from path, returns Track, Duration
    pub fn recognize_from_file(path: impl AsRef<Path>) -> Result<(ShazamTrack, u128), Error> {
        Self::recognize_file(path.as_ref(), &RECOGNITIONS, |signature| {
            songrec::recognize_song_from_signature(signature, 0).map_err(|e| anyhow!("{e:?}"))
        })
    }

    fn recognize_file(
        path: &Path,
        cache: &RequestCache<Vec<u8>, ShazamTrack>,
        lookup: impl FnOnce(&DecodedSignature) -> Result<serde_json::Value, Error>,
    ) -> Result<(ShazamTrack, u128), Error> {
        let source = AudioSources::from_path(path)?;
        let duration = source.duration();
        let start = u64::try_from(duration.saturating_sub(12_000) / 2)?;
        let mut audio = source.get_source()?;
        let mut skip = 0;
        if start > 0 && audio.try_seek(Duration::from_millis(start)).is_err() {
            // A failed seek may leave a decoder partway through the stream.
            audio = source.get_source()?;
            skip = usize::try_from(start.saturating_mul(16))?;
        }
        let buffer: Vec<i16> = UniformSourceIterator::new(audio, 1u16.try_into().unwrap(), 16000u32.try_into().unwrap())
            .skip(skip).take(16000 * 12).map(sample_to_pcm16).collect();
        anyhow::ensure!(!buffer.is_empty(), "No audio samples for fingerprinting");
        // The signature generator has large stack-allocated FFT buffers.
        let signature = Builder::new()
            .stack_size(1024 * 1024 * 6)
            .spawn(move || SignatureGenerator::make_signature_from_buffer(&buffer))?
            .join()
            .map_err(|_| anyhow!("Fingerprint calculation stopped"))?;
        let track = Self::recognize_signature(cache, &signature, || lookup(&signature))?;
        Ok((track, duration))
    }

    fn recognize_signature(
        cache: &RequestCache<Vec<u8>, ShazamTrack>,
        signature: &DecodedSignature,
        lookup: impl FnOnce() -> Result<serde_json::Value, Error>,
    ) -> Result<ShazamTrack, Error> {
        // Different local paths and tag rewrites can produce the same recognition request.
        let key = signature.encode_to_binary().map_err(|e| anyhow!("{e}"))?;
        cache.get_or_try_init(key, || {
            let response: ShazamResponse = serde_json::from_value(lookup()?)?;
            match response.track {
                Some(track) => Ok(track),
                None if response.matches.is_some_and(|matches| matches.is_empty()) => Err(ShazamNoMatch.into()),
                None => Err(anyhow!("Incomplete Shazam recognition response")),
            }
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShazamResponse {
    pub timestamp: u64,
    pub tagid: String,
    pub matches: Option<Vec<serde_json::Value>>,
    pub track: Option<ShazamTrack>
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShazamTrack {
    pub albumadamid: Option<String>,
    pub artists: Option<Vec<ShazamSmall>>,
    pub genres: Option<ShazamGenres>,
    pub images: Option<ShazamImages>,
    pub isrc: Option<String>,
    pub key: String,
    pub sections: Vec<ShazamSection>,
    /// Song title
    pub title: String,
    /// Artist
    pub subtitle: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShazamSmall {
    pub adamid: String,
    pub id: String
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShazamGenres {
    pub primary: Option<String>
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShazamImages {
    pub background: String,
    pub coverart: String,
    pub coverarthq: String
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ShazamSection {
    MetaSection {
        metadata: Vec<ShazamMetadataSection>
    },
    ArtistSection {
        id: String,
        name: String,
        tabname: String,
        // Has to == "ARTIST"
        #[serde(rename = "type")]
        _type: String
    },
    Other {}
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShazamMetadataSection {
    pub text: String,
    pub title: String
}

#[cfg(test)]
mod tests {
    use super::*;
    use songrec::{FrequencyBand, FrequencyPeak};
    use std::sync::{Barrier, atomic::{AtomicUsize, Ordering}};

    fn signature(bin: u16) -> DecodedSignature {
        let peak = FrequencyPeak {
            fft_pass_number: 1, peak_magnitude: 32, corrected_peak_frequency_bin: bin, sample_rate_hz: 16000,
        };
        DecodedSignature {
            sample_rate_hz: 16000, number_samples: 192000,
            frequency_band_to_sound_peaks: [(FrequencyBand::_250_520, vec![peak])].into(),
        }
    }

    fn matched(title: &str) -> serde_json::Value {
        serde_json::json!({
            "tagid": "test", "timestamp": 123,
            "track": { "title": title, "subtitle": "Artist", "key": "1", "sections": [], "url": "" }
        })
    }

    #[test]
    fn simultaneous_identical_signatures_share_lookup_and_distinct_audio_gets_its_own_result() {
        let cache = RequestCache::default();
        let starts = Barrier::new(8);
        let calls = AtomicUsize::new(0);
        std::thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| {
                    starts.wait();
                    let track = Shazam::recognize_signature(&cache, &signature(1200), || {
                        calls.fetch_add(1, Ordering::SeqCst);
                        Ok(matched("First"))
                    }).unwrap();
                    assert_eq!(track.title, "First");
                });
            }
        });
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        let other = Shazam::recognize_signature(&cache, &signature(1250), || Ok(matched("Second"))).unwrap();
        assert_eq!(other.title, "Second");
    }

    #[test]
    fn fingerprints_a_generated_tone_and_reads_a_simulated_catalog_response_offline() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../onetagger-player/test-fixtures/tone.wav");
        let (track, duration) = Shazam::recognize_file(&path, &RequestCache::default(), |signature| {
            assert_eq!(signature.sample_rate_hz, 16000);
            assert!(signature.number_samples > 0 && signature.number_samples <= 12 * 16000);
            let mut response = matched("Test Track (Club Mix)");
            response["track"]["isrc"] = "USAAA2600001".into();
            Ok(response)
        }).unwrap();
        assert_eq!(duration, 2000);
        assert_eq!(track.title, "Test Track (Club Mix)");
        assert_eq!(track.isrc.as_deref(), Some("USAAA2600001"));
    }

    #[test]
    fn unsuccessful_recognition_can_be_retried() {
        let cache = RequestCache::default();
        let signature = signature(1250);
        assert!(Shazam::recognize_signature(&cache, &signature, || Err(anyhow!("offline"))).is_err());
        let incomplete = serde_json::json!({"tagid": "test", "timestamp": 123});
        let error = Shazam::recognize_signature(&cache, &signature, || Ok(incomplete)).unwrap_err();
        assert!(!error.is::<ShazamNoMatch>());
        let miss = serde_json::json!({"tagid": "test", "timestamp": 123, "matches": []});
        let error = Shazam::recognize_signature(&cache, &signature, || Ok(miss)).unwrap_err();
        assert!(error.is::<ShazamNoMatch>());
        let next = Shazam::recognize_signature(&cache, &signature, || Ok(matched("Recovered"))).unwrap();
        assert_eq!(next.title, "Recovered");
    }
}

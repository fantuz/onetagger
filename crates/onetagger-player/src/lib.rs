#[macro_use] extern crate log;
#[macro_use] extern crate anyhow;

use anyhow::Error;
use std::io::Cursor;
use std::path::Path;
use std::sync::mpsc::{Sender, Receiver, channel};
use std::thread;
use hound::{WavSpec, SampleFormat, WavWriter};
use rodio::{DeviceSinkBuilder, Player, Source};

mod decoder;
mod verification;
pub use decoder::{verify_audio, VerifiedAudio};
pub mod mp3;
pub mod mp4;
pub mod wav;
pub mod ogg;
pub mod alac;
pub mod flac;
pub mod aiff;

/// Re-Export to prevent dependency issues
pub use rodio;

#[derive(Clone)]
pub struct AudioPlayer { tx: Sender<PlayerAction> }

#[derive(Debug, Default, Clone, Copy)]
pub struct PlayerState { pub position: u64, pub playing: bool, pub ended: bool }

impl AudioPlayer {
    pub fn new() -> AudioPlayer {
        Self::with_output(|| {
            let stream = DeviceSinkBuilder::open_default_sink()
                .map_err(|error| anyhow!("No audio output is available: {error}"))?;
            let mixer = stream.mixer().clone();
            Ok((stream, mixer))
        })
    }

    fn with_output<S>(mut open_output: impl FnMut() -> Result<(S, rodio::mixer::Mixer), Error> + Send + 'static) -> Self {
        let (tx, rx) = channel();
        thread::spawn(move || {
            let mut output: Option<(S, rodio::mixer::Mixer)> = None;
            let mut sink: Option<Player> = None;
            let mut volume = 0.5;
            let mut position_base = 0;
            let mut source: Option<Box<dyn AudioSource + Send>> = None;
            for action in rx {
                match action {
                    PlayerAction::Volume(value) => {
                        volume = value.clamp(0.0, 1.0);
                        if let Some(sink) = &sink { sink.set_volume(volume); }
                    }
                    PlayerAction::Stop => {
                        if let Some(sink) = &sink { sink.stop(); }
                        source = None;
                        position_base = 0;
                    }
                    PlayerAction::Play => { if let Some(sink) = &sink { sink.play(); } }
                    PlayerAction::Pause => { if let Some(sink) = &sink { sink.pause(); } }
                    PlayerAction::Load(next, reply) => {
                        let result = (|| -> Result<(), Error> {
                            // Decode errors must not open an output or discard an existing track.
                            let decoder = next.get_source()?;
                            if output.is_none() {
                                output = Some(open_output().inspect_err(|error| warn!("{error}"))?);
                            }
                            let mixer = &output.as_ref().expect("output initialized above").1;
                            if let Some(old) = &sink { old.stop(); }
                            let next_sink = Player::connect_new(mixer);
                            next_sink.set_volume(volume);
                            next_sink.pause();
                            next_sink.append(decoder);
                            sink = Some(next_sink);
                            source = Some(next);
                            position_base = 0;
                            Ok(())
                        })();
                        reply.send(result.map_err(|error| error.to_string())).ok();
                    }
                    PlayerAction::Seek(position, reply) => {
                        let result = (|| -> Result<PlayerState, Error> {
                            let source = source.as_ref().ok_or_else(|| anyhow!("No track is loaded"))?;
                            let sink = sink.as_mut().ok_or_else(|| anyhow!("Audio output is unavailable"))?;
                            let position = position.min(source.duration() as u64);
                            if sink.empty() {
                                // Reopen and seek the decoder without decoding the prefix.
                                let mut decoder = source.get_source()?;
                                decoder.try_seek(std::time::Duration::from_millis(position)).map_err(|error| anyhow!(error.to_string()))?;
                                let paused = sink.is_paused();
                                let mixer = &output.as_ref().ok_or_else(|| anyhow!("Audio output is unavailable"))?.1;
                                *sink = Player::connect_new(mixer);
                                sink.set_volume(volume);
                                if paused { sink.pause(); }
                                sink.append(decoder);
                                position_base = position;
                            } else {
                                sink.try_seek(std::time::Duration::from_millis(position)).map_err(|error| anyhow!(error.to_string()))?;
                                position_base = 0;
                            }
                            Ok(PlayerState { position, playing: !sink.is_paused() && !sink.empty(), ended: sink.empty() })
                        })();
                        reply.send(result.map_err(|error| error.to_string())).ok();
                    }
                    PlayerAction::State(reply) => {
                        let state = match (&source, &sink) {
                            (Some(source), Some(sink)) => {
                                let ended = sink.empty();
                                PlayerState {
                                    position: if ended { source.duration() as u64 }
                                        else { position_base + sink.get_pos().as_millis() as u64 },
                                    playing: !sink.is_paused() && !ended,
                                    ended,
                                }
                            }
                            _ => PlayerState::default(),
                        };
                        reply.send(state).ok();
                    }
                }
            }
        });
        AudioPlayer { tx }
    }

    pub fn load_file(&self, source: Box<dyn AudioSource + Send + 'static>) -> Result<(), Error> {
        let (reply, receiver) = channel();
        self.tx.send(PlayerAction::Load(source, reply)).map_err(|_| anyhow!("Audio output is unavailable"))?;
        receiver.recv_timeout(std::time::Duration::from_secs(10))?.map_err(Error::msg)
    }
    pub fn play(&self) { self.tx.send(PlayerAction::Play).ok(); }
    pub fn pause(&self) { self.tx.send(PlayerAction::Pause).ok(); }
    pub fn volume(&self, volume: f32) { self.tx.send(PlayerAction::Volume(volume)).ok(); }
    pub fn stop(&self) { self.tx.send(PlayerAction::Stop).ok(); }
    pub fn seek(&self, position: u64) -> Result<PlayerState, Error> {
        let (reply, receiver) = channel();
        self.tx.send(PlayerAction::Seek(position, reply)).map_err(|_| anyhow!("Audio output is unavailable"))?;
        receiver.recv_timeout(std::time::Duration::from_secs(10))?.map_err(Error::msg)
    }
    pub fn state(&self) -> Result<PlayerState, Error> {
        let (reply, receiver) = channel();
        self.tx.send(PlayerAction::State(reply)).map_err(|_| anyhow!("Audio output is unavailable"))?;
        Ok(receiver.recv_timeout(std::time::Duration::from_secs(2))?)
    }
}

enum PlayerAction {
    Play, Pause, Stop, Volume(f32),
    Load(Box<dyn AudioSource + Send + 'static>, Sender<Result<(), String>>),
    Seek(u64, Sender<Result<PlayerState, String>>),
    State(Sender<PlayerState>),
}

/// Keep the established timing on known files, but do not make the tag parser
/// a requirement for read-only playback of WAV and ISO BMFF audio.
pub(crate) fn playback_duration(path: &Path) -> Result<u128, Error> {
    use lofty::file::AudioFile;
    let metadata = lofty::read_from_path(path).map(|file| file.properties().duration().as_millis())
        .map_err(Error::from);
    resolve_playback_duration(path, metadata)
}

fn resolve_playback_duration(path: &Path, metadata: Result<u128, Error>) -> Result<u128, Error> {
    match metadata {
        Ok(duration) if duration > 0 => Ok(duration),
        _ => decoder::FileDecoder::probe_duration(path).map_err(|error| match metadata {
            Err(metadata_error) => anyhow!("Could not open audio: {error}; metadata reader: {metadata_error}"),
            Ok(_) => anyhow!("Could not open audio: {error}"),
        }),
    }
}

/// Wrapper for getting audio sources
pub(crate) fn file_source(path: &Path, duration: u128) -> Result<Box<dyn Source + Send>, Error> {
    Ok(Box::new(decoder::FileDecoder::open(path, duration)?))
}

pub struct AudioSources {}
impl AudioSources {
    pub fn from_path(path: impl AsRef<Path>) -> Result<Box<dyn AudioSource + Send + 'static>, Error> {
        let p = path.as_ref().extension().ok_or(anyhow!("Missing extension"))?.to_ascii_lowercase();
        // MP3
        if p == "mp3" {
            return Ok(Box::new(mp3::MP3Source::new(path)?));
        }
        // FLAC
        if p == "flac" {
            return Ok(Box::new(flac::FLACSource::new(path)?));
        }
        // AIFF
        if p == "aif" || p == "aiff" {
            return Ok(Box::new(aiff::AIFFSource::new(path)?));
        }
        // MP4
        if p == "m4a" || p == "mp4" {
            return Ok(Box::new(mp4::MP4Source::new(path)?));
        }
        // WAV
        if p == "wav" {
            return Ok(Box::new(wav::WAVSource::new(path)?));
        }
        // OGG
        if p == "ogg" || p == "opus" || p == "oga" || p == "spx" {
            return Ok(Box::new(ogg::OGGSource::new(path)?));
        }

        Err(anyhow!("Unsupported format!").into())
    }
}

pub trait AudioSource {
    /// Duration in ms
    fn duration(&self) -> u128;
    /// Rodio Source
    fn get_source(&self) -> Result<Box<dyn Source + Send>, Error>;

    /// Constant-memory RMS summary. Cancellation is checked at bounded sample intervals.
    fn waveform(&self, bars: usize, cancelled: &dyn Fn() -> bool) -> Result<Vec<f32>, Error> {
        if bars == 0 || bars > 4096 { return Err(anyhow!("Invalid waveform size")); }
        let source = self.get_source()?;
        let samples_per_bar = ((f64::from(source.sample_rate().get()) * f64::from(source.channels().get())
            * self.duration() as f64 / 1000.0 / bars as f64).ceil() as usize).max(1);
        let mut output = Vec::with_capacity(bars);
        let (mut squares, mut count) = (0.0f64, 0usize);
        for (index, sample) in source.enumerate() {
            if index % 4096 == 0 && cancelled() { return Err(anyhow!("Waveform cancelled")); }
            let value = f64::from(sample);
            squares += value * value; count += 1;
            if count >= samples_per_bar {
                output.push((squares / count as f64).sqrt() as f32);
                squares = 0.0; count = 0;
                if output.len() == bars { break; }
            }
        }
        if count > 0 && output.len() < bars { output.push((squares / count as f64).sqrt() as f32); }
        output.resize(bars, 0.0);
        Ok(output)
    }

    /// Compatibility adapter for callers using the original streamed interface.
    fn generate_waveform(&self, bars: i16) -> Result<(Receiver<f32>, Sender<bool>), Error> {
        let peaks = self.waveform(bars.max(1) as usize, &|| false)?;
        let (sender, receiver) = std::sync::mpsc::sync_channel(8);
        let (cancel, cancelled) = channel();
        thread::spawn(move || {
            for peak in peaks {
                if cancelled.try_recv().is_ok() || sender.send(peak).is_err() { break; }
            }
        });
        Ok((receiver, cancel))
    }

    fn write_wav(&self, output: &mut dyn WriteSeek) -> Result<(), Error> {
        let source = self.get_source()?;
        let spec = WavSpec { channels: source.channels().get(), sample_rate: source.sample_rate().get(),
            bits_per_sample: 16, sample_format: SampleFormat::Int };
        let estimated = self.duration().saturating_mul(spec.sample_rate as u128)
            .saturating_mul(spec.channels as u128).saturating_mul(2) / 1000;
        if estimated > 1024 * 1024 * 1024 { return Err(anyhow!("Audio preview exceeds the 1 GiB conversion limit")); }
        let mut writer = WavWriter::new(output, spec)?;
        for (index, sample) in source.enumerate() {
            if index >= 512 * 1024 * 1024 { return Err(anyhow!("Audio preview exceeds the 1 GiB conversion limit")); }
            writer.write_sample(sample_to_pcm16(sample))?;
        }
        writer.finalize()?;
        Ok(())
    }

    /// Generate wav for streaming in browser
    fn generate_wav(&self) -> Result<Vec<u8>, Error> {
        let mut buffer = Cursor::new(Vec::new());
        self.write_wav(&mut buffer)?;
        Ok(buffer.into_inner())
    }
}

/// Convert normalized playback samples back to the signed 16-bit PCM used by
/// WAV previews and the Shazam fingerprint generator.
pub fn sample_to_pcm16(sample: f32) -> i16 {
    (sample * 32768.0).round() as i16
}

pub trait WriteSeek: std::io::Write + std::io::Seek {}
impl<T: std::io::Write + std::io::Seek> WriteSeek for T {}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn playback_preview_accepts_integer_24_bit_and_float_32_bit_wav() {
        let scratch = tempfile::tempdir().unwrap();
        for (filename, bits, format) in [
            ("24-bit.wav", 24, hound::SampleFormat::Int),
            ("float.wav", 32, hound::SampleFormat::Float),
        ] {
            let path = scratch.path().join(filename);
            let spec = WavSpec { channels: 2, sample_rate: 48_000, bits_per_sample: bits, sample_format: format };
            let mut writer = WavWriter::create(&path, spec).unwrap();
            for _ in 0..48_000 {
                if bits == 24 {
                    writer.write_sample(2_097_152_i32).unwrap();
                    writer.write_sample(-2_097_152_i32).unwrap();
                } else {
                    writer.write_sample(0.25_f32).unwrap();
                    writer.write_sample(-0.25_f32).unwrap();
                }
            }
            writer.finalize().unwrap();
            assert_eq!(decoder::FileDecoder::probe_duration(&path).unwrap(), 1000);
            let source = AudioSources::from_path(&path).unwrap();
            let preview = hound::WavReader::new(Cursor::new(source.generate_wav().unwrap())).unwrap();
            assert_eq!(preview.duration(), 48_000);
            assert_eq!(preview.into_samples::<i16>().take(2).map(Result::unwrap).collect::<Vec<_>>(),
                [8192, -8192]);
            let mut native = source.get_source().unwrap();
            native.try_seek(Duration::from_millis(900)).unwrap();
            assert_eq!(native.by_ref().count(), 9600);
        }
    }

    #[test]
    fn mp4_selects_the_audio_track_even_when_video_comes_first_and_runs_longer() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("test-fixtures/tone-with-video.mp4");
        let duration = decoder::FileDecoder::probe_duration(&path).unwrap();
        assert!((1170..=1250).contains(&duration), "audio duration: {duration}");
        assert_eq!(resolve_playback_duration(&path, Err(anyhow!("metadata unavailable"))).unwrap(), duration);
        assert_eq!(resolve_playback_duration(&path, Ok(0)).unwrap(), duration);
        let source = AudioSources::from_path(&path).unwrap();
        let mut native = source.get_source().unwrap();
        assert_eq!(native.sample_rate().get(), 44_100);
        assert!(native.by_ref().take(4096).any(|sample| sample != 0.0));
        native.try_seek(Duration::from_millis(900)).unwrap();
        assert!(native.next().is_some());
        let preview = hound::WavReader::new(Cursor::new(source.generate_wav().unwrap())).unwrap();
        assert!((50_000..=56_000).contains(&preview.duration()));
    }

    #[test]
    fn native_player_retries_only_explicit_loads_and_keeps_healthy_output() {
        use std::sync::{Arc, atomic::{AtomicUsize, Ordering}};
        let attempts = Arc::new(AtomicUsize::new(0));
        let observed = attempts.clone();
        let player = AudioPlayer::with_output(move || {
            if observed.fetch_add(1, Ordering::SeqCst) < 2 {
                return Err(anyhow!("test output is unavailable"));
            }
            let (mixer, source) = rodio::mixer::mixer(
                2.try_into().unwrap(), 44_100.try_into().unwrap());
            Ok((source, mixer))
        });
        let track = || AudioSources::from_path(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("test-fixtures/tone.wav")
        ).unwrap();
        let bad_track = || AudioSources::from_path(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("test-fixtures/tone.spx")
        ).unwrap();
        assert!(player.load_file(bad_track()).unwrap_err().to_string().contains("Speex"));
        assert_eq!(attempts.load(Ordering::SeqCst), 0);
        for n in 1..=2 {
            assert!(player.load_file(track()).unwrap_err().to_string().contains("test output"));
            player.play();
            let state = player.state().unwrap();
            assert!(!state.playing && !state.ended && state.position == 0);
            assert!(player.seek(0).is_err());
            assert_eq!(attempts.load(Ordering::SeqCst), n);
        }
        player.volume(0.25);
        player.load_file(track()).unwrap();
        player.play();
        assert!(player.state().unwrap().playing);
        assert!(player.load_file(bad_track()).unwrap_err().to_string().contains("Speex"));
        assert!(player.state().unwrap().playing);
        player.load_file(track()).unwrap();
        assert!(!player.state().unwrap().playing);
        assert_eq!(attempts.load(Ordering::SeqCst), 3);
        player.stop();
        let state = player.state().unwrap();
        assert!(!state.playing && !state.ended && state.position == 0);
    }

    #[test]
    fn each_shipped_decoder_streams_and_seeks_to_the_end_of_a_real_fixture() {
        for name in ["tone.wav", "tone.aiff", "tone.flac", "tone.mp3", "tone.ogg", "tone-aac.m4a", "tone-alac.m4a"] {
            let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("test-fixtures").join(name);
            let source = AudioSources::from_path(&path).unwrap_or_else(|error| panic!("{name}: {error:?}"));
            assert!((1900..=2300).contains(&source.duration()), "{name}: unexpected duration {}", source.duration());
            let mut decoder = source.get_source().unwrap_or_else(|error| panic!("{name}: {error:?}"));
            assert_eq!(decoder.total_duration().unwrap().as_millis(), source.duration(), "{name}");
            assert_eq!(decoder.channels().get(), 2, "{name}");
            assert_eq!(decoder.sample_rate().get(), 44100, "{name}");
            assert!(decoder.by_ref().take(1000).any(|sample| sample != 0.0), "{name}: silent decoder");
            decoder.try_seek(Duration::from_millis(1800)).unwrap_or_else(|error| panic!("{name}: {error:?}"));
            let remaining = decoder.count();
            assert!(remaining > 1000 && remaining < 44100, "{name}: seek left {remaining} samples");
            let mut decoder = source.get_source().unwrap();
            decoder.try_seek(Duration::from_millis(source.duration() as u64)).unwrap();
            assert_eq!(decoder.next(), None, "{name}: seeking to the end must exhaust playback");
            decoder.try_seek(Duration::from_millis(500)).unwrap();
            assert!(decoder.next().is_some(), "{name}: seeking back must restore playback");
        }
    }

    #[test]
    fn aiff_preserves_every_pcm_frame_including_the_final_packet() {
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("test-fixtures");
        let aiff = AudioSources::from_path(fixtures.join("tone.aiff")).unwrap();
        let wav = AudioSources::from_path(fixtures.join("tone.wav")).unwrap();
        let expected: Vec<_> = wav.get_source().unwrap().collect();
        let actual: Vec<_> = aiff.get_source().unwrap().collect();
        assert_eq!(actual.len(), 44_100 * 2 * 2);
        assert!(actual == expected, "AIFF PCM differs from the lossless WAV fixture");
    }

    #[test]
    fn lossless_seek_hits_the_exact_frame_and_recovers_after_eof() {
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("test-fixtures");
        for name in ["tone.wav", "tone.aiff", "tone.flac"] {
            let source = AudioSources::from_path(fixtures.join(name)).unwrap();
            let samples: Vec<_> = source.get_source().unwrap().collect();
            let mut decoder = source.get_source().unwrap();
            // Whole 10 ms intervals are integral frame positions at 44.1 kHz.
            for ms in [1_990, 10, 1_000, 0] {
                let first = ms * 44_100 / 1_000 * 2;
                decoder.try_seek(Duration::from_millis(ms as u64)).unwrap();
                assert_eq!(decoder.by_ref().take(16).collect::<Vec<_>>(), samples[first..first + 16],
                    "{name}: incorrect stereo frames after seeking to {ms} ms");
            }
            decoder.try_seek(Duration::from_secs(4)).unwrap();
            assert_eq!(decoder.next(), None, "{name}: out-of-range seek must exhaust playback");
            decoder.try_seek(Duration::ZERO).unwrap();
            assert_eq!(decoder.by_ref().take(16).collect::<Vec<_>>(), samples[..16], "{name}");
        }
    }

    #[test]
    fn wav_preview_preserves_pcm16_and_channel_order() {
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("test-fixtures");
        let expected = hound::WavReader::open(fixtures.join("tone.wav")).unwrap();
        let source = AudioSources::from_path(fixtures.join("tone.wav")).unwrap();
        let preview = hound::WavReader::new(Cursor::new(source.generate_wav().unwrap())).unwrap();
        assert_eq!(preview.spec(), expected.spec());
        let expected: Vec<_> = expected.into_samples::<i16>().map(Result::unwrap).collect();
        let actual: Vec<_> = preview.into_samples::<i16>().map(Result::unwrap).collect();
        assert_eq!(actual, expected);
    }

    #[test]
    fn opus_playback_trims_to_the_real_length_and_seeks_back_to_the_start() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("test-fixtures/tone.opus");
        let source = AudioSources::from_path(&path).unwrap();
        let mut decoder = source.get_source().unwrap();
        assert_eq!((decoder.sample_rate().get(), decoder.channels().get()), (48_000, 2));
        let samples: Vec<_> = decoder.by_ref().collect();
        assert_eq!(samples.len(), 48_000 * 2 * 2);
        assert!(samples.iter().any(|sample| *sample != 0.0));
        decoder.try_seek(Duration::from_millis(1800)).unwrap();
        assert_eq!(decoder.by_ref().count(), 48_000 * 2 / 5);
        decoder.try_seek(Duration::ZERO).unwrap();
        assert_eq!(decoder.by_ref().take(512).collect::<Vec<_>>(), samples[..512]);
        let preview = source.generate_wav().unwrap();
        let wav = hound::WavReader::new(Cursor::new(preview)).unwrap();
        assert_eq!(wav.duration(), 48_000 * 2);
        assert!(source.waveform(32, &|| false).unwrap().iter().any(|level| *level > 0.0));
    }

    #[test]
    fn speex_preview_reports_its_codec_limitation() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("test-fixtures/tone.spx");
        let source = AudioSources::from_path(path).unwrap();
        assert!(source.get_source().err().unwrap().to_string().contains("Speex"));
    }

    #[test]
    fn pcm16_conversion_preserves_all_input_codes_and_clips_out_of_range() {
        for code in i16::MIN..=i16::MAX {
            assert_eq!(sample_to_pcm16(f32::from(code) / 32768.0), code);
        }
        assert_eq!(sample_to_pcm16(-1.5), i16::MIN);
        assert_eq!(sample_to_pcm16(1.5), i16::MAX);
    }

    struct Alternating;
    impl AudioSource for Alternating {
        fn duration(&self) -> u128 { 1000 }
        fn get_source(&self) -> Result<Box<dyn Source + Send>, Error> {
            Ok(Box::new(rodio::buffer::SamplesBuffer::new(1u16.try_into().unwrap(), 8000u32.try_into().unwrap(),
                (0..8000).map(|index| if index % 2 == 0 { 0.25 } else { -0.25 }).collect::<Vec<_>>())))
        }
    }

    #[test]
    fn waveform_uses_energy_without_phase_cancellation_and_obeys_cancellation() {
        let peaks = Alternating.waveform(4, &|| false).unwrap();
        assert_eq!(peaks.len(), 4);
        assert!(peaks.iter().all(|value| (*value - 0.25).abs() < 0.0001));
        assert!(Alternating.waveform(180, &|| true).is_err());
        assert!(Alternating.waveform(0, &|| false).is_err());
    }
}

//! File-backed Symphonia source: known lengths, reusable PCM buffers and accurate seeks.
use std::{fs::File, path::Path, time::Duration};
use anyhow::Error;
use rodio::{ChannelCount, SampleRate, Source, source::SeekError};
use symphonia::core::{
    codecs::{
        audio::{AudioCodecParameters, AudioDecoder, AudioDecoderOptions, well_known::CODEC_ID_OPUS},
        registry::RegisterableAudioDecoder,
    },
    errors::Error as DecodeError,
    formats::{FormatOptions, FormatReader, SeekMode, SeekTo, probe::Hint},
    io::MediaSourceStream,
    meta::MetadataOptions,
    units::{Duration as MediaDuration, Time, TimeBase, Timestamp},
};
use symphonia_adapter_libopus::OpusDecoder;

const OPUS_RATE: u32 = 48_000;
const OPUS_PREROLL: Duration = Duration::from_millis(80);

#[derive(Clone, Copy)]
struct OpusTiming {
    stream_start: Timestamp,
    first_sample: Timestamp,
    gain: f32,
}

pub(crate) struct FileDecoder {
    format: Box<dyn FormatReader>, decoder: Box<dyn AudioDecoder>, track: u32,
    time_base: Option<TimeBase>, buffer: Vec<i16>, offset: usize,
    rate: u32, channels: u16, duration: Duration, ended: bool, opus: Option<OpusTiming>,
}

fn open_decoder(params: &AudioCodecParameters, verify: bool, stream_start: Timestamp) -> Result<(Box<dyn AudioDecoder>, Option<OpusTiming>), DecodeError> {
    let options = AudioDecoderOptions::default().verify(verify);
    if params.codec != CODEC_ID_OPUS {
        return Ok((symphonia::default::get_codecs().make_audio_decoder(params, &options)?, None));
    }
    let mut params = params.clone();
    let header = params.extra_data.as_deref_mut()
        .filter(|header| header.len() >= 19 && header.starts_with(b"OpusHead"))
        .ok_or(DecodeError::Unsupported("Opus requires a supported Ogg identification header"))?;
    let pre_skip = u16::from_le_bytes([header[10], header[11]]);
    let gain = i16::from_le_bytes([header[16], header[17]]);
    // Apply Opus pre-skip on the demuxed timeline so it also works after
    // a seek and when the delay spans more than the first decoded packet.
    // Disable the adapter's one-packet header trim; keep its packet trims.
    header[10..12].fill(0);
    let decoder = OpusDecoder::try_registry_new(&params, &options)?;
    Ok((decoder, Some(OpusTiming {
        stream_start,
        first_sample: stream_start.saturating_add(MediaDuration::new(u64::from(pre_skip))),
        gain: 10_f32.powf(f32::from(gain) / (20.0 * 256.0)),
    })))
}

impl FileDecoder {
    pub(crate) fn open(path: &Path, milliseconds: u128) -> Result<Self, Error> {
        let mut source = Self::probe(path, milliseconds, false)?;
        source.fill()?.ok_or_else(|| anyhow!("Audio track has no samples"))?;
        Ok(source)
    }

    fn probe(path: &Path, milliseconds: u128, verify: bool) -> Result<Self, Error> {
        // File implements MediaSource with its real length, preserving FLAC seeking.
        let input = MediaSourceStream::new(Box::new(File::open(path)?), Default::default());
        let mut hint = Hint::new();
        if let Some(extension) = path.extension().and_then(|extension| extension.to_str()) { hint.with_extension(extension); }
        let format = symphonia::default::get_probe().probe(&hint, input, FormatOptions::default(), MetadataOptions::default())
            .map_err(|error| anyhow!(error.to_string()))?;
        let selected = format.tracks().iter()
            .find_map(|track| {
                let params = track.codec_params.as_ref()?.audio()?;
                open_decoder(params, verify, track.start_ts).ok().map(|(decoder, opus)| {
                    let duration = track.duration.filter(|ticks| !ticks.is_zero()).zip(track.time_base)
                        .map(|(ticks, base)| base.calc_duration_saturating(ticks).as_secs_f64())
                        .or_else(|| track.num_frames.zip(params.sample_rate).filter(|(_, rate)| *rate > 0)
                            .map(|(frames, rate)| frames as f64 / f64::from(rate)));
                    (track.id, track.time_base, decoder, opus, duration)
                })
            })
            .ok_or(anyhow!("No supported audio track"))?;
        let milliseconds = if milliseconds > 0 { milliseconds }
            else { selected.4.map_or(0, |seconds| (seconds * 1000.0).round() as u128) };
        Ok(Self { format, decoder: selected.2, track: selected.0, time_base: selected.1,
            buffer: Vec::new(), offset: 0, rate: 0, channels: 0,
            duration: Duration::from_millis(milliseconds.min(u64::MAX as u128) as u64), ended: false, opus: selected.3 })
    }

    /// Recover timing from the selected audio track, without requiring a tag reader.
    pub(crate) fn probe_duration(path: &Path) -> Result<u128, Error> {
        let source = Self::probe(path, 0, false)?;
        anyhow::ensure!(!source.duration.is_zero(), "No playable audio duration was found");
        Ok(source.duration.as_millis())
    }

    /// Decode the next packet for this audio track, reusing the sample buffer.
    fn fill(&mut self) -> Result<Option<Timestamp>, DecodeError> {
        let mut failures = 0;
        loop {
            let packet = match self.format.next_packet() {
                Ok(Some(packet)) => packet,
                Ok(None) => { self.ended = true; return Ok(None); },
                Err(error) => return Err(error),
            };
            if packet.track_id != self.track { continue; }
            let decoded = match self.decoder.decode(&packet) {
                Ok(decoded) => decoded,
                Err(error @ DecodeError::DecodeError(_)) if failures < 3 => { failures += 1; debug!("Skipping damaged audio packet: {error}"); continue; },
                Err(error) => return Err(error),
            };
            let rate = decoded.spec().rate();
            let channels = decoded.spec().channels().count() as u16;
            if rate == 0 || channels == 0 { return Err(DecodeError::DecodeError("Invalid audio signal specification")); }
            self.rate = rate; self.channels = channels;
            self.buffer.resize(decoded.samples_interleaved(), 0);
            decoded.copy_to_slice_interleaved(&mut self.buffer);
            let decoded_start = packet.pts.saturating_add(packet.trim_start);
            let skip = self.opus.and_then(|opus| opus.first_sample.duration_from(decoded_start))
                .unwrap_or(MediaDuration::ZERO);
            self.offset = (skip.get() as usize).saturating_mul(usize::from(channels));
            if self.offset < self.buffer.len() {
                return Ok(Some(decoded_start.saturating_add(skip)));
            }
        }
    }

    fn seek(&mut self, position: Duration) -> Result<(), DecodeError> {
        if position >= self.duration { self.ended = true; return Ok(()); }
        let channel = self.offset % self.channels as usize;
        let requested = if let Some(opus) = self.opus {
            let requested = opus.first_sample.saturating_add(opus_ticks(position));
            let cue = if position < OPUS_PREROLL {
                opus.stream_start
            } else {
                requested.saturating_sub(opus_ticks(OPUS_PREROLL))
            };
            self.format.seek(SeekMode::Accurate, SeekTo::Timestamp { ts: cue, track_id: self.track })?;
            requested
        } else {
            let time = Time::try_from_nanos_u128(position.as_nanos())
                .ok_or(DecodeError::DecodeError("Audio seek position is out of range"))?;
            self.format.seek(SeekMode::Accurate, SeekTo::Time { time, track_id: Some(self.track) })?.required_ts
        };
        self.decoder.reset(); self.ended = false;
        while let Some(timestamp) = self.fill()? {
            let delta = requested.duration_from(timestamp).unwrap_or(MediaDuration::ZERO);
            let frames = self.time_base.map_or(delta.get(), |base| {
                (base.calc_duration_saturating(delta).as_secs_f64() * f64::from(self.rate)).round() as u64
            });
            let skip = frames.saturating_mul(u64::from(self.channels)).saturating_add((self.offset + channel) as u64);
            if skip < self.buffer.len() as u64 { self.offset = skip as usize; return Ok(()); }
        }
        Err(DecodeError::DecodeError("No samples after seek"))
    }
}

fn opus_ticks(duration: Duration) -> MediaDuration {
    MediaDuration::new((duration.as_secs_f64() * f64::from(OPUS_RATE)).round() as u64)
}

impl Iterator for FileDecoder {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if self.ended { return None; }
        if self.offset >= self.buffer.len() {
            match self.fill() {
                Ok(Some(_)) => {}, Ok(None) => return None,
                Err(error) => { warn!("Audio decoding stopped: {error}"); self.ended = true; return None; },
            }
        }
        let sample = *self.buffer.get(self.offset)?;
        self.offset += 1;
        let adjusted = self.opus.map_or(sample, |opus| (f32::from(sample) * opus.gain).round() as i16);
        Some(f32::from(adjusted) / 32768.0)
    }
}
impl Source for FileDecoder {
    fn current_span_len(&self) -> Option<usize> { if self.ended { Some(0) } else { None } }
    fn channels(&self) -> ChannelCount { ChannelCount::new(self.channels).expect("decoded channel count") }
    fn sample_rate(&self) -> SampleRate { SampleRate::new(self.rate).expect("decoded sample rate") }
    fn total_duration(&self) -> Option<Duration> { Some(self.duration) }
    fn try_seek(&mut self, position: Duration) -> Result<(), SeekError> {
        self.seek(position).map_err(|error| SeekError::Other(std::sync::Arc::new(std::io::Error::other(error.to_string()))))
    }
}

/// Decode the selected track at its native sample precision without starting an audio device.
pub fn verify_audio(path: &Path) -> Result<VerifiedAudio, Error> {
    use symphonia::core::codecs::audio::well_known::{CODEC_ID_AAC, CODEC_ID_ALAC, CODEC_ID_FLAC};

    let mut source = FileDecoder::probe(path, 0, true)?;
    let track = source.format.tracks().iter().find(|track| track.id == source.track)
        .ok_or_else(|| anyhow!("Audio track disappeared"))?;
    let codec = source.decoder.codec_params().codec;
    let exact_pcm_frames = codec == CODEC_ID_FLAC || source.decoder.codec_info().short_name.starts_with("pcm");
    let declared_frames = track.num_frames.filter(|count| *count > 0);
    let declared_ticks = track.duration.filter(|duration| !duration.is_zero());
    let mut report = VerifiedAudio::default();
    let mut packets = 0;
    let mut packet_bytes = 0;
    let mut end_ts = Timestamp::ZERO;
    loop {
        let packet = match source.format.next_packet() {
            Ok(Some(packet)) => packet,
            Ok(None) => break,
            Err(error) => return Err(error.into()),
        };
        if packet.track_id != source.track { continue; }
        let decoded = source.decoder.decode(&packet)?;
        let channels = decoded.spec().channels().count() as u16;
        let rate = decoded.spec().rate();
        anyhow::ensure!(rate > 0 && channels > 0, "Invalid audio signal specification");
        anyhow::ensure!(packets == 0 || (rate == report.sample_rate && channels == report.channels),
            "Audio format changed within the stream");
        report.sample_rate = rate;
        report.channels = channels;
        let decoded_start = packet.pts.saturating_add(packet.trim_start);
        let skip = source.opus.and_then(|opus| opus.first_sample.duration_from(decoded_start))
            .unwrap_or(MediaDuration::ZERO);
        let frames = (decoded.frames() as u64).saturating_sub(skip.get());
        report.frames = report.frames.checked_add(frames).ok_or_else(|| anyhow!("Audio frame count overflow"))?;
        packets += 1;
        packet_bytes += packet.data.len() as u64;
        end_ts = end_ts.max(packet.pts.saturating_add(packet.trim_start).saturating_add(packet.dur));
    }
    anyhow::ensure!(report.frames > 0, "Audio track has no samples");
    if exact_pcm_frames {
        if let Some(expected) = declared_frames {
            anyhow::ensure!(report.frames == expected, "Decoded {} of {expected} declared frames", report.frames);
        }
    } else if matches!(codec, CODEC_ID_AAC | CODEC_ID_ALAC) {
        // ISO BMFF declares track duration in timeline ticks, not necessarily PCM frames.
        if let Some(expected) = declared_ticks {
            let actual = end_ts.duration_from(Timestamp::ZERO).unwrap_or(MediaDuration::ZERO);
            anyhow::ensure!(actual >= expected, "Audio ended at {} of {} declared track ticks", actual.get(), expected.get());
        }
    }
    crate::verification::check_container(path, codec, packets, packet_bytes)?;
    let checksum = source.decoder.finalize().verify_ok;
    anyhow::ensure!(checksum != Some(false), "Audio checksum mismatch");
    report.checksum_verified = checksum == Some(true);
    Ok(report)
}

#[derive(Debug, Default)]
pub struct VerifiedAudio {
    /// Decoded PCM frames per channel, with stream priming removed when available.
    pub frames: u64,
    pub channels: u16,
    pub sample_rate: u32,
    /// A checksum of the decoded audio matched the value declared by the encoder.
    pub checksum_verified: bool,
}

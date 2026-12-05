//! Physical boundaries that playback demuxers may skip while recovering from damaged input.
use anyhow::{ensure, Context, Result};
use std::{
    collections::HashMap,
    fs::File,
    io::{BufRead, BufReader, Read, Seek, SeekFrom},
    path::Path,
};
use symphonia::core::{
    checksum::Crc32,
    codecs::audio::{AudioCodecId, well_known::CODEC_ID_MP3},
    io::Monitor,
};

pub(super) fn check_container(
    path: &Path,
    codec: AudioCodecId,
    packets: u64,
    packet_bytes: u64,
) -> Result<()> {
    let mut reader = BufReader::new(File::open(path)?);
    let len = reader.get_ref().metadata()?.len();
    let prefix = reader.fill_buf()?;
    match prefix {
        [b'O', b'g', b'g', b'S', ..] => check_ogg(&mut reader),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'A', b'V', b'E', ..] => {
            let end = 8 + u64::from(u32::from_le_bytes(prefix[4..8].try_into()?));
            ensure!(end >= 12 && end <= len, "Truncated RIFF/WAVE container");
            let mut offset = 12;
            let mut data = None;
            while offset < end {
                reader.seek(SeekFrom::Start(offset))?;
                let mut header = [0; 8];
                reader.read_exact(&mut header)?;
                let size = u64::from(u32::from_le_bytes(header[4..8].try_into()?));
                offset += 8 + size + (size & 1);
                ensure!(offset <= end, "Truncated WAV chunk");
                if &header[..4] == b"data" {
                    ensure!(
                        data.replace(size).is_none(),
                        "Multiple WAV data chunks are unsupported"
                    );
                } else if &header[..4] == b"LIST" && size >= 4 {
                    let mut kind = [0; 4];
                    reader.read_exact(&mut kind)?;
                    ensure!(&kind != b"wavl", "Segmented WAV audio is unsupported");
                }
            }
            ensure!(data == Some(packet_bytes), "Incomplete WAV audio data");
            Ok(())
        }
        _ if codec == CODEC_ID_MP3
            && !matches!(
                prefix.get(4..8),
                Some(b"ftyp" | b"moov" | b"mdat" | b"wide" | b"free" | b"skip")
            ) =>
        {
            check_mp3(&mut reader, len, packets, packet_bytes)
        }
        _ => Ok(()),
    }
}

fn check_ogg(reader: &mut impl BufRead) -> Result<()> {
    let mut open_streams = HashMap::new();
    let mut payload = Vec::new();
    while !reader.fill_buf()?.is_empty() {
        let mut header = [0; 27];
        reader
            .read_exact(&mut header)
            .context("Truncated Ogg page header")?;
        ensure!(&header[..5] == b"OggS\0", "Invalid Ogg page header");
        let flags = header[5];
        let serial = u32::from_le_bytes(header[14..18].try_into()?);
        let sequence = u32::from_le_bytes(header[18..22].try_into()?);
        let expected = u32::from_le_bytes(header[22..26].try_into()?);
        header[22..26].fill(0);

        if flags & 2 != 0 {
            ensure!(
                open_streams.insert(serial, 0).is_none(),
                "Duplicate Ogg stream start"
            );
        }
        let next = open_streams
            .get_mut(&serial)
            .context("Missing Ogg stream start")?;
        ensure!(sequence == *next, "Discontinuous Ogg page sequence");
        *next = sequence.wrapping_add(1);

        let mut segments = [0; 255];
        let table = &mut segments[..usize::from(header[26])];
        reader
            .read_exact(table)
            .context("Truncated Ogg segment table")?;
        payload.resize(table.iter().map(|&size| usize::from(size)).sum(), 0);
        reader
            .read_exact(&mut payload)
            .context("Truncated Ogg page data")?;
        let mut crc = Crc32::new(0);
        crc.process_buf_bytes(&header);
        crc.process_buf_bytes(table);
        crc.process_buf_bytes(&payload);
        ensure!(crc.crc() == expected, "Ogg page checksum mismatch");
        if flags & 4 != 0 {
            open_streams.remove(&serial);
        }
    }
    ensure!(open_streams.is_empty(), "Missing Ogg end-of-stream page");
    Ok(())
}

fn read_at<const N: usize>(reader: &mut (impl Read + Seek), offset: u64) -> Result<[u8; N]> {
    reader.seek(SeekFrom::Start(offset))?;
    let mut bytes = [0; N];
    reader.read_exact(&mut bytes)?;
    Ok(bytes)
}

fn id3_size(bytes: &[u8]) -> Result<u64> {
    ensure!(bytes.iter().all(|b| *b < 128), "Invalid ID3 tag size");
    Ok(bytes.iter().fold(0, |size, &b| (size << 7) | u64::from(b)))
}

// The MP3 demuxer can resynchronize past damaged frames and treats a short final
// frame as EOF. Account for every byte between the leading and trailing tags.
fn check_mp3(
    reader: &mut (impl Read + Seek),
    mut end: u64,
    packets: u64,
    packet_bytes: u64,
) -> Result<()> {
    let mut start = 0;
    loop {
        let header = read_at::<10>(reader, start)?;
        if &header[..3] != b"ID3" {
            break;
        }
        start += 10 + id3_size(&header[6..10])?;
        if header[3] == 4 && header[5] & 0x10 != 0 {
            start += 10;
        }
        ensure!(start < end, "Truncated ID3 tag");
    }
    if end >= 128 && &read_at::<3>(reader, end - 128)? == b"TAG" {
        end -= 128;
    }
    if end >= 32 {
        let footer = read_at::<32>(reader, end - 32)?;
        if &footer[..8] == b"APETAGEX" {
            let size = u64::from(u32::from_le_bytes(footer[12..16].try_into()?));
            ensure!(size >= 32, "Invalid APE tag size");
            let has_header = footer[23] & 0x80 != 0;
            end = end
                .checked_sub(size + if has_header { 32 } else { 0 })
                .context("Invalid APE tag size")?;
        }
    }
    if end >= 10 {
        let footer = read_at::<10>(reader, end - 10)?;
        if &footer[..3] == b"3DI" && footer[3] == 4 {
            end = end
                .checked_sub(20 + id3_size(&footer[6..10])?)
                .context("Invalid ID3 footer")?;
        }
    }
    ensure!(end.saturating_sub(start) >= 4, "Missing MP3 audio data");
    reader.seek(SeekFrom::Start(start))?;
    let mut header = [0; 52];
    let count = (end - start).min(header.len() as u64) as usize;
    reader.read_exact(&mut header[..count])?;
    // Layer III metadata can occupy one complete leading frame. Its length is
    // derived from the version, bitrate, sample rate and padding in its header.
    ensure!(
        header[0] == 0xff && header[1] & 0xe6 == 0xe2,
        "Invalid first MP3 frame"
    );
    let version = (header[1] >> 3) & 3;
    let mono = header[3] >> 6 == 3;
    let xing_offset = match (version == 3, mono) {
        (true, false) => 36,
        (true, true) | (false, false) => 21,
        (false, true) => 13,
    };
    let xing = matches!(&header[xing_offset..xing_offset + 4], b"Xing" | b"Info");
    let vbri = &header[36..40] == b"VBRI";
    if xing || vbri {
        const MPEG1_KBPS: [u64; 16] = [
            0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 0,
        ];
        const MPEG2_KBPS: [u64; 16] = [
            0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160, 0,
        ];
        let bitrate =
            if version == 3 { MPEG1_KBPS } else { MPEG2_KBPS }[usize::from(header[2] >> 4)];
        let rate_index = usize::from((header[2] >> 2) & 3);
        let base_rate = [44100, 48000, 32000]
            .get(rate_index)
            .context("Invalid MP3 sample rate")?;
        let rate = base_rate
            / match version {
                3 => 1,
                2 => 2,
                0 => 4,
                _ => anyhow::bail!("Invalid MPEG version"),
            };
        ensure!(bitrate > 0, "Invalid MP3 bitrate");
        start += (if version == 3 { 144000 } else { 72000 }) * bitrate / rate
            + u64::from((header[2] >> 1) & 1);
        if xing && header[xing_offset + 7] & 1 != 0 {
            let declared =
                u32::from_be_bytes(header[xing_offset + 8..xing_offset + 12].try_into()?);
            ensure!(
                packets == u64::from(declared),
                "Decoded {packets} of {declared} declared MP3 frames"
            );
        }
    }
    ensure!(
        end.checked_sub(start) == Some(packet_bytes),
        "Missing, truncated or unexpected MP3 frame data"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::verify_audio;

    #[test]
    fn rejects_truncated_fixtures_and_ogg_payload_damage() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("test-fixtures");
        let temporary = tempfile::tempdir().unwrap();
        for name in ["tone.wav", "tone.aiff", "tone.flac", "tone.mp3", "tone.ogg", "tone.opus",
            "tone-aac.m4a", "tone-alac.m4a"] {
            let original = std::fs::read(root.join(name)).unwrap();
            let test = temporary.path().join(name);
            // Check an incomplete header as well as a file with usable format
            // metadata but no complete final packet or trailer.
            for length in [8, original.len() - 128] {
                std::fs::write(&test, &original[..length]).unwrap();
                assert!(verify_audio(&test).is_err(), "{name}: accepted a truncated file ({length} bytes)");
            }
        }

        let original = std::fs::read(root.join("tone.opus")).unwrap();
        let mut damaged = original.clone();
        let last = damaged.len() - 1;
        damaged[last] ^= 1;
        let test = temporary.path().join("tone.opus");
        std::fs::write(&test, damaged).unwrap();
        assert!(verify_audio(&test).is_err(), "Opus accepted an Ogg page with a corrupt CRC");
        assert_eq!(std::fs::read(root.join("tone.opus")).unwrap(), original);
    }

    #[test]
    fn decodes_the_eight_supported_fixtures_and_reports_only_native_audio_checksums() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("test-fixtures");
        for file in [
            "tone.wav",
            "tone.aiff",
            "tone.flac",
            "tone.mp3",
            "tone.ogg",
            "tone.opus",
            "tone-aac.m4a",
            "tone-alac.m4a",
        ] {
            let report =
                verify_audio(&root.join(file)).unwrap_or_else(|error| panic!("{file}: {error}"));
            assert!(report.frames > 0 && report.channels == 2 && report.sample_rate > 0);
            assert_eq!(report.checksum_verified, file == "tone.flac", "{file}");
            if file == "tone.opus" {
                assert_eq!(report.frames, 96_000, "{file}: decoder must exclude priming and tail padding");
            }
            if matches!(
                file,
                "tone.wav" | "tone.aiff" | "tone.flac" | "tone-alac.m4a"
            ) {
                assert_eq!(report.frames, 88200, "{file}");
            }
        }
        assert!(verify_audio(&root.join("tone.spx")).is_err());
    }
}

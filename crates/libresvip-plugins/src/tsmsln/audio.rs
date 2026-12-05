//! Port of `libresvip.plugins.tsmsln.voisona_mobile_audio`.
//!
//! VoiSona Mobile embeds instrumental audio as a FLAC stream inside the
//! `ModileAudioData` field: `<declared size>.<body>`, where the body packs six
//! bits per symbol **least significant bit first** (unlike standard base64) and
//! the declared size is the decoded byte count.

use std::path::{Path, PathBuf};

use libresvip_core::error::{IoContext, LibreSvipError, Result};

/// `.` → 0, `A`-`Z` → 1-26, `a`-`z` → 27-52, `0`-`9` → 53-62, `+` → 63.
const ALPHABET: &[u8; 64] = b".ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+";

/// The alphabet index of `symbol`, or `None` when it is not in the table.
fn symbol_value(symbol: u8) -> Option<u32> {
    ALPHABET
        .iter()
        .position(|candidate| *candidate == symbol)
        .map(|index| index as u32)
}

/// `decode_audio_data` — the FLAC stream stored in a `ModileAudioData` field.
pub fn decode_audio_data(field: &str) -> Result<Vec<u8>> {
    let (size_text, body) = match field.split_once('.') {
        Some((size, body)) => (size, body),
        // `str.partition` returns an empty separator remainder when the
        // character is missing, which then fails the same way.
        None => (field, ""),
    };
    let size: usize = size_text.trim().parse().map_err(|error| {
        LibreSvipError::Validation(format!("invalid embedded audio size {size_text:?}: {error}"))
    })?;
    let mut buffer: Vec<u8> = Vec::with_capacity(size);
    let mut accumulator: u32 = 0;
    let mut bit_count: u32 = 0;
    for symbol in body.bytes() {
        let value = symbol_value(symbol).ok_or_else(|| {
            LibreSvipError::Validation(format!(
                "invalid character {:?} in embedded audio data",
                symbol as char
            ))
        })?;
        accumulator |= value << bit_count;
        bit_count += 6;
        while bit_count >= 8 {
            buffer.push((accumulator & 0xFF) as u8);
            accumulator >>= 8;
            bit_count -= 8;
        }
    }
    buffer.truncate(size);
    Ok(buffer)
}

/// `encode_audio_data` — packs a FLAC stream into the field format.
pub fn encode_audio_data(flac: &[u8]) -> String {
    let mut chars: Vec<u8> = Vec::with_capacity(flac.len() * 4 / 3 + 8);
    let mut accumulator: u32 = 0;
    let mut bit_count: u32 = 0;
    for byte in flac {
        accumulator |= u32::from(*byte) << bit_count;
        bit_count += 8;
        while bit_count >= 6 {
            chars.push(ALPHABET[(accumulator & 0x3F) as usize]);
            accumulator >>= 6;
            bit_count -= 6;
        }
    }
    if bit_count > 0 {
        chars.push(ALPHABET[(accumulator & 0x3F) as usize]);
    }
    let mut field = String::with_capacity(chars.len() + 8);
    field.push_str(&flac.len().to_string());
    field.push('.');
    field.push_str(&String::from_utf8_lossy(&chars));
    field
}

/// `extract_audio_files` — writes the embedded streams next to the project.
///
/// The paths are returned even when nothing was written, so that instrumental
/// track import can still reference the expected location.
pub fn extract_audio_files(
    path: &Path,
    audio_data: &[String],
    extract_audio: bool,
) -> Result<Vec<PathBuf>> {
    let parent = path.parent().unwrap_or_else(|| Path::new(""));
    let stem = path
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut paths = Vec::with_capacity(audio_data.len());
    for (index, data) in audio_data.iter().enumerate() {
        let audio_path = parent.join(format!("{stem}_{}.flac", index + 1));
        if extract_audio && !audio_path.exists() {
            let bytes = decode_audio_data(data)?;
            libresvip_core::io::write(&audio_path, bytes).at_path(&audio_path)?;
        }
        paths.push(audio_path);
    }
    Ok(paths)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The packing is little-endian at six bits per symbol, so the alphabet
    /// ordering matters: standard base64 would produce different symbols.
    #[test]
    fn round_trip_through_the_alphabet() {
        for payload in [
            Vec::new(),
            vec![0u8],
            vec![0xFF, 0x00, 0x7F, 0x80],
            b"fLaC\x00\x00\x00\x22".to_vec(),
        ] {
            let field = encode_audio_data(&payload);
            assert_eq!(decode_audio_data(&field).unwrap(), payload, "field {field}");
        }
    }

    #[test]
    fn known_encoding() {
        // Values taken from the reference implementation, which pins both the
        // alphabet order and the LSB-first packing.
        assert_eq!(encode_audio_data(&[0x01]), "1.A.");
        assert_eq!(encode_audio_data(&[0x20]), "1.f.");
        assert_eq!(encode_audio_data(b"fLaC"), "4.lwTXCA");
        assert_eq!(
            encode_audio_data(&[0xFF, 0x00, 0x7F, 0x80]),
            "4.+Cve.B"
        );
        assert_eq!(decode_audio_data("1.A.").unwrap(), vec![0x01]);
        assert_eq!(
            decode_audio_data("4.+Cve.B").unwrap(),
            vec![0xFF, 0x00, 0x7F, 0x80]
        );
    }

    #[test]
    fn malformed_fields_are_errors() {
        assert!(decode_audio_data("x.AB").is_err());
        assert!(decode_audio_data("2.*").is_err());
    }
}

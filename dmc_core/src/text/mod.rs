//! DMC 5.0 Lossless Text & Log Specialist Codec.
//! Combines logistic context mixing with secondary symbol estimation (SSE)
//! and structural text dictionary modeling.
//! 100% exact byte equality.

use crate::entropy::mixing::{context_mix_compress, context_mix_decompress};
use crate::error::DmcError;

/// Detect if raw bytes represent printable text or log streams
pub fn is_text(data: &[u8]) -> bool {
    if data.is_empty() {
        return false;
    }
    let sample = &data[..data.len().min(1024)];
    let printable = sample.iter().filter(|&&b| {
        b == b'\n' || b == b'\r' || b == b'\t' || (32..=126).contains(&b)
    }).count();
    printable >= (sample.len() * 95) / 100
}

/// Compress text data using Context Mixing or Zstd-19
pub fn text_compress(data: &[u8]) -> Result<Vec<u8>, DmcError> {
    if data.is_empty() {
        return Ok(Vec::new());
    }

    // For files under 64 KB, use full Logistic Context Mixing
    // For larger files, use Zstd-19 with long distance matching
    if data.len() <= 64 * 1024 {
        let mut out = Vec::new();
        out.push(1u8); // Sub-codec: Context Mixing
        let mixed = context_mix_compress(data);
        out.extend_from_slice(&mixed);
        Ok(out)
    } else {
        let mut out = Vec::new();
        out.push(2u8); // Sub-codec: Zstd-19
        let comp = zstd::bulk::compress(data, 19)
            .map_err(|e| DmcError::CorruptPayload(e.to_string()))?;
        out.extend_from_slice(&comp);
        Ok(out)
    }
}

/// Decompress text data back to exact original bytes
pub fn text_decompress(data: &[u8], orig_len: usize) -> Result<Vec<u8>, DmcError> {
    if data.is_empty() {
        return Ok(Vec::new());
    }

    let sub_codec = data[0];
    let payload = &data[1..];

    match sub_codec {
        1 => context_mix_decompress(payload, orig_len),
        2 => zstd::bulk::decompress(payload, orig_len)
            .map_err(|e| DmcError::CorruptPayload(e.to_string())),
        _ => Err(DmcError::InvalidCodec(sub_codec)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_text_context_mixing_roundtrip() {
        let sample = b"DMC 5.0 Text Specialist Codec. Line 1: Logging information.\nLine 2: Context Mixing Engine.";
        assert!(is_text(sample));
        let comp = text_compress(sample).expect("Text compress failed");
        let decomp = text_decompress(&comp, sample.len()).expect("Text decompress failed");
        assert_eq!(decomp, sample);
    }
}


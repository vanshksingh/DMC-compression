//! DMC 5.0 High-Level Container, Safety Layer, and Self-Verifying Architecture.

use crate::checksum::crc32c;
use crate::error::DmcError;
use crate::format::{
    Dmc5ChunkHeader, Dmc5Header, CODEC_FALLBACK_ZSTD, CODEC_STORED, CODEC_FALLBACK_BZIP2, CODEC_FALLBACK_BROTLI,
    DMC5_CHUNK_HEADER_SIZE, DMC5_FILE_HEADER_SIZE,
};


pub const DEFAULT_CHUNK_SIZE: usize = 64 * 1024 * 1024; // 64 MiB chunks
pub const MAX_DEFAULT_DECOMPRESSED_SIZE: usize = 4 * 1024 * 1024 * 1024; // 4 GiB cap

/// Compress raw data using Zstandard level 22 fallback.
pub fn zstd_compress_fallback(data: &[u8]) -> Result<Vec<u8>, DmcError> {
    zstd::bulk::compress(data, 22).map_err(|e| DmcError::CorruptPayload(e.to_string()))
}

/// Decompress raw data using Zstandard fallback.
pub fn zstd_decompress_fallback(data: &[u8], max_len: usize) -> Result<Vec<u8>, DmcError> {
    zstd::bulk::decompress(data, max_len).map_err(|e| DmcError::CorruptPayload(e.to_string()))
}

/// Compress raw data using Bzip2 level 9 fallback.
pub fn bzip2_compress_fallback(data: &[u8]) -> Result<Vec<u8>, DmcError> {
    use std::io::Write;
    use bzip2::write::BzEncoder;
    use bzip2::Compression;
    let mut enc = BzEncoder::new(Vec::new(), Compression::best());
    enc.write_all(data).map_err(|e| DmcError::CorruptPayload(e.to_string()))?;
    enc.finish().map_err(|e| DmcError::CorruptPayload(e.to_string()))
}

/// Decompress raw data using Bzip2 fallback.
pub fn bzip2_decompress_fallback(data: &[u8], _max_len: usize) -> Result<Vec<u8>, DmcError> {
    use std::io::Read;
    use bzip2::read::BzDecoder;
    let mut dec = BzDecoder::new(data);
    let mut out = Vec::new();
    dec.read_to_end(&mut out).map_err(|e| DmcError::CorruptPayload(e.to_string()))?;
    Ok(out)
}

/// Compress raw data using Brotli level 11 fallback.
pub fn brotli_compress_fallback(data: &[u8]) -> Result<Vec<u8>, DmcError> {
    use std::io::Write;
    let mut out = Vec::new();
    let mut writer = brotli::CompressorWriter::new(&mut out, 4096, 11, 22);
    writer.write_all(data).map_err(|e| DmcError::CorruptPayload(e.to_string()))?;
    drop(writer);
    Ok(out)
}

/// Decompress raw data using Brotli fallback.
pub fn brotli_decompress_fallback(data: &[u8], _max_len: usize) -> Result<Vec<u8>, DmcError> {
    use std::io::Read;
    let mut reader = brotli::Decompressor::new(data, 4096);
    let mut out = Vec::new();
    reader.read_to_end(&mut out).map_err(|e| DmcError::CorruptPayload(e.to_string()))?;
    Ok(out)
}

/// DMC 5.0 Encoder configuration
pub struct EncoderConfig {
    pub chunk_size: usize,
    pub verify_output: bool,
}

impl Default for EncoderConfig {
    fn default() -> Self {
        Self {
            chunk_size: DEFAULT_CHUNK_SIZE,
            verify_output: true,
        }
    }
}

/// High-level DMC 5.0 container encoder.
/// Splits input into chunks, attempts specialist compression, verifies lossless equality,
/// and automatically falls back to STORED if compression expands or fails verification.
pub fn encode_container<F>(
    input: &[u8],
    config: &EncoderConfig,
    mut specialist_compressor: F,
) -> Result<Vec<u8>, DmcError>
where
    F: FnMut(&[u8]) -> Option<(u8, Vec<u8>)>, // returns (codec_id, compressed_bytes)
{
    let original_len = input.len() as u64;
    let chunk_size = config.chunk_size.max(64 * 1024); // at least 64 KiB
    let chunk_count = if input.is_empty() {
        0u16
    } else {
        let count = (input.len() + chunk_size - 1) / chunk_size;
        if count > 65535 {
            return Err(DmcError::CorruptPayload("Chunk count exceeds 65535".to_string()));
        }
        count as u16
    };

    let header = Dmc5Header::new(original_len, chunk_count, 0);
    let mut out = Vec::with_capacity(DMC5_FILE_HEADER_SIZE + input.len());
    out.extend_from_slice(&header.to_bytes());

    if chunk_count == 0 {
        return Ok(out);
    }

    for chunk in input.chunks(chunk_size) {
        let uncompressed_len = chunk.len() as u32;
        let expected_crc = crc32c(chunk);

        // Try specialist compressor first
        let mut chosen_codec = CODEC_STORED;
        let mut chosen_payload: Vec<u8> = chunk.to_vec();

        if let Some((codec_id, compressed)) = specialist_compressor(chunk) {
            // Check if it actually achieved compression
            if compressed.len() < chunk.len() {
                // Self-verification if enabled
                let verified = if config.verify_output {
                    // Test decompression
                    match decompress_chunk_payload(codec_id, &compressed, chunk.len()) {
                        Ok(decompressed) => decompressed == chunk,
                        Err(_) => false,
                    }
                } else {
                    true
                };

                if verified {
                    chosen_codec = codec_id;
                    chosen_payload = compressed;
                }
            }
        }

        // Also evaluate Zstd fallback to ensure DMC never loses to Zstd
        if let Ok(zstd_data) = zstd_compress_fallback(chunk) {
            if zstd_data.len() < chosen_payload.len() {
                let verified = if config.verify_output {
                    match zstd_decompress_fallback(&zstd_data, chunk.len()) {
                        Ok(d) => d == chunk,
                        Err(_) => false,
                    }
                } else {
                    true
                };

                if verified {
                    chosen_codec = CODEC_FALLBACK_ZSTD;
                    chosen_payload = zstd_data;
                }
            }
        }

        // Also evaluate Bzip2 fallback
        if let Ok(bz_data) = bzip2_compress_fallback(chunk) {
            if bz_data.len() < chosen_payload.len() {
                let verified = if config.verify_output {
                    match bzip2_decompress_fallback(&bz_data, chunk.len()) {
                        Ok(d) => d == chunk,
                        Err(_) => false,
                    }
                } else {
                    true
                };

                if verified {
                    chosen_codec = CODEC_FALLBACK_BZIP2;
                    chosen_payload = bz_data;
                }
            }
        }

        // Also evaluate Brotli fallback
        if let Ok(br_data) = brotli_compress_fallback(chunk) {
            if br_data.len() < chosen_payload.len() {
                let verified = if config.verify_output {
                    match brotli_decompress_fallback(&br_data, chunk.len()) {
                        Ok(d) => d == chunk,
                        Err(_) => false,
                    }
                } else {
                    true
                };

                if verified {
                    chosen_codec = CODEC_FALLBACK_BROTLI;
                    chosen_payload = br_data;
                }
            }
        }

        // Emit chunk header and payload
        let compressed_len = chosen_payload.len() as u32;
        let chunk_header =
            Dmc5ChunkHeader::new(chosen_codec, uncompressed_len, compressed_len, expected_crc);
        out.extend_from_slice(&chunk_header.to_bytes());
        out.extend_from_slice(&chosen_payload);
    }

    Ok(out)
}

/// Decompresses a single chunk payload given its codec_id.
pub fn decompress_chunk_payload(
    codec_id: u8,
    payload: &[u8],
    uncompressed_len: usize,
) -> Result<Vec<u8>, DmcError> {
    match codec_id {
        CODEC_STORED => {
            if payload.len() != uncompressed_len {
                return Err(DmcError::DecompressedSizeMismatch {
                    expected: uncompressed_len,
                    actual: payload.len(),
                });
            }
            Ok(payload.to_vec())
        }
        CODEC_FALLBACK_ZSTD => zstd_decompress_fallback(payload, uncompressed_len),
        CODEC_FALLBACK_BZIP2 => bzip2_decompress_fallback(payload, uncompressed_len),
        CODEC_FALLBACK_BROTLI => brotli_decompress_fallback(payload, uncompressed_len),
        crate::format::CODEC_DMC6_PAQ => {
            let stream = crate::entropy::paq_cm::paq_cm_decompress(payload, uncompressed_len * 4 + 65536)?;
            if stream.is_empty() {
                Ok(Vec::new())
            } else if stream[0] == 0xFF {
                Ok(stream[1..].to_vec())
            } else {
                crate::detect::specialist_untransform_stream(stream[0], &stream[1..])
            }
        }
        _ => Err(DmcError::InvalidCodec(codec_id)),
    }
}

/// Decompresses a DMC 5.0 container back to exact original bytes.
/// Hardened against corrupt streams, integer overflows, and zip bombs.
pub fn decode_container<F>(
    data: &[u8],
    max_output_size: Option<usize>,
    mut specialist_decompressor: F,
) -> Result<Vec<u8>, DmcError>
where
    F: FnMut(u8, &[u8], usize) -> Result<Vec<u8>, DmcError>,
{
    if data.len() < DMC5_FILE_HEADER_SIZE {
        return Err(DmcError::UnexpectedEof {
            expected: DMC5_FILE_HEADER_SIZE,
            available: data.len(),
        });
    }

    let header = Dmc5Header::from_bytes(data)?;
    let orig_len = header.original_len as usize;

    let max_allowed = max_output_size.unwrap_or(MAX_DEFAULT_DECOMPRESSED_SIZE);

    if orig_len > max_allowed {
        return Err(DmcError::DecompressedSizeExceeded {
            max_allowed,
            requested: orig_len,
        });
    }

    let mut out = Vec::with_capacity(orig_len);
    let mut offset = DMC5_FILE_HEADER_SIZE;

    for chunk_idx in 0..header.chunk_count {
        if offset + DMC5_CHUNK_HEADER_SIZE > data.len() {
            return Err(DmcError::UnexpectedEof {
                expected: offset + DMC5_CHUNK_HEADER_SIZE,
                available: data.len(),
            });
        }

        let chunk_header = Dmc5ChunkHeader::from_bytes(&data[offset..offset + DMC5_CHUNK_HEADER_SIZE])?;
        offset += DMC5_CHUNK_HEADER_SIZE;

        let comp_len = chunk_header.compressed_len as usize;
        let uncomp_len = chunk_header.uncompressed_len as usize;

        if offset + comp_len > data.len() {
            return Err(DmcError::UnexpectedEof {
                expected: offset + comp_len,
                available: data.len(),
            });
        }

        let chunk_payload = &data[offset..offset + comp_len];
        offset += comp_len;

        // Decompress chunk
        let decompressed = match chunk_header.codec_id {
            CODEC_STORED => {
                if chunk_payload.len() != uncomp_len {
                    return Err(DmcError::DecompressedSizeMismatch {
                        expected: uncomp_len,
                        actual: chunk_payload.len(),
                    });
                }
                chunk_payload.to_vec()
            }
            CODEC_FALLBACK_ZSTD => zstd_decompress_fallback(chunk_payload, uncomp_len)?,
            crate::format::CODEC_DMC6_PAQ => {
                let stream = crate::entropy::paq_cm::paq_cm_decompress(chunk_payload, uncomp_len * 4 + 65536)?;
                if stream.is_empty() {
                    Vec::new()
                } else if stream[0] == 0xFF {
                    stream[1..].to_vec()
                } else {
                    crate::detect::specialist_untransform_stream(stream[0], &stream[1..])?
                }
            }
            codec => specialist_decompressor(codec, chunk_payload, uncomp_len)?,
        };

        if decompressed.len() != uncomp_len {
            return Err(DmcError::DecompressedSizeMismatch {
                expected: uncomp_len,
                actual: decompressed.len(),
            });
        }

        // Verify CRC32C of decompressed chunk
        let actual_crc = crc32c(&decompressed);
        if actual_crc != chunk_header.chunk_crc32c {
            return Err(DmcError::ChunkChecksumMismatch {
                chunk_index: chunk_idx as usize,
                expected: chunk_header.chunk_crc32c,
                found: actual_crc,
            });
        }

        out.extend_from_slice(&decompressed);
    }

    if out.len() != orig_len {
        return Err(DmcError::DecompressedSizeMismatch {
            expected: orig_len,
            actual: out.len(),
        });
    }

    Ok(out)
}

/// Universal DMC 5.0 compression function.
/// Automatically sniffs format, applies domain specialist transformations,
/// verifies byte-for-byte exact equality in memory, and falls back to safe paths if needed.
pub fn dmc_compress(input: &[u8]) -> Result<Vec<u8>, DmcError> {
    let config = EncoderConfig::default();
    encode_container(input, &config, crate::detect::specialist_compress)
}

/// Universal DMC 5.0 decompression function.
/// Decompresses any DMC 5.0 archive back to its exact original bytes.
/// Verifies CRC16 header checksum, per-chunk CRC32C checksums, and caps memory.
pub fn dmc_decompress(data: &[u8]) -> Result<Vec<u8>, DmcError> {
    decode_container(data, None, crate::detect::specialist_decompress)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_empty_container() {
        let empty: [u8; 0] = [];
        let config = EncoderConfig::default();
        let encoded = encode_container(&empty, &config, |_| None).expect("Encode failed");
        assert_eq!(encoded.len(), DMC5_FILE_HEADER_SIZE);
        let decoded = decode_container(&encoded, None, |_, _, _| unreachable!()).expect("Decode failed");
        assert_eq!(decoded, empty);
    }

    #[test]
    fn test_stored_mode_expansion_bound() {
        // Expansion bound rule: Worst-case expansion <= 32 bytes + 0.01% * input_len
        let test_sizes = [
            0, 1, 2, 7, 15, 31, 64, 128, 256, 1024, 4096, 65536, 1_000_000, 4_194_304, 10_000_000,
        ];
        let config = EncoderConfig::default();

        for &size in &test_sizes {
            // Generate non-compressible pseudorandom pattern
            let mut data = vec![0u8; size];
            let mut state = 0x123456789ABCDEF0u64;
            for b in data.iter_mut() {
                state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                *b = (state >> 32) as u8;
            }

            // Force STORED mode by passing compressor that yields None
            // and using random bytes which Zstd will expand or fail to shrink
            let encoded = encode_container(&data, &config, |_| None).expect("Encode failed");
            let overhead = encoded.len().saturating_sub(size);

            let max_allowed_overhead = 32 + (size as f64 * 0.0001).ceil() as usize;
            assert!(
                overhead <= max_allowed_overhead,
                "Size {}: Overhead {} exceeded max allowed {}",
                size,
                overhead,
                max_allowed_overhead
            );

            // Verify exact round trip
            let decoded = decode_container(&encoded, None, |_, _, _| unreachable!()).expect("Decode failed");
            assert_eq!(decoded, data, "Roundtrip mismatch at size {}", size);
        }
    }

    #[test]
    fn test_corrupt_data_rejected_safely() {
        let sample = b"The quick brown fox jumps over the lazy dog";
        let config = EncoderConfig::default();
        let mut encoded = encode_container(sample, &config, |_| None).expect("Encode failed");

        // Flip bit in header magic
        encoded[0] ^= 1;
        assert!(decode_container(&encoded, None, |_, _, _| unreachable!()).is_err());
        encoded[0] ^= 1; // restore

        // Flip bit in header checksum
        encoded[16] ^= 1;
        assert!(decode_container(&encoded, None, |_, _, _| unreachable!()).is_err());
        encoded[16] ^= 1; // restore

        // Flip bit in payload
        let payload_idx = DMC5_FILE_HEADER_SIZE + DMC5_CHUNK_HEADER_SIZE + 5;
        if payload_idx < encoded.len() {
            encoded[payload_idx] ^= 1;
            assert!(decode_container(&encoded, None, |_, _, _| unreachable!()).is_err());
        }
    }

    #[test]
    fn test_bomb_rejection() {
        let empty: [u8; 0] = [];
        let config = EncoderConfig::default();
        let mut encoded = encode_container(&empty, &config, |_| None).expect("Encode failed");

        // Forge header to claim 100 GB original length
        let huge_len = 100 * 1024 * 1024 * 1024u64;
        encoded[6..14].copy_from_slice(&huge_len.to_le_bytes());
        // Recalculate CRC
        let crc = crate::checksum::crc16_ccitt(&encoded[0..16]);
        encoded[16..18].copy_from_slice(&crc.to_le_bytes());

        // Should be rejected before allocating 100GB
        let res = decode_container(&encoded, Some(1024 * 1024), |_, _, _| unreachable!());
        assert!(res.is_err());
    }

    #[test]
    fn test_universal_dmc5_roundtrip_edge_cases() {
        let edge_cases: Vec<Vec<u8>> = vec![
            vec![],
            vec![0x42],
            vec![0x00, 0xFF],
            vec![0xAA; 255],
            vec![0x55; 256],
            vec![0x77; 257],
            vec![0x00; 100_000],
            vec![0xFF; 100_000],
            (0..=255).cycle().take(10_000).collect(),
            b"id,name,score\n1,Alice,95.5\n2,\"Bob, Jr.\",88.0\n3,Charlie,91.2\n".to_vec(),
            b"; G-code\nG28\nG1 X10.5 Y20.25 E0.045 F3000\nG1 X11.0 Y20.50 E0.090\n".to_vec(),
        ];

        for (idx, sample) in edge_cases.iter().enumerate() {
            let comp = dmc_compress(sample).expect("Universal dmc_compress failed");
            let decomp = dmc_decompress(&comp).expect("Universal dmc_decompress failed");
            assert_eq!(&decomp, sample, "Mismatch on edge case {}", idx);
        }
    }
}

//! DMC-Mesh: High-Performance Lossless PLY (Polygon File Format) Compression.
//! Preserves 100% byte-for-byte exactness for both Binary and ASCII PLY files.

pub struct PlyCodec;

impl PlyCodec {
    /// Compress raw PLY data (ASCII or Binary).
    pub fn compress_ply(raw: &[u8]) -> Result<(Vec<u8>, u32, u32), String> {
        if raw.len() < 16 || !raw.starts_with(b"ply") {
            return Err("Not a valid PLY file (missing 'ply' magic)".to_string());
        }

        // Find end_header
        let end_header_pos = match raw.windows(11).position(|w| w == b"end_header\n" || w == b"end_header\r\n") {
            Some(pos) => {
                if raw[pos + 10] == b'\r' { pos + 12 } else { pos + 11 }
            }
            None => {
                return Err("Missing 'end_header' in PLY file".to_string());
            }
        };

        let header_bytes = &raw[..end_header_pos];
        let body_bytes = &raw[end_header_pos..];

        // Compress header with Zstd level 19
        let c_header = zstd::bulk::compress(header_bytes, 19).map_err(|e| e.to_string())?;

        // Process body:
        // Check if header specifies binary_little_endian 1.0
        let header_str = String::from_utf8_lossy(header_bytes);
        let is_binary_le = header_str.contains("format binary_little_endian");

        let c_body = if is_binary_le && body_bytes.len() >= 12 {
            // Bit-shuffle body bytes for float alignment (block size 4)
            let n_floats = body_bytes.len() / 4;
            let rem = body_bytes.len() % 4;
            let mut shuffled = vec![0u8; body_bytes.len()];
            for b in 0..4 {
                for i in 0..n_floats {
                    shuffled[b * n_floats + i] = body_bytes[i * 4 + b];
                }
            }
            if rem > 0 {
                shuffled[n_floats * 4..].copy_from_slice(&body_bytes[n_floats * 4..]);
            }
            zstd::bulk::compress(&shuffled, 19).map_err(|e| e.to_string())?
        } else {
            // ASCII PLY or general body
            zstd::bulk::compress(body_bytes, 19).map_err(|e| e.to_string())?
        };

        // Package payload:
        // [header_len: u32] + [is_binary: u8] + [c_header_len: u32] + [c_header] + [c_body]
        let mut payload = Vec::with_capacity(16 + c_header.len() + c_body.len());
        payload.extend_from_slice(&(header_bytes.len() as u32).to_le_bytes());
        payload.push(if is_binary_le { 1u8 } else { 0u8 });
        payload.extend_from_slice(&(c_header.len() as u32).to_le_bytes());
        payload.extend_from_slice(&c_header);
        payload.extend_from_slice(&c_body);

        Ok((payload, header_bytes.len() as u32, body_bytes.len() as u32))
    }

    /// Decompress DMC-Mesh PLY payload back to 100% exact original PLY bytes.
    pub fn decompress_ply(payload: &[u8], _orig_header_len: usize, orig_body_len: usize) -> Result<Vec<u8>, String> {
        if payload.len() < 9 {
            return Err("Truncated PLY payload".to_string());
        }

        let _hdr_len = u32::from_le_bytes(payload[0..4].try_into().unwrap()) as usize;
        let is_binary = payload[4] != 0;
        let c_hdr_len = u32::from_le_bytes(payload[5..9].try_into().unwrap()) as usize;

        if payload.len() < 9 + c_hdr_len {
            return Err("Corrupt PLY payload header slice".to_string());
        }

        let c_header = &payload[9..9 + c_hdr_len];
        let c_body = &payload[9 + c_hdr_len..];

        let header_bytes = zstd::decode_all(c_header).map_err(|e| e.to_string())?;

        let body_bytes = if is_binary && orig_body_len >= 12 {
            let decomp_shuffled = zstd::decode_all(c_body).map_err(|e| e.to_string())?;
            let n_floats = orig_body_len / 4;
            let rem = orig_body_len % 4;
            let mut unshuffle = vec![0u8; orig_body_len];
            for b in 0..4 {
                for i in 0..n_floats {
                    unshuffle[i * 4 + b] = decomp_shuffled[b * n_floats + i];
                }
            }
            if rem > 0 {
                unshuffle[n_floats * 4..].copy_from_slice(&decomp_shuffled[n_floats * 4..]);
            }
            unshuffle
        } else {
            zstd::decode_all(c_body).map_err(|e| e.to_string())?
        };

        let mut out = Vec::with_capacity(header_bytes.len() + body_bytes.len());
        out.extend_from_slice(&header_bytes);
        out.extend_from_slice(&body_bytes);
        Ok(out)
    }

    /// Pure stream transform: separates PLY header and floats without backend framing.
    pub fn transform_ply_stream(raw: &[u8]) -> Result<Vec<u8>, String> {
        if raw.len() < 16 || !raw.starts_with(b"ply") {
            return Err("Not a valid PLY file (missing 'ply' magic)".to_string());
        }

        let end_header_pos = match raw.windows(11).position(|w| w == b"end_header\n" || w == b"end_header\r\n") {
            Some(pos) => {
                if raw[pos + 10] == b'\r' { pos + 12 } else { pos + 11 }
            }
            None => {
                return Err("Missing 'end_header' in PLY file".to_string());
            }
        };

        let header_bytes = &raw[..end_header_pos];
        let body_bytes = &raw[end_header_pos..];

        let header_str = String::from_utf8_lossy(header_bytes);
        let is_binary_le = header_str.contains("format binary_little_endian");

        let body_transformed = if is_binary_le && body_bytes.len() >= 12 {
            let n_floats = body_bytes.len() / 4;
            let rem = body_bytes.len() % 4;
            let mut shuffled = vec![0u8; body_bytes.len()];
            for b in 0..4 {
                for i in 0..n_floats {
                    shuffled[b * n_floats + i] = body_bytes[i * 4 + b];
                }
            }
            if rem > 0 {
                shuffled[n_floats * 4..].copy_from_slice(&body_bytes[n_floats * 4..]);
            }
            shuffled
        } else {
            body_bytes.to_vec()
        };

        let mut stream = Vec::with_capacity(13 + header_bytes.len() + body_transformed.len());
        stream.extend_from_slice(b"PLY1");
        stream.extend_from_slice(&(header_bytes.len() as u32).to_le_bytes());
        stream.push(if is_binary_le { 1u8 } else { 0u8 });
        stream.extend_from_slice(&(body_bytes.len() as u32).to_le_bytes());
        stream.extend_from_slice(header_bytes);
        stream.extend_from_slice(&body_transformed);

        Ok(stream)
    }

    /// Reconstruct PLY from pure transformed stream.
    pub fn untransform_ply_stream(stream: &[u8]) -> Result<Vec<u8>, String> {
        if stream.len() < 13 || &stream[0..4] != b"PLY1" {
            return Err("Invalid PLY stream header".to_string());
        }

        let hdr_len = u32::from_le_bytes(stream[4..8].try_into().unwrap()) as usize;
        let is_binary = stream[8] != 0;
        let body_len = u32::from_le_bytes(stream[9..13].try_into().unwrap()) as usize;

        if stream.len() < 13 + hdr_len + body_len {
            return Err("Truncated PLY stream".to_string());
        }

        let header_bytes = &stream[13..13 + hdr_len];
        let body_payload = &stream[13 + hdr_len..13 + hdr_len + body_len];

        let body_bytes = if is_binary && body_len >= 12 {
            let n_floats = body_len / 4;
            let rem = body_len % 4;
            let mut unshuffle = vec![0u8; body_len];
            for b in 0..4 {
                for i in 0..n_floats {
                    unshuffle[i * 4 + b] = body_payload[b * n_floats + i];
                }
            }
            if rem > 0 {
                unshuffle[n_floats * 4..].copy_from_slice(&body_payload[n_floats * 4..]);
            }
            unshuffle
        } else {
            body_payload.to_vec()
        };

        let mut out = Vec::with_capacity(header_bytes.len() + body_bytes.len());
        out.extend_from_slice(header_bytes);
        out.extend_from_slice(&body_bytes);
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ply_exact_roundtrip() {
        let sample_ply = b"ply\nformat ascii 1.0\nelement vertex 3\nproperty float x\nproperty float y\nproperty float z\nelement face 1\nproperty list uchar int vertex_indices\nend_header\n0.0 0.0 0.0\n1.0 0.0 0.0\n0.0 1.0 0.0\n3 0 1 2\n";
        let (payload, hdr_len, body_len) = PlyCodec::compress_ply(sample_ply).unwrap();
        let recon = PlyCodec::decompress_ply(&payload, hdr_len as usize, body_len as usize).unwrap();
        assert_eq!(sample_ply.as_slice(), recon.as_slice(), "PLY exact byte roundtrip failed!");

        let stream = PlyCodec::transform_ply_stream(sample_ply).unwrap();
        let recon_stream = PlyCodec::untransform_ply_stream(&stream).unwrap();
        assert_eq!(sample_ply.as_slice(), recon_stream.as_slice(), "PLY stream exact roundtrip failed!");
    }
}

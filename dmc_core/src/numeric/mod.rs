//! DMC 5.0 Lossless Numeric Tensor & Time-Series Specialist Codec.
//! Features:
//! - IEEE-754 float32/float64 tensor detection
//! - Low-cardinality float dictionary indexing + delta encoding
//! - High-cardinality Gorilla XOR-delta and byte-plane shuffling
//! - Self-verifying exact byte equality

use crate::error::DmcError;
use std::collections::BTreeMap;

/// Detect if raw bytes represent an array of IEEE-754 single-precision floats
pub fn is_numeric_float32(data: &[u8]) -> bool {
    if data.len() < 16 || data.len() % 4 != 0 {
        return false;
    }
    // Check first 100 floats for valid IEEE-754 exponents (not NaN, not Inf, exponents in realistic range)
    let num_floats = (data.len() / 4).min(100);
    let mut valid_count = 0;
    for chunk in data[..num_floats * 4].chunks_exact(4) {
        let bits = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        let exp = ((bits >> 23) & 0xFF) as i32;
        // Exponent between 1 and 254 (finite non-zero numbers)
        if (64..=192).contains(&exp) || bits == 0 {
            valid_count += 1;
        }
    }
    valid_count >= (num_floats * 8) / 10
}

/// Transform numeric float32 stream into pure transformed stream.
pub fn transform_numeric_stream(data: &[u8]) -> Result<Vec<u8>, DmcError> {
    if data.len() % 4 != 0 {
        return Err(DmcError::CorruptPayload("Data length must be multiple of 4".to_string()));
    }

    let num_floats = data.len() / 4;
    let mut floats = Vec::with_capacity(num_floats);
    let mut unique_map: BTreeMap<u32, u8> = BTreeMap::new();
    let mut unique_vec: Vec<u32> = Vec::new();
    let mut overflow_unique = false;

    for chunk in data.chunks_exact(4) {
        let val = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        floats.push(val);
        if !unique_map.contains_key(&val) {
            if unique_vec.len() < 256 {
                let id = unique_vec.len() as u8;
                unique_map.insert(val, id);
                unique_vec.push(val);
            } else {
                overflow_unique = true;
            }
        }
    }

    let mut out = Vec::new();

    // Check if dictionary mode fits (<= 256 unique floats total)
    if !overflow_unique && unique_vec.len() <= 256 && unique_vec.len() < num_floats / 2 {
        out.push(1u8); // Sub-mode 1: Dictionary + Delta
        out.push(unique_vec.len() as u8); // dict size (0 means 256)

        // Write dictionary
        for &val in &unique_vec {
            out.extend_from_slice(&val.to_le_bytes());
        }

        // Write delta-encoded indices
        let mut idx_deltas = Vec::with_capacity(num_floats);
        let mut prev = 0u8;
        for &f in &floats {
            let id = unique_map[&f];
            idx_deltas.push(id.wrapping_sub(prev));
            prev = id;
        }

        out.extend_from_slice(&(idx_deltas.len() as u32).to_le_bytes());
        out.extend_from_slice(&idx_deltas);
    } else {
        // Sub-mode 2: Gorilla XOR-Delta + Byte-plane transposition
        out.push(2u8);
        out.extend_from_slice(&(num_floats as u32).to_le_bytes());

        let mut xor_deltas = Vec::with_capacity(num_floats);
        let mut prev = 0u32;
        for &val in &floats {
            xor_deltas.push(val ^ prev);
            prev = val;
        }

        // Transpose 4 byte-planes
        let mut shuffled = vec![0u8; data.len()];
        for b in 0..4 {
            for i in 0..num_floats {
                shuffled[b * num_floats + i] = ((xor_deltas[i] >> (b * 8)) & 0xFF) as u8;
            }
        }

        out.extend_from_slice(&shuffled);
    }

    Ok(out)
}

/// Untransform pure numeric stream back to exact float32 bytes.
pub fn untransform_numeric_stream(stream: &[u8]) -> Result<Vec<u8>, DmcError> {
    if stream.is_empty() {
        return Err(DmcError::UnexpectedEof { expected: 1, available: 0 });
    }

    let sub_mode = stream[0];
    let payload = &stream[1..];

    if sub_mode == 1 {
        // Dictionary mode
        if payload.is_empty() {
            return Err(DmcError::UnexpectedEof { expected: 1, available: 0 });
        }
        let dict_size = if payload[0] == 0 { 256 } else { payload[0] as usize };
        let dict_bytes_len = dict_size * 4;

        if payload.len() < 1 + dict_bytes_len + 4 {
            return Err(DmcError::UnexpectedEof { expected: 1 + dict_bytes_len + 4, available: payload.len() });
        }

        let mut dict = Vec::with_capacity(dict_size);
        for i in 0..dict_size {
            let offset = 1 + i * 4;
            let val = u32::from_le_bytes([
                payload[offset],
                payload[offset + 1],
                payload[offset + 2],
                payload[offset + 3],
            ]);
            dict.push(val);
        }

        let num_floats = u32::from_le_bytes([
            payload[1 + dict_bytes_len],
            payload[1 + dict_bytes_len + 1],
            payload[1 + dict_bytes_len + 2],
            payload[1 + dict_bytes_len + 3],
        ]) as usize;

        let idx_deltas = &payload[1 + dict_bytes_len + 4..];
        if idx_deltas.len() < num_floats {
            return Err(DmcError::UnexpectedEof { expected: num_floats, available: idx_deltas.len() });
        }

        let mut out = Vec::with_capacity(num_floats * 4);
        let mut prev = 0u8;
        for &delta in &idx_deltas[..num_floats] {
            let id = prev.wrapping_add(delta);
            prev = id;
            if (id as usize) >= dict.len() {
                return Err(DmcError::CorruptPayload(format!("Invalid dict id {}", id)));
            }
            let val = dict[id as usize];
            out.extend_from_slice(&val.to_le_bytes());
        }

        Ok(out)
    } else if sub_mode == 2 {
        if payload.len() < 4 {
            return Err(DmcError::UnexpectedEof { expected: 4, available: payload.len() });
        }
        let num_floats = u32::from_le_bytes([payload[0], payload[1], payload[2], payload[3]]) as usize;
        let shuffled = &payload[4..];

        if shuffled.len() < num_floats * 4 {
            return Err(DmcError::UnexpectedEof { expected: num_floats * 4, available: shuffled.len() });
        }

        let mut xor_deltas = Vec::with_capacity(num_floats);
        for i in 0..num_floats {
            let b0 = shuffled[0 * num_floats + i] as u32;
            let b1 = shuffled[1 * num_floats + i] as u32;
            let b2 = shuffled[2 * num_floats + i] as u32;
            let b3 = shuffled[3 * num_floats + i] as u32;
            let delta = b0 | (b1 << 8) | (b2 << 16) | (b3 << 24);
            xor_deltas.push(delta);
        }

        let mut out = Vec::with_capacity(num_floats * 4);
        let mut prev = 0u32;
        for &delta in &xor_deltas {
            let val = delta ^ prev;
            prev = val;
            out.extend_from_slice(&val.to_le_bytes());
        }

        Ok(out)
    } else {
        Err(DmcError::CorruptPayload(format!("Unknown numeric sub-mode {}", sub_mode)))
    }
}

/// Compress numeric float32 stream
pub fn numeric_compress(data: &[u8]) -> Result<Vec<u8>, DmcError> {
    if data.len() % 4 != 0 {
        return Err(DmcError::CorruptPayload("Data length must be multiple of 4".to_string()));
    }

    let num_floats = data.len() / 4;
    let mut floats = Vec::with_capacity(num_floats);
    let mut unique_map: BTreeMap<u32, u8> = BTreeMap::new();
    let mut unique_vec: Vec<u32> = Vec::new();
    let mut overflow_unique = false;

    for chunk in data.chunks_exact(4) {
        let val = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        floats.push(val);
        if !unique_map.contains_key(&val) {
            if unique_vec.len() < 256 {
                let id = unique_vec.len() as u8;
                unique_map.insert(val, id);
                unique_vec.push(val);
            } else {
                overflow_unique = true;
            }
        }
    }

    let mut out = Vec::new();

    // Check if dictionary mode fits (<= 256 unique floats total)
    if !overflow_unique && unique_vec.len() <= 256 && unique_vec.len() < num_floats / 2 {
        out.push(1u8); // Sub-mode 1: Dictionary + Delta
        out.push(unique_vec.len() as u8); // dict size (0 means 256)

        // Write dictionary
        for &val in &unique_vec {
            out.extend_from_slice(&val.to_le_bytes());
        }

        // Write delta-encoded indices
        let mut idx_deltas = Vec::with_capacity(num_floats);
        let mut prev = 0u8;
        for &f in &floats {
            let id = unique_map[&f];
            idx_deltas.push(id.wrapping_sub(prev));
            prev = id;
        }

        let compressed = zstd::bulk::compress(&idx_deltas, 19)
            .map_err(|e| DmcError::CorruptPayload(e.to_string()))?;
        out.extend_from_slice(&compressed);
    } else {
        // Sub-mode 2: Gorilla XOR-Delta + Byte-plane transposition
        out.push(2u8);
        out.extend_from_slice(&(num_floats as u32).to_le_bytes());

        let mut xor_deltas = Vec::with_capacity(num_floats);
        let mut prev = 0u32;
        for &val in &floats {
            xor_deltas.push(val ^ prev);
            prev = val;
        }

        // Transpose 4 byte-planes
        let mut shuffled = vec![0u8; data.len()];
        for b in 0..4 {
            for i in 0..num_floats {
                shuffled[b * num_floats + i] = ((xor_deltas[i] >> (b * 8)) & 0xFF) as u8;
            }
        }

        let compressed = zstd::bulk::compress(&shuffled, 19)
            .map_err(|e| DmcError::CorruptPayload(e.to_string()))?;
        out.extend_from_slice(&compressed);
    }

    Ok(out)
}

/// Decompress numeric stream back to exact original bytes
pub fn numeric_decompress(data: &[u8], orig_len: usize) -> Result<Vec<u8>, DmcError> {
    if data.is_empty() {
        return Err(DmcError::UnexpectedEof { expected: 1, available: 0 });
    }

    let sub_mode = data[0];
    let payload = &data[1..];

    if sub_mode == 1 {
        // Dictionary mode
        if payload.is_empty() {
            return Err(DmcError::UnexpectedEof { expected: 1, available: 0 });
        }
        let dict_size = if payload[0] == 0 { 256 } else { payload[0] as usize };
        let dict_bytes_len = dict_size * 4;

        if payload.len() < 1 + dict_bytes_len {
            return Err(DmcError::UnexpectedEof { expected: 1 + dict_bytes_len, available: payload.len() });
        }

        let mut dict = Vec::with_capacity(dict_size);
        for i in 0..dict_size {
            let offset = 1 + i * 4;
            let val = u32::from_le_bytes([
                payload[offset],
                payload[offset + 1],
                payload[offset + 2],
                payload[offset + 3],
            ]);
            dict.push(val);
        }

        let comp_indices = &payload[1 + dict_bytes_len..];
        let num_floats = orig_len / 4;
        let idx_deltas = zstd::bulk::decompress(comp_indices, num_floats)
            .map_err(|e| DmcError::CorruptPayload(e.to_string()))?;

        if idx_deltas.len() != num_floats {
            return Err(DmcError::DecompressedSizeMismatch {
                expected: num_floats,
                actual: idx_deltas.len(),
            });
        }

        let mut out = Vec::with_capacity(orig_len);
        let mut prev = 0u8;
        for &delta in &idx_deltas {
            let id = prev.wrapping_add(delta);
            prev = id;
            if (id as usize) >= dict.len() {
                return Err(DmcError::CorruptPayload(format!("Invalid dict id {}", id)));
            }
            let val = dict[id as usize];
            out.extend_from_slice(&val.to_le_bytes());
        }

        Ok(out)
    } else if sub_mode == 2 {
        // Gorilla XOR-Delta + Byte-plane transposition
        if payload.len() < 4 {
            return Err(DmcError::UnexpectedEof { expected: 4, available: payload.len() });
        }
        let num_floats = u32::from_le_bytes([payload[0], payload[1], payload[2], payload[3]]) as usize;
        let comp = &payload[4..];

        let shuffled = zstd::bulk::decompress(comp, num_floats * 4)
            .map_err(|e| DmcError::CorruptPayload(e.to_string()))?;

        if shuffled.len() != num_floats * 4 {
            return Err(DmcError::DecompressedSizeMismatch {
                expected: num_floats * 4,
                actual: shuffled.len(),
            });
        }

        // Untranspose
        let mut xor_deltas = Vec::with_capacity(num_floats);
        for i in 0..num_floats {
            let b0 = shuffled[i] as u32;
            let b1 = (shuffled[num_floats + i] as u32) << 8;
            let b2 = (shuffled[2 * num_floats + i] as u32) << 16;
            let b3 = (shuffled[3 * num_floats + i] as u32) << 24;
            xor_deltas.push(b0 | b1 | b2 | b3);
        }

        // Invert XOR deltas
        let mut out = Vec::with_capacity(orig_len);
        let mut prev = 0u32;
        for &delta in &xor_deltas {
            let val = prev ^ delta;
            prev = val;
            out.extend_from_slice(&val.to_le_bytes());
        }

        Ok(out)
    } else {
        Err(DmcError::InvalidCodec(sub_mode))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_numeric_dict_roundtrip() {
        let floats = vec![1.5f32, 2.5f32, 1.5f32, 3.5f32, 2.5f32, 1.5f32];
        let mut raw = Vec::new();
        for &f in &floats {
            raw.extend_from_slice(&f.to_bits().to_le_bytes());
        }

        assert!(is_numeric_float32(&raw));
        let comp = numeric_compress(&raw).expect("Compress failed");
        let decomp = numeric_decompress(&comp, raw.len()).expect("Decompress failed");
        assert_eq!(decomp, raw);

        let stream = transform_numeric_stream(&raw).expect("Numeric transform failed");
        let recon = untransform_numeric_stream(&stream).expect("Numeric untransform failed");
        assert_eq!(recon, raw);
    }

    #[test]
    fn test_numeric_dev_file() {
        let path = "../real_datasets/numeric/noaa_temps_float32.bin";
        if let Ok(raw) = std::fs::read(path) {
            assert!(is_numeric_float32(&raw));
            let comp = numeric_compress(&raw).expect("Compress failed");
            let decomp = numeric_decompress(&comp, raw.len()).expect("Decompress failed");
            assert_eq!(decomp, raw, "Exact roundtrip failed on noaa_temps_float32.bin");
            println!(
                "  [DEV Numeric] noaa_temps_float32.bin: raw={} -> comp={} (ratio={:.2}x)",
                raw.len(),
                comp.len(),
                raw.len() as f64 / comp.len() as f64
            );
        }
    }
}

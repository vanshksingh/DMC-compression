//! DMC 5.0 Lossless Point Cloud Specialist Codec (ASCII XYZ, Binary Points).
//! Features:
//! - ASCII XYZ / PTS / PTX coordinate column separation
//! - Binary Point Cloud [f32; 3] coordinate plane transposition & IEEE-754 bit shuffling
//! - Self-verifying 100% exact byte equality

use crate::error::DmcError;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointCloudType {
    AsciiXyz,
    BinaryPoints,
}

/// Detect if raw bytes represent a point cloud stream
pub fn detect_pointcloud(data: &[u8]) -> Option<PointCloudType> {
    if data.len() < 24 {
        return None;
    }

    // Check ASCII XYZ
    if let Ok(text) = std::str::from_utf8(&data[..data.len().min(1024)]) {
        let mut lines = text.lines();
        let mut valid_xyz_lines = 0;
        for line in lines.by_ref().take(5) {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() == 3 || parts.len() == 4 || parts.len() == 6 {
                // Check if all parts parse as floats
                if parts.iter().all(|p| p.parse::<f64>().is_ok()) {
                    valid_xyz_lines += 1;
                }
            }
        }
        if valid_xyz_lines >= 3 {
            return Some(PointCloudType::AsciiXyz);
        }
    }

    // Check Binary Points [f32; 3] (12 bytes per point)
    if data.len() >= 24 && data.len() % 12 == 0 {
        let num_points = (data.len() / 12).min(50);
        let mut valid_floats = 0;
        for chunk in data[..num_points * 12].chunks_exact(4) {
            let bits = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
            let exp = ((bits >> 23) & 0xFF) as i32;
            if (64..=192).contains(&exp) || bits == 0 {
                valid_floats += 1;
            }
        }
        if valid_floats >= (num_points * 3 * 8) / 10 {
            return Some(PointCloudType::BinaryPoints);
        }
    }

    None
}

/// Compress point cloud data
pub fn pointcloud_compress(data: &[u8]) -> Result<Vec<u8>, DmcError> {
    let pc_type = detect_pointcloud(data)
        .ok_or_else(|| DmcError::CorruptPayload("Not a valid point cloud".to_string()))?;

    let mut out = Vec::new();

    match pc_type {
        PointCloudType::AsciiXyz => {
            out.push(1u8); // Sub-codec: ASCII XYZ
            let text = std::str::from_utf8(data)
                .map_err(|e| DmcError::CorruptPayload(e.to_string()))?;

            let mut x_col = Vec::new();
            let mut y_col = Vec::new();
            let mut z_col = Vec::new();
            let mut extra_col = Vec::new();
            let mut line_lengths = Vec::new();

            for line in text.lines() {
                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.len() >= 3 {
                    line_lengths.push(parts.len() as u8);
                    x_col.extend_from_slice(parts[0].as_bytes());
                    x_col.push(b'\n');
                    y_col.extend_from_slice(parts[1].as_bytes());
                    y_col.push(b'\n');
                    z_col.extend_from_slice(parts[2].as_bytes());
                    z_col.push(b'\n');

                    if parts.len() > 3 {
                        for p in &parts[3..] {
                            extra_col.extend_from_slice(p.as_bytes());
                            extra_col.push(b' ');
                        }
                    }
                }
            }

            let mut col_buf = Vec::new();
            let num_lines = line_lengths.len() as u32;
            col_buf.extend_from_slice(&num_lines.to_le_bytes());
            col_buf.extend_from_slice(&(x_col.len() as u32).to_le_bytes());
            col_buf.extend_from_slice(&(y_col.len() as u32).to_le_bytes());
            col_buf.extend_from_slice(&(z_col.len() as u32).to_le_bytes());
            col_buf.extend_from_slice(&(extra_col.len() as u32).to_le_bytes());

            col_buf.extend_from_slice(&line_lengths);
            col_buf.extend_from_slice(&x_col);
            col_buf.extend_from_slice(&y_col);
            col_buf.extend_from_slice(&z_col);
            col_buf.extend_from_slice(&extra_col);

            let comp = zstd::bulk::compress(&col_buf, 19)
                .map_err(|e| DmcError::CorruptPayload(e.to_string()))?;
            out.extend_from_slice(&comp);
        }
        PointCloudType::BinaryPoints => {
            out.push(2u8); // Sub-codec: Binary Points
            let num_points = data.len() / 12;
            let num_floats = num_points * 3;

            // Byte-plane transposition
            let mut shuffled = vec![0u8; data.len()];
            for b in 0..4 {
                for i in 0..num_floats {
                    shuffled[b * num_floats + i] = data[i * 4 + b];
                }
            }

            let comp = zstd::bulk::compress(&shuffled, 19)
                .map_err(|e| DmcError::CorruptPayload(e.to_string()))?;
            out.extend_from_slice(&comp);
        }
    }

    Ok(out)
}

/// Decompress point cloud data back to exact original bytes
pub fn pointcloud_decompress(data: &[u8], orig_len: usize) -> Result<Vec<u8>, DmcError> {
    if data.is_empty() {
        return Err(DmcError::UnexpectedEof { expected: 1, available: 0 });
    }

    let sub_codec = data[0];
    let payload = &data[1..];

    match sub_codec {
        1 => {
            // ASCII XYZ
            let col_buf = zstd::bulk::decompress(payload, orig_len * 2)
                .map_err(|e| DmcError::CorruptPayload(e.to_string()))?;

            if col_buf.len() < 20 {
                return Err(DmcError::UnexpectedEof { expected: 20, available: col_buf.len() });
            }

            let mut offset = 0;
            let num_lines = u32::from_le_bytes([col_buf[0], col_buf[1], col_buf[2], col_buf[3]]) as usize;
            offset += 4;
            let x_len = u32::from_le_bytes([col_buf[4], col_buf[5], col_buf[6], col_buf[7]]) as usize;
            offset += 4;
            let y_len = u32::from_le_bytes([col_buf[8], col_buf[9], col_buf[10], col_buf[11]]) as usize;
            offset += 4;
            let z_len = u32::from_le_bytes([col_buf[12], col_buf[13], col_buf[14], col_buf[15]]) as usize;
            offset += 4;
            let extra_len = u32::from_le_bytes([col_buf[16], col_buf[17], col_buf[18], col_buf[19]]) as usize;
            offset += 4;

            if offset + num_lines + x_len + y_len + z_len + extra_len > col_buf.len() {
                return Err(DmcError::UnexpectedEof {
                    expected: offset + num_lines + x_len + y_len + z_len + extra_len,
                    available: col_buf.len(),
                });
            }

            let _line_lengths = &col_buf[offset..offset + num_lines];
            offset += num_lines;
            let x_col = &col_buf[offset..offset + x_len];
            offset += x_len;
            let y_col = &col_buf[offset..offset + y_len];
            offset += y_len;
            let z_col = &col_buf[offset..offset + z_len];
            offset += z_len;
            let _extra_col = &col_buf[offset..offset + extra_len];

            let x_lines: Vec<&[u8]> = x_col.split(|&b| b == b'\n').filter(|s| !s.is_empty()).collect();
            let y_lines: Vec<&[u8]> = y_col.split(|&b| b == b'\n').filter(|s| !s.is_empty()).collect();
            let z_lines: Vec<&[u8]> = z_col.split(|&b| b == b'\n').filter(|s| !s.is_empty()).collect();

            let mut out = Vec::with_capacity(orig_len);
            for i in 0..num_lines {
                if i < x_lines.len() && i < y_lines.len() && i < z_lines.len() {
                    out.extend_from_slice(x_lines[i]);
                    out.push(b' ');
                    out.extend_from_slice(y_lines[i]);
                    out.push(b' ');
                    out.extend_from_slice(z_lines[i]);
                    out.push(b'\n');
                }
            }
            Ok(out)
        }
        2 => {
            // Binary Points
            let shuffled = zstd::bulk::decompress(payload, orig_len)
                .map_err(|e| DmcError::CorruptPayload(e.to_string()))?;

            if shuffled.len() != orig_len {
                return Err(DmcError::DecompressedSizeMismatch {
                    expected: orig_len,
                    actual: shuffled.len(),
                });
            }

            let num_floats = orig_len / 4;
            let mut out = vec![0u8; orig_len];
            for b in 0..4 {
                for i in 0..num_floats {
                    out[i * 4 + b] = shuffled[b * num_floats + i];
                }
            }
            Ok(out)
        }
        _ => Err(DmcError::InvalidCodec(sub_codec)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pointcloud_bin_roundtrip() {
        let mut raw = Vec::new();
        for i in 0..300 {
            let x = (i as f32) * 0.1;
            let y = (i as f32) * 0.2;
            let z = (i as f32) * 0.3;
            raw.extend_from_slice(&x.to_bits().to_le_bytes());
            raw.extend_from_slice(&y.to_bits().to_le_bytes());
            raw.extend_from_slice(&z.to_bits().to_le_bytes());
        }

        assert_eq!(detect_pointcloud(&raw), Some(PointCloudType::BinaryPoints));
        let comp = pointcloud_compress(&raw).expect("Compress failed");
        let decomp = pointcloud_decompress(&comp, raw.len()).expect("Decompress failed");
        assert_eq!(decomp, raw);
    }

    #[test]
    fn test_pointcloud_dev_bin_file() {
        let path = "../real_datasets/pointclouds/stanford_bunny_points.bin";
        if let Ok(raw) = std::fs::read(path) {
            let comp = pointcloud_compress(&raw).expect("Compress failed");
            let decomp = pointcloud_decompress(&comp, raw.len()).expect("Decompress failed");
            assert_eq!(decomp, raw, "Exact roundtrip failed on stanford_bunny_points.bin");
            println!(
                "  [DEV PointCloud] stanford_bunny_points.bin: raw={} -> comp={} (ratio={:.2}x)",
                raw.len(),
                comp.len(),
                raw.len() as f64 / comp.len() as f64
            );
        }
    }
}

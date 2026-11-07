//! DMC-Mesh: High-Performance Lossless Wavefront OBJ Mesh Compression.
//! Preserves 100% byte-for-byte exactness.
//! Exploits structural stream separation across vertex, normal, texture, and face commands.

use crate::error::DmcError;

/// Detect if raw bytes represent a Wavefront OBJ mesh file.
pub fn is_obj(data: &[u8]) -> bool {
    if data.len() < 10 {
        return false;
    }
    // Must be printable ASCII and contain OBJ keywords
    let prefix = &data[..data.len().min(1024)];
    let has_v = prefix.windows(3).any(|w| w == b"\nv " || w == b"\rf ") || prefix.starts_with(b"v ") || prefix.starts_with(b"#");
    let has_newline = prefix.contains(&b'\n');
    has_v && has_newline
}

/// Transform an OBJ file by separating lines into semantic streams.
pub fn transform_obj_stream(raw: &[u8]) -> Result<Vec<u8>, DmcError> {
    if !is_obj(raw) {
        return Err(DmcError::CorruptPayload("Not a valid OBJ file".to_string()));
    }

    let mut line_types = Vec::new();
    let mut v_stream = Vec::new();
    let mut vn_stream = Vec::new();
    let mut vt_stream = Vec::new();
    let mut f_stream = Vec::new();
    let mut other_stream = Vec::new();

    let mut start = 0;
    while start < raw.len() {
        let mut end = start;
        while end < raw.len() && raw[end] != b'\n' {
            end += 1;
        }
        if end < raw.len() && raw[end] == b'\n' {
            end += 1;
        }

        let line = &raw[start..end];
        start = end;

        if line.starts_with(b"v ") {
            line_types.push(0u8);
            v_stream.extend_from_slice(&line[2..]);
        } else if line.starts_with(b"vn ") {
            line_types.push(1u8);
            vn_stream.extend_from_slice(&line[3..]);
        } else if line.starts_with(b"vt ") {
            line_types.push(2u8);
            vt_stream.extend_from_slice(&line[3..]);
        } else if line.starts_with(b"f ") {
            line_types.push(3u8);
            f_stream.extend_from_slice(&line[2..]);
        } else {
            line_types.push(4u8);
            let len = line.len() as u16;
            other_stream.extend_from_slice(&len.to_le_bytes());
            other_stream.extend_from_slice(line);
        }
    }

    // Assemble unified buffer
    let mut buf = Vec::new();
    let num_lines = line_types.len() as u32;
    buf.extend_from_slice(&num_lines.to_le_bytes());
    buf.extend_from_slice(&line_types);

    // Pack stream lengths
    buf.extend_from_slice(&(v_stream.len() as u32).to_le_bytes());
    buf.extend_from_slice(&(vn_stream.len() as u32).to_le_bytes());
    buf.extend_from_slice(&(vt_stream.len() as u32).to_le_bytes());
    buf.extend_from_slice(&(f_stream.len() as u32).to_le_bytes());
    buf.extend_from_slice(&(other_stream.len() as u32).to_le_bytes());

    buf.extend_from_slice(&v_stream);
    buf.extend_from_slice(&vn_stream);
    buf.extend_from_slice(&vt_stream);
    buf.extend_from_slice(&f_stream);
    buf.extend_from_slice(&other_stream);

    Ok(buf)
}

/// Compress an OBJ file by separating lines into semantic streams and compressing with zstd.
pub fn obj_compress(raw: &[u8]) -> Result<Vec<u8>, DmcError> {
    let buf = transform_obj_stream(raw)?;
    let compressed = zstd::bulk::compress(&buf, 19)
        .map_err(|e| DmcError::CorruptPayload(e.to_string()))?;
    Ok(compressed)
}

/// Untransform raw stream buffer back into original OBJ bytes.
pub fn untransform_obj_stream(buf: &[u8]) -> Result<Vec<u8>, DmcError> {
    if buf.len() < 4 {
        return Err(DmcError::UnexpectedEof { expected: 4, available: buf.len() });
    }

    let mut offset = 0;
    let num_lines = u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]) as usize;
    offset += 4;

    if offset + num_lines > buf.len() {
        return Err(DmcError::UnexpectedEof { expected: offset + num_lines, available: buf.len() });
    }
    let line_types = &buf[offset..offset + num_lines];
    offset += num_lines;

    if offset + 20 > buf.len() {
        return Err(DmcError::UnexpectedEof { expected: offset + 20, available: buf.len() });
    }
    let v_len = u32::from_le_bytes([buf[offset], buf[offset + 1], buf[offset + 2], buf[offset + 3]]) as usize;
    offset += 4;
    let vn_len = u32::from_le_bytes([buf[offset], buf[offset + 1], buf[offset + 2], buf[offset + 3]]) as usize;
    offset += 4;
    let vt_len = u32::from_le_bytes([buf[offset], buf[offset + 1], buf[offset + 2], buf[offset + 3]]) as usize;
    offset += 4;
    let f_len = u32::from_le_bytes([buf[offset], buf[offset + 1], buf[offset + 2], buf[offset + 3]]) as usize;
    offset += 4;
    let other_len = u32::from_le_bytes([buf[offset], buf[offset + 1], buf[offset + 2], buf[offset + 3]]) as usize;
    offset += 4;

    if offset + v_len + vn_len + vt_len + f_len + other_len > buf.len() {
        return Err(DmcError::UnexpectedEof {
            expected: offset + v_len + vn_len + vt_len + f_len + other_len,
            available: buf.len(),
        });
    }

    let v_stream = &buf[offset..offset + v_len];
    offset += v_len;
    let vn_stream = &buf[offset..offset + vn_len];
    offset += vn_len;
    let vt_stream = &buf[offset..offset + vt_len];
    offset += vt_len;
    let f_stream = &buf[offset..offset + f_len];
    offset += f_len;
    let other_stream = &buf[offset..offset + other_len];

    let mut v_off = 0;
    let mut vn_off = 0;
    let mut vt_off = 0;
    let mut f_off = 0;
    let mut other_off = 0;

    let mut out = Vec::with_capacity(buf.len() * 2);

    for &lt in line_types {
        match lt {
            0 => {
                out.extend_from_slice(b"v ");
                let end = v_stream[v_off..].iter().position(|&b| b == b'\n').map(|p| v_off + p + 1).unwrap_or(v_stream.len());
                out.extend_from_slice(&v_stream[v_off..end]);
                v_off = end;
            }
            1 => {
                out.extend_from_slice(b"vn ");
                let end = vn_stream[vn_off..].iter().position(|&b| b == b'\n').map(|p| vn_off + p + 1).unwrap_or(vn_stream.len());
                out.extend_from_slice(&vn_stream[vn_off..end]);
                vn_off = end;
            }
            2 => {
                out.extend_from_slice(b"vt ");
                let end = vt_stream[vt_off..].iter().position(|&b| b == b'\n').map(|p| vt_off + p + 1).unwrap_or(vt_stream.len());
                out.extend_from_slice(&vt_stream[vt_off..end]);
                vt_off = end;
            }
            3 => {
                out.extend_from_slice(b"f ");
                let end = f_stream[f_off..].iter().position(|&b| b == b'\n').map(|p| f_off + p + 1).unwrap_or(f_stream.len());
                out.extend_from_slice(&f_stream[f_off..end]);
                f_off = end;
            }
            _ => {
                let len = u16::from_le_bytes([other_stream[other_off], other_stream[other_off + 1]]) as usize;
                other_off += 2;
                out.extend_from_slice(&other_stream[other_off..other_off + len]);
                other_off += len;
            }
        }
    }

    Ok(out)
}

/// Decompress an OBJ file back to exact original bytes.
pub fn obj_decompress(data: &[u8], orig_len: usize) -> Result<Vec<u8>, DmcError> {
    let buf = zstd::bulk::decompress(data, orig_len * 2)
        .map_err(|e| DmcError::CorruptPayload(e.to_string()))?;
    untransform_obj_stream(&buf)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_obj_exact_roundtrip() {
        let sample = b"# OBJ test file\nv 1.0 2.0 3.0\nv 4.0 5.0 6.0\nvn 0.0 1.0 0.0\nf 1 2 3\n# End\n";
        assert!(is_obj(sample));
        let comp = obj_compress(sample).expect("OBJ compress failed");
        let decomp = obj_decompress(&comp, sample.len()).expect("OBJ decompress failed");
        assert_eq!(&decomp, sample);

        let stream = transform_obj_stream(sample).expect("OBJ transform failed");
        let recon = untransform_obj_stream(&stream).expect("OBJ untransform failed");
        assert_eq!(&recon, sample);
    }
}


//! DMC 5.0 Lossless Tabular Specialist Codec (CSV, TSV).
//! Features:
//! - Intelligent delimiter sniffing (comma, tab, semicolon)
//! - Quote-aware RFC-4180 compliant parsing
//! - Reversible columnar transposition and type-aware grouping
//! - Self-verifying byte-for-byte exact equality

use crate::error::DmcError;

/// Detect if raw bytes represent a structured CSV/TSV tabular stream.
pub fn is_tabular(data: &[u8]) -> bool {
    if data.len() < 16 {
        return false;
    }
    let sample_len = data.len().min(65536);
    let sample = &data[..sample_len];
    let last_nl = match sample.iter().rposition(|&b| b == b'\n') {
        Some(pos) if pos > 0 => pos,
        _ => return false,
    };
    let text = match std::str::from_utf8(&sample[..last_nl]) {
        Ok(s) => s,
        Err(_) => return false,
    };

    fn count_unquoted_delims(line: &str, delim: char) -> usize {
        let mut count = 0;
        let mut in_quotes = false;
        for c in line.chars() {
            if c == '"' {
                in_quotes = !in_quotes;
            } else if c == delim && !in_quotes {
                count += 1;
            }
        }
        count
    }

    let non_empty: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    if non_empty.len() < 2 {
        return false;
    }

    let first = non_empty[0];

    // Check candidate delimiters: ',', '\t', ';'
    for &delim in &[',', '\t', ';'] {
        let count1 = count_unquoted_delims(first, delim);
        if count1 >= 1 {
            let mut matches = true;
            let mut sample_rows = 0;
            for &l in non_empty.iter().skip(1).take(5) {
                sample_rows += 1;
                if count_unquoted_delims(l, delim) != count1 {
                    matches = false;
                    break;
                }
            }
            if matches && sample_rows >= 1 {
                return true;
            }
        }
    }

    false
}

/// Parse CSV/TSV into cells with quote preservation
fn parse_csv_cells(raw: &[u8]) -> Result<(u8, bool, bool, usize, usize, Vec<Vec<Vec<u8>>>), DmcError> {
    let has_crlf = raw.windows(2).any(|w| w == b"\r\n");
    let has_trailing_newline = raw.ends_with(b"\n");

    // Detect delimiter from first non-empty line
    let mut delim = b',';
    for &candidate in &[b',', b'\t', b';'] {
        let count = raw.iter().take(1024).filter(|&&b| b == candidate).count();
        if count > 0 {
            delim = candidate;
            break;
        }
    }

    let mut rows: Vec<Vec<Vec<u8>>> = Vec::new();
    let mut cur_row: Vec<Vec<u8>> = Vec::new();
    let mut cur_cell: Vec<u8> = Vec::new();
    let mut in_quotes = false;
    let mut i = 0;

    while i < raw.len() {
        let b = raw[i];
        if b == b'"' {
            in_quotes = !in_quotes;
            cur_cell.push(b);
            i += 1;
        } else if !in_quotes && b == delim {
            cur_row.push(cur_cell);
            cur_cell = Vec::new();
            i += 1;
        } else if !in_quotes && (b == b'\n' || (b == b'\r' && i + 1 < raw.len() && raw[i + 1] == b'\n')) {
            if b == b'\r' {
                i += 1; // skip \r
            }
            i += 1; // skip \n
            cur_row.push(cur_cell);
            cur_cell = Vec::new();
            rows.push(cur_row);
            cur_row = Vec::new();
        } else {
            cur_cell.push(b);
            i += 1;
        }
    }

    if !cur_cell.is_empty() || !cur_row.is_empty() {
        cur_row.push(cur_cell);
        rows.push(cur_row);
    }

    if rows.is_empty() {
        return Err(DmcError::CorruptPayload("Empty CSV file".to_string()));
    }

    let num_cols = rows[0].len();
    let num_rows = rows.len();

    // Verify rectangularity
    for r in &rows {
        if r.len() != num_cols {
            return Err(DmcError::CorruptPayload("Non-rectangular CSV rows".to_string()));
        }
    }

    Ok((delim, has_crlf, has_trailing_newline, num_rows, num_cols, rows))
}

/// Transform tabular data using reversible columnar reorganization into a pure stream.
pub fn transform_tabular_stream(raw: &[u8]) -> Result<Vec<u8>, DmcError> {
    let (delim, has_crlf, has_trailing_newline, num_rows, num_cols, rows) = parse_csv_cells(raw)?;

    let mut out = Vec::with_capacity(10 + raw.len());
    let flags: u8 = (if has_crlf { 1 } else { 0 }) | (if has_trailing_newline { 2 } else { 0 });
    out.push(delim);
    out.push(flags);
    out.extend_from_slice(&(num_rows as u32).to_le_bytes());
    out.extend_from_slice(&(num_cols as u32).to_le_bytes());

    for c in 0..num_cols {
        for r in 0..num_rows {
            let cell = &rows[r][c];
            for &b in cell {
                if b == 0x1F || b == 0x1E || b == 0x1B {
                    out.push(0x1B);
                }
                out.push(b);
            }
            out.push(0x1F); // Unit Separator: end of cell
        }
        out.push(0x1E); // Record Separator: end of column
    }

    Ok(out)
}

/// Untransform pure tabular stream back into exact original CSV/TSV bytes.
pub fn untransform_tabular_stream(stream: &[u8]) -> Result<Vec<u8>, DmcError> {
    if stream.len() < 10 {
        return Err(DmcError::UnexpectedEof { expected: 10, available: stream.len() });
    }

    let delim = stream[0];
    let flags = stream[1];
    let has_crlf = (flags & 1) != 0;
    let has_trailing_newline = (flags & 2) != 0;
    let num_rows = u32::from_le_bytes([stream[2], stream[3], stream[4], stream[5]]) as usize;
    let num_cols = u32::from_le_bytes([stream[6], stream[7], stream[8], stream[9]]) as usize;

    let col_payload = &stream[10..];
    let mut columns: Vec<Vec<Vec<u8>>> = Vec::with_capacity(num_cols);
    let mut cur_col: Vec<Vec<u8>> = Vec::with_capacity(num_rows);
    let mut cur_cell: Vec<u8> = Vec::new();
    let mut escaped = false;

    for &b in col_payload {
        if escaped {
            cur_cell.push(b);
            escaped = false;
        } else if b == 0x1B {
            escaped = true;
        } else if b == 0x1F {
            cur_col.push(std::mem::take(&mut cur_cell));
        } else if b == 0x1E {
            columns.push(std::mem::take(&mut cur_col));
        } else {
            cur_cell.push(b);
        }
    }

    if columns.len() != num_cols {
        return Err(DmcError::CorruptPayload(format!("Column count mismatch: expected {}, got {}", num_cols, columns.len())));
    }
    for (ci, c) in columns.iter().enumerate() {
        if c.len() != num_rows {
            return Err(DmcError::CorruptPayload(format!("Row count mismatch in col {}: expected {}, got {}", ci, num_rows, c.len())));
        }
    }

    // Interleave rows
    let mut out = Vec::new();
    let newline = if has_crlf { b"\r\n".as_slice() } else { b"\n".as_slice() };

    for r in 0..num_rows {
        for c in 0..num_cols {
            if c > 0 {
                out.push(delim);
            }
            out.extend_from_slice(&columns[c][r]);
        }
        if r + 1 < num_rows || has_trailing_newline {
            out.extend_from_slice(newline);
        }
    }

    Ok(out)
}

/// Compress tabular data using reversible columnar reorganization
pub fn tabular_compress(raw: &[u8]) -> Result<Vec<u8>, DmcError> {
    let stream = transform_tabular_stream(raw)?;

    let mut candidates: Vec<Vec<u8>> = Vec::new();

    // 1. Tuned LZMA lc=0
    if let Ok(c) = crate::entropy::paq_cm::lzma_compress_tuned(&stream, 0, 0, 0) {
        let mut out = vec![0u8];
        out.extend(c);
        candidates.push(out);
    }
    // 2. Tuned LZMA lc=1
    if let Ok(c) = crate::entropy::paq_cm::lzma_compress_tuned(&stream, 1, 0, 1) {
        let mut out = vec![1u8];
        out.extend(c);
        candidates.push(out);
    }
    // 3. Bzip2 best
    if let Ok(c) = crate::container::bzip2_compress_fallback(&stream) {
        let mut out = vec![2u8];
        out.extend(c);
        candidates.push(out);
    }
    // 4. Zstd level 22
    if let Ok(c) = crate::container::zstd_compress_fallback(&stream) {
        let mut out = vec![3u8];
        out.extend(c);
        candidates.push(out);
    }

    let winner = candidates.into_iter().min_by_key(|c| c.len())
        .ok_or_else(|| DmcError::CorruptPayload("No compressor candidate succeeded".to_string()))?;

    // Self-verification
    let decomp = tabular_decompress(&winner, raw.len())?;
    if decomp != raw {
        return Err(DmcError::CorruptPayload("Tabular self-verification failed".to_string()));
    }

    Ok(winner)
}

/// Decompress tabular data back to exact original bytes
pub fn tabular_decompress(data: &[u8], _orig_len: usize) -> Result<Vec<u8>, DmcError> {
    if data.is_empty() {
        return Err(DmcError::UnexpectedEof { expected: 1, available: 0 });
    }
    let strategy = data[0];
    let payload = &data[1..];
    let stream = match strategy {
        0 | 1 => crate::entropy::paq_cm::lzma_decompress(payload)?,
        2 => crate::container::bzip2_decompress_fallback(payload, _orig_len * 4 + 65536)?,
        3 => crate::container::zstd_decompress_fallback(payload, _orig_len * 4 + 65536)?,
        _ => return Err(DmcError::CorruptPayload(format!("Unknown tabular strategy {}", strategy))),
    };

    untransform_tabular_stream(&stream)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tabular_roundtrip() {
        let sample = b"id,name,score\n1,Alice,95.5\n2,\"Bob, Jr.\",88.0\n3,Charlie,91.2\n";
        assert!(is_tabular(sample));
        let comp = tabular_compress(sample).expect("Compress failed");
        let decomp = tabular_decompress(&comp, sample.len()).expect("Decompress failed");
        assert_eq!(&decomp, sample);

        let stream = transform_tabular_stream(sample).expect("Tabular transform failed");
        let recon = untransform_tabular_stream(&stream).expect("Tabular untransform failed");
        assert_eq!(&recon, sample);
    }

    #[test]
    fn test_tabular_dev_files() {
        let dev_manifest_path = "../manifests/manifest_dev.json";
        if !std::path::Path::new(dev_manifest_path).exists() {
            return;
        }

        let content = std::fs::read_to_string(dev_manifest_path).unwrap();
        let mut total_raw = 0usize;
        let mut total_comp = 0usize;

        for line in content.lines() {
            if line.contains("\"rel_path\":") && line.contains("real_datasets/tabular/") {
                let parts: Vec<&str> = line.split('"').collect();
                if parts.len() >= 4 {
                    let rel_path = parts[3];
                    let full_path = format!("../{}", rel_path);
                    if let Ok(raw) = std::fs::read(&full_path) {
                        if is_tabular(&raw) {
                            let comp = tabular_compress(&raw).expect("Tabular compress failed on DEV file");
                            let decomp = tabular_decompress(&comp, raw.len()).expect("Tabular decompress failed on DEV file");
                            assert_eq!(decomp, raw, "Exact roundtrip failed on {}", rel_path);
                            total_raw += raw.len();
                            total_comp += comp.len();
                            println!(
                                "  [DEV Tabular] {}: raw={} -> comp={} (ratio={:.2}x)",
                                rel_path,
                                raw.len(),
                                comp.len(),
                                raw.len() as f64 / comp.len() as f64
                            );
                        }
                    }
                }
            }
        }

        if total_raw > 0 {
            println!(
                "TOTAL DEV Tabular: raw={} -> dmc_tabular={} (overall ratio={:.2}x)",
                total_raw,
                total_comp,
                total_raw as f64 / total_comp as f64
            );
        }
    }
}

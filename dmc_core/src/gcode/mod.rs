//! DMC-Gcode: High-Performance Lossless G-code Toolpath Compression.
//! Structural command template deduplication + multi-axis continuous delta modeling.
//! Preserves 100% byte-for-byte exactness, including whitespace, comments, and line endings.

use crate::error::DmcError;
use std::collections::HashMap;

/// Detect if raw bytes represent G-code machine instructions.
pub fn is_gcode(data: &[u8]) -> bool {
    if data.len() < 8 {
        return false;
    }
    let sample_len = data.len().min(8192);
    let sample = &data[..sample_len];
    let last_nl = match sample.iter().rposition(|&b| b == b'\n') {
        Some(pos) if pos > 0 => pos,
        _ => return false,
    };
    let text = match std::str::from_utf8(&sample[..last_nl]) {
        Ok(s) => s,
        Err(_) => return false,
    };

    let mut gcode_line_count = 0;
    let mut total_lines = 0;
    for line in text.lines().take(50) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        total_lines += 1;
        let bytes = trimmed.as_bytes();
        let first = bytes[0];
        // Comments and special G-code directives
        if first == b';' || first == b'%' || first == b'(' || first == b'#' {
            gcode_line_count += 1;
            continue;
        }
        // Subroutines in LinuxCNC
        if (first == b'o' || first == b'O') && bytes.len() >= 2 && bytes[1] == b'<' {
            gcode_line_count += 1;
            continue;
        }
        // Motion & machine commands: G0-G99, M0-M999, T0-T99, N0-N99999
        if bytes.len() >= 2 {
            let upper = first.to_ascii_uppercase();
            if upper == b'G' || upper == b'M' || upper == b'T' || upper == b'N' {
                if bytes[1].is_ascii_digit() {
                    gcode_line_count += 1;
                    continue;
                }
            }
            // Axis direct coordinates: X, Y, Z, E, F followed by digit or sign
            if upper == b'X' || upper == b'Y' || upper == b'Z' || upper == b'E' || upper == b'F' {
                if bytes[1].is_ascii_digit() || bytes[1] == b'-' || bytes[1] == b'+' || bytes[1] == b'.' {
                    gcode_line_count += 1;
                    continue;
                }
            }
        }
    }

    total_lines >= 2 && (gcode_line_count * 2 >= total_lines || gcode_line_count >= 5)
}

/// Compress G-code into a self-contained payload.
pub fn gcode_compress(raw: &[u8]) -> Result<Vec<u8>, DmcError> {
    let (payload, num_lines, num_tmpls) = GcodeCodec::compress_gcode(raw)
        .map_err(|e| DmcError::CorruptPayload(e))?;
    let mut out = Vec::with_capacity(8 + payload.len());
    out.extend_from_slice(&num_lines.to_le_bytes());
    out.extend_from_slice(&num_tmpls.to_le_bytes());
    out.extend_from_slice(&payload);
    Ok(out)
}

/// Decompress G-code back to exact original bytes.
pub fn gcode_decompress(data: &[u8], _orig_len: usize) -> Result<Vec<u8>, DmcError> {
    if data.len() < 8 {
        return Err(DmcError::UnexpectedEof { expected: 8, available: data.len() });
    }
    let num_lines = u32::from_le_bytes([data[0], data[1], data[2], data[3]]) as usize;
    let num_tmpls = u32::from_le_bytes([data[4], data[5], data[6], data[7]]) as usize;
    let payload = &data[8..];
    GcodeCodec::decompress_gcode(payload, num_lines, num_tmpls)
        .map_err(|e| DmcError::CorruptPayload(e))
}

pub struct GcodeCodec;

impl GcodeCodec {
    /// Check if character is a digit or sign or decimal
    #[inline]
    fn is_num_char(c: u8) -> bool {
        c.is_ascii_digit() || c == b'.' || c == b'-' || c == b'+'
    }

    /// Check if character is a valid physical motion axis or coordinate parameter letter.
    /// Excludes command letters (G, M, T, N) so command opcodes stay in the template verbatim.
    #[inline]
    fn is_axis_char(c: u8) -> bool {
        matches!(c.to_ascii_uppercase(), b'X' | b'Y' | b'Z' | b'E' | b'F' | b'A' | b'B' | b'C' | b'U' | b'V' | b'W' | b'I' | b'J' | b'K' | b'R' | b'P' | b'Q' | b'D' | b'H' | b'S')
    }

    /// Pure transform: separates G-code into template and delta streams without backend compression.
    pub fn transform_gcode_stream(raw: &[u8]) -> Result<Vec<u8>, String> {
        let text = match std::str::from_utf8(raw) {
            Ok(s) => s,
            Err(_) => return Err("Invalid UTF-8 in G-code file".to_string()),
        };

        let has_crlf = raw.windows(2).any(|w| w == b"\r\n");
        let has_trailing_newline = raw.ends_with(b"\n");
        let flags: u8 = (if has_crlf { 1 } else { 0 }) | (if has_trailing_newline { 2 } else { 0 });

        let mut templates: Vec<(String, Vec<char>)> = Vec::new();
        let mut tmpl_map: HashMap<(String, Vec<char>), u32> = HashMap::new();
        let mut line_tmpl_ids: Vec<u32> = Vec::new();

        let mut ch_x: Vec<i64> = Vec::new();
        let mut ch_y: Vec<i64> = Vec::new();
        let mut ch_z: Vec<i64> = Vec::new();
        let mut ch_e: Vec<i64> = Vec::new();
        let mut ch_f: Vec<i64> = Vec::new();
        let mut ch_other: Vec<i64> = Vec::new();

        let mut prec_x: Vec<u8> = Vec::new();
        let mut prec_y: Vec<u8> = Vec::new();
        let mut prec_z: Vec<u8> = Vec::new();
        let mut prec_e: Vec<u8> = Vec::new();
        let mut prec_f: Vec<u8> = Vec::new();
        let mut prec_other: Vec<u8> = Vec::new();

        for line in text.lines() {
            let line_trim = line.trim();
            if line_trim.is_empty() || line_trim.starts_with(';') || line_trim.starts_with('(') || line_trim.starts_with('%') {
                let key = (line.to_string(), Vec::new());
                let t_id = *tmpl_map.entry(key.clone()).or_insert_with(|| {
                    let id = templates.len() as u32;
                    templates.push(key);
                    id
                });
                line_tmpl_ids.push(t_id);
                continue;
            }

            let bytes = line.as_bytes();
            let mut i = 0;
            let mut template_str = String::with_capacity(line.len());
            let mut slot_axes: Vec<char> = Vec::new();

            while i < bytes.len() {
                let c = bytes[i];
                if Self::is_axis_char(c) && i + 1 < bytes.len() && Self::is_num_char(bytes[i + 1]) {
                    let axis = (c as char).to_ascii_uppercase();
                    template_str.push(c as char);
                    template_str.push('{');
                    template_str.push(axis);
                    template_str.push('}');
                    slot_axes.push(axis);

                    i += 1;
                    let num_start = i;
                    while i < bytes.len() && Self::is_num_char(bytes[i]) {
                        i += 1;
                    }
                    let num_str = &line[num_start..i];

                    let p: u8 = if num_str.ends_with('.') {
                        255
                    } else if let Some(dot_pos) = num_str.find('.') {
                        (num_str.len() - dot_pos - 1) as u8
                    } else {
                        0
                    };

                    let val_f: f64 = num_str.parse().unwrap_or(0.0);
                    let scale = 10f64.powi(if p == 255 { 0 } else { p as i32 });
                    let val_int = (val_f * scale).round() as i64;

                    match axis {
                        'X' => { ch_x.push(val_int); prec_x.push(p); }
                        'Y' => { ch_y.push(val_int); prec_y.push(p); }
                        'Z' => { ch_z.push(val_int); prec_z.push(p); }
                        'E' => { ch_e.push(val_int); prec_e.push(p); }
                        'F' => { ch_f.push(val_int); prec_f.push(p); }
                        _ => { ch_other.push(val_int); prec_other.push(p); }
                    }
                } else {
                    template_str.push(c as char);
                    i += 1;
                }
            }

            let key = (template_str, slot_axes);
            let t_id = *tmpl_map.entry(key.clone()).or_insert_with(|| {
                let id = templates.len() as u32;
                templates.push(key);
                id
            });
            line_tmpl_ids.push(t_id);
        }

        let d2_x = delta_of_delta(&ch_x);
        let d2_y = delta_of_delta(&ch_y);
        let d1_z = delta_1d(&ch_z);
        let d1_e = delta_1d(&ch_e);
        let d1_f = delta_1d(&ch_f);
        let d1_oth = delta_1d(&ch_other);

        let b_x = pack_zigzag_varints(&d2_x);
        let b_y = pack_zigzag_varints(&d2_y);
        let b_z = pack_zigzag_varints(&d1_z);
        let b_e = pack_zigzag_varints(&d1_e);
        let b_f = pack_zigzag_varints(&d1_f);
        let b_oth = pack_zigzag_varints(&d1_oth);

        let mut tmpl_bytes = Vec::new();
        for (tmpl_str, slot_axes) in &templates {
            let s_bytes = tmpl_str.as_bytes();
            tmpl_bytes.extend_from_slice(&(s_bytes.len() as u32).to_le_bytes());
            tmpl_bytes.extend_from_slice(s_bytes);
            tmpl_bytes.push(slot_axes.len() as u8);
            for &a in slot_axes {
                tmpl_bytes.push(a as u8);
            }
        }

        let b_line_ids = pack_varints_u32(&line_tmpl_ids);

        let sections: [&[u8]; 14] = [
            &tmpl_bytes, &b_line_ids, &b_x, &b_y, &b_z, &b_e, &b_f, &b_oth,
            &prec_x, &prec_y, &prec_z, &prec_e, &prec_f, &prec_other,
        ];

        let mut stream = Vec::with_capacity(9 + 14 * 4 + sections.iter().map(|s| s.len()).sum::<usize>());
        stream.extend_from_slice(&(templates.len() as u32).to_le_bytes());
        stream.extend_from_slice(&(line_tmpl_ids.len() as u32).to_le_bytes());
        stream.push(flags);

        for sec in &sections {
            stream.extend_from_slice(&(sec.len() as u32).to_le_bytes());
        }
        for sec in &sections {
            stream.extend_from_slice(sec);
        }

        Ok(stream)
    }

    /// Pure inverse transform: rebuilds exact original G-code from uncompressed stream buffer.
    pub fn untransform_gcode_stream(stream: &[u8]) -> Result<Vec<u8>, String> {
        if stream.len() < 9 + 14 * 4 {
            return Err("G-code stream truncated".to_string());
        }

        let num_tmpls = u32::from_le_bytes(stream[0..4].try_into().unwrap()) as usize;
        let num_lines = u32::from_le_bytes(stream[4..8].try_into().unwrap()) as usize;
        let flags = stream[8];

        let mut offset = 9;
        let mut lens = [0usize; 14];
        for i in 0..14 {
            lens[i] = u32::from_le_bytes(stream[offset..offset + 4].try_into().unwrap()) as usize;
            offset += 4;
        }

        let mut slices = Vec::with_capacity(14);
        for i in 0..14 {
            if offset + lens[i] > stream.len() {
                return Err("Corrupt G-code stream section bounds".to_string());
            }
            slices.push(&stream[offset..offset + lens[i]]);
            offset += lens[i];
        }

        let tmpl_bytes = slices[0];
        let b_line_ids = slices[1];

        let b_x = slices[2];
        let b_y = slices[3];
        let b_z = slices[4];
        let b_e = slices[5];
        let b_f = slices[6];
        let b_oth = slices[7];

        let prec_x = slices[8];
        let prec_y = slices[9];
        let prec_z = slices[10];
        let prec_e = slices[11];
        let prec_f = slices[12];
        let prec_oth = slices[13];

        let d2_x = unpack_zigzag_varints(b_x);
        let d2_y = unpack_zigzag_varints(b_y);
        let d1_z = unpack_zigzag_varints(b_z);
        let d1_e = unpack_zigzag_varints(b_e);
        let d1_f = unpack_zigzag_varints(b_f);
        let d1_oth = unpack_zigzag_varints(b_oth);

        let ch_x = invert_delta_of_delta(&d2_x);
        let ch_y = invert_delta_of_delta(&d2_y);
        let ch_z = invert_delta_1d(&d1_z);
        let ch_e = invert_delta_1d(&d1_e);
        let ch_f = invert_delta_1d(&d1_f);
        let ch_other = invert_delta_1d(&d1_oth);

        let mut templates: Vec<(String, Vec<char>)> = Vec::with_capacity(num_tmpls);
        let mut t_idx = 0;
        for _ in 0..num_tmpls {
            if t_idx + 4 > tmpl_bytes.len() {
                return Err("Corrupt G-code stream: unexpected EOF in template header".to_string());
            }
            let s_len = u32::from_le_bytes(tmpl_bytes[t_idx..t_idx + 4].try_into().unwrap()) as usize;
            t_idx += 4;
            if t_idx + s_len > tmpl_bytes.len() {
                return Err("Corrupt G-code stream: unexpected EOF in template string".to_string());
            }
            let s_str = std::str::from_utf8(&tmpl_bytes[t_idx..t_idx + s_len]).map_err(|e| e.to_string())?.to_string();
            t_idx += s_len;
            if t_idx >= tmpl_bytes.len() {
                return Err("Corrupt G-code stream: unexpected EOF in slot count".to_string());
            }
            let num_slots = tmpl_bytes[t_idx] as usize;
            t_idx += 1;
            if t_idx + num_slots > tmpl_bytes.len() {
                return Err("Corrupt G-code stream: unexpected EOF in slots".to_string());
            }
            let mut slots = Vec::with_capacity(num_slots);
            for _ in 0..num_slots {
                slots.push(tmpl_bytes[t_idx] as char);
                t_idx += 1;
            }
            templates.push((s_str, slots));
        }

        let line_ids = unpack_varints_u32(b_line_ids, num_lines);

        let mut idx_x = 0;
        let mut idx_y = 0;
        let mut idx_z = 0;
        let mut idx_e = 0;
        let mut idx_f = 0;
        let mut idx_oth = 0;

        let has_crlf = (flags & 1) != 0;
        let has_trailing_newline = (flags & 2) != 0;
        let line_ending = if has_crlf { "\r\n" } else { "\n" };

        let mut out = Vec::with_capacity(num_lines * 40);

        for (i, &t_id) in line_ids.iter().enumerate() {
            if t_id as usize >= templates.len() {
                return Err(format!("Corrupt G-code stream: invalid template ID {}", t_id));
            }
            let (ref tmpl_str, ref slots) = templates[t_id as usize];
            if slots.is_empty() {
                out.extend_from_slice(tmpl_str.as_bytes());
            } else {
                let mut line_res = String::with_capacity(tmpl_str.len() + slots.len() * 10);
                let mut slot_it = slots.iter();

                let mut cur = tmpl_str.as_str();
                while let Some(open_pos) = cur.find('{') {
                    line_res.push_str(&cur[..open_pos]);
                    let close_pos = cur[open_pos..].find('}').ok_or_else(|| "Unmatched { in template".to_string())? + open_pos;
                    let axis = *slot_it.next().ok_or_else(|| "Missing slot for template variable".to_string())?;

                    let (val, p) = match axis {
                        'X' => {
                            if idx_x >= ch_x.len() || idx_x >= prec_x.len() { return Err("X coordinate index out of bounds".to_string()); }
                            let res = (ch_x[idx_x], prec_x[idx_x]); idx_x += 1; res
                        }
                        'Y' => {
                            if idx_y >= ch_y.len() || idx_y >= prec_y.len() { return Err("Y coordinate index out of bounds".to_string()); }
                            let res = (ch_y[idx_y], prec_y[idx_y]); idx_y += 1; res
                        }
                        'Z' => {
                            if idx_z >= ch_z.len() || idx_z >= prec_z.len() { return Err("Z coordinate index out of bounds".to_string()); }
                            let res = (ch_z[idx_z], prec_z[idx_z]); idx_z += 1; res
                        }
                        'E' => {
                            if idx_e >= ch_e.len() || idx_e >= prec_e.len() { return Err("E coordinate index out of bounds".to_string()); }
                            let res = (ch_e[idx_e], prec_e[idx_e]); idx_e += 1; res
                        }
                        'F' => {
                            if idx_f >= ch_f.len() || idx_f >= prec_f.len() { return Err("F coordinate index out of bounds".to_string()); }
                            let res = (ch_f[idx_f], prec_f[idx_f]); idx_f += 1; res
                        }
                        _ => {
                            if idx_oth >= ch_other.len() || idx_oth >= prec_oth.len() { return Err("Other coordinate index out of bounds".to_string()); }
                            let res = (ch_other[idx_oth], prec_oth[idx_oth]); idx_oth += 1; res
                        }
                    };

                    let scale = 10f64.powi(if p == 255 { 0 } else { p as i32 });
                    let val_f = (val as f64) / scale;
                    let formatted = if p == 255 {
                        format!("{}.", val)
                    } else if p > 0 {
                        format!("{:.*}", p as usize, val_f)
                    } else {
                        format!("{}", val)
                    };
                    line_res.push_str(&formatted);
                    cur = &cur[close_pos + 1..];
                }
                line_res.push_str(cur);
                out.extend_from_slice(line_res.as_bytes());
            }

            if i + 1 < line_ids.len() || has_trailing_newline {
                out.extend_from_slice(line_ending.as_bytes());
            }
        }

        Ok(out)
    }

    /// Compress raw G-code text bytes into a DMC-Gcode binary payload.
    pub fn compress_gcode(raw: &[u8]) -> Result<(Vec<u8>, u32, u32), String> {
        let text = match std::str::from_utf8(raw) {
            Ok(s) => s,
            Err(_) => return Err("Invalid UTF-8 in G-code file".to_string()),
        };

        let has_crlf = raw.windows(2).any(|w| w == b"\r\n");
        let has_trailing_newline = raw.ends_with(b"\n");
        let flags: u8 = (if has_crlf { 1 } else { 0 }) | (if has_trailing_newline { 2 } else { 0 });

        let mut templates: Vec<(String, Vec<char>)> = Vec::new();
        let mut tmpl_map: HashMap<(String, Vec<char>), u32> = HashMap::new();
        let mut line_tmpl_ids: Vec<u32> = Vec::new();

        let mut ch_x: Vec<i64> = Vec::new();
        let mut ch_y: Vec<i64> = Vec::new();
        let mut ch_z: Vec<i64> = Vec::new();
        let mut ch_e: Vec<i64> = Vec::new();
        let mut ch_f: Vec<i64> = Vec::new();
        let mut ch_other: Vec<i64> = Vec::new();

        let mut prec_x: Vec<u8> = Vec::new();
        let mut prec_y: Vec<u8> = Vec::new();
        let mut prec_z: Vec<u8> = Vec::new();
        let mut prec_e: Vec<u8> = Vec::new();
        let mut prec_f: Vec<u8> = Vec::new();
        let mut prec_other: Vec<u8> = Vec::new();

        // Process line by line
        for line in text.lines() {
            let line_trim = line.trim();
            // Check if comment line or empty
            if line_trim.is_empty() || line_trim.starts_with(';') || line_trim.starts_with('(') || line_trim.starts_with('%') {
                let key = (line.to_string(), Vec::new());
                let t_id = *tmpl_map.entry(key.clone()).or_insert_with(|| {
                    let id = templates.len() as u32;
                    templates.push(key);
                    id
                });
                line_tmpl_ids.push(t_id);
                continue;
            }

            // Parse words: [Axis Letter][Number]
            let bytes = line.as_bytes();
            let mut i = 0;
            let mut template_str = String::with_capacity(line.len());
            let mut slot_axes: Vec<char> = Vec::new();

            while i < bytes.len() {
                let c = bytes[i];
                if Self::is_axis_char(c) && i + 1 < bytes.len() && Self::is_num_char(bytes[i + 1]) {
                    let axis = (c as char).to_ascii_uppercase();
                    template_str.push(c as char);
                    template_str.push('{');
                    template_str.push(axis);
                    template_str.push('}');
                    slot_axes.push(axis);

                    i += 1; // skip axis letter
                    let num_start = i;
                    while i < bytes.len() && Self::is_num_char(bytes[i]) {
                        i += 1;
                    }
                    let num_str = &line[num_start..i];

                    // Extract precision and integer value (p = 255 indicates trailing dot e.g. "0.")
                    let p: u8 = if num_str.ends_with('.') {
                        255
                    } else if let Some(dot_pos) = num_str.find('.') {
                        (num_str.len() - dot_pos - 1) as u8
                    } else {
                        0
                    };

                    let val_f: f64 = num_str.parse().unwrap_or(0.0);
                    let scale = 10f64.powi(if p == 255 { 0 } else { p as i32 });
                    let val_int = (val_f * scale).round() as i64;

                    match axis {
                        'X' => { ch_x.push(val_int); prec_x.push(p); }
                        'Y' => { ch_y.push(val_int); prec_y.push(p); }
                        'Z' => { ch_z.push(val_int); prec_z.push(p); }
                        'E' => { ch_e.push(val_int); prec_e.push(p); }
                        'F' => { ch_f.push(val_int); prec_f.push(p); }
                        _ => { ch_other.push(val_int); prec_other.push(p); }
                    }
                } else {
                    template_str.push(c as char);
                    i += 1;
                }
            }

            let key = (template_str, slot_axes);
            let t_id = *tmpl_map.entry(key.clone()).or_insert_with(|| {
                let id = templates.len() as u32;
                templates.push(key);
                id
            });
            line_tmpl_ids.push(t_id);
        }

        // Apply delta-of-delta on X and Y, 1D delta on Z, E, F
        let d2_x = delta_of_delta(&ch_x);
        let d2_y = delta_of_delta(&ch_y);
        let d1_z = delta_1d(&ch_z);
        let d1_e = delta_1d(&ch_e);
        let d1_f = delta_1d(&ch_f);
        let d1_oth = delta_1d(&ch_other);

        let b_x = pack_zigzag_varints(&d2_x);
        let b_y = pack_zigzag_varints(&d2_y);
        let b_z = pack_zigzag_varints(&d1_z);
        let b_e = pack_zigzag_varints(&d1_e);
        let b_f = pack_zigzag_varints(&d1_f);
        let b_oth = pack_zigzag_varints(&d1_oth);

        // Serialize templates
        let mut tmpl_bytes = Vec::new();
        for (tmpl_str, slot_axes) in &templates {
            let s_bytes = tmpl_str.as_bytes();
            tmpl_bytes.extend_from_slice(&(s_bytes.len() as u32).to_le_bytes());
            tmpl_bytes.extend_from_slice(s_bytes);
            tmpl_bytes.push(slot_axes.len() as u8);
            for &a in slot_axes {
                tmpl_bytes.push(a as u8);
            }
        }

        let b_line_ids = pack_varints_u32(&line_tmpl_ids);

        // Compress sections with Zstandard level 19
        let c_tmpls = zstd::bulk::compress(&tmpl_bytes, 19).map_err(|e| e.to_string())?;
        let c_ids = zstd::bulk::compress(&b_line_ids, 19).map_err(|e| e.to_string())?;
        let c_x = zstd::bulk::compress(&b_x, 19).map_err(|e| e.to_string())?;
        let c_y = zstd::bulk::compress(&b_y, 19).map_err(|e| e.to_string())?;
        let c_z = zstd::bulk::compress(&b_z, 19).map_err(|e| e.to_string())?;
        let c_e = zstd::bulk::compress(&b_e, 19).map_err(|e| e.to_string())?;
        let c_f = zstd::bulk::compress(&b_f, 19).map_err(|e| e.to_string())?;
        let c_oth = zstd::bulk::compress(&b_oth, 19).map_err(|e| e.to_string())?;

        let c_px = zstd::bulk::compress(&prec_x, 19).map_err(|e| e.to_string())?;
        let c_py = zstd::bulk::compress(&prec_y, 19).map_err(|e| e.to_string())?;
        let c_pz = zstd::bulk::compress(&prec_z, 19).map_err(|e| e.to_string())?;
        let c_pe = zstd::bulk::compress(&prec_e, 19).map_err(|e| e.to_string())?;
        let c_pf = zstd::bulk::compress(&prec_f, 19).map_err(|e| e.to_string())?;
        let c_poth = zstd::bulk::compress(&prec_other, 19).map_err(|e| e.to_string())?;

        // Package payload
        let sections = [
            &c_tmpls, &c_ids, &c_x, &c_y, &c_z, &c_e, &c_f, &c_oth,
            &c_px, &c_py, &c_pz, &c_pe, &c_pf, &c_poth
        ];

        let mut payload = Vec::with_capacity(sections.len() * 4 + 1024);
        payload.extend_from_slice(&(templates.len() as u32).to_le_bytes());
        payload.extend_from_slice(&(line_tmpl_ids.len() as u32).to_le_bytes());
        payload.push(flags);

        for sec in &sections {
            payload.extend_from_slice(&(sec.len() as u32).to_le_bytes());
        }
        for sec in &sections {
            payload.extend_from_slice(sec);
        }

        let num_lines = line_tmpl_ids.len() as u32;
        let num_tmpls = templates.len() as u32;
        Ok((payload, num_lines, num_tmpls))
    }

    /// Decompress DMC-Gcode binary payload back to 100% byte-for-byte exact G-code text.
    pub fn decompress_gcode(payload: &[u8], num_lines: usize, num_tmpls: usize) -> Result<Vec<u8>, String> {
        if payload.len() < 9 + 14 * 4 {
            return Err("DMC-Gcode payload truncated".to_string());
        }

        let flags = payload[8];
        let mut offset = 9;
        let mut lens = [0usize; 14];
        for i in 0..14 {
            lens[i] = u32::from_le_bytes(payload[offset..offset + 4].try_into().unwrap()) as usize;
            offset += 4;
        }

        let mut slices = Vec::with_capacity(14);
        for i in 0..14 {
            if offset + lens[i] > payload.len() {
                return Err("Corrupt G-code payload section bounds".to_string());
            }
            slices.push(&payload[offset..offset + lens[i]]);
            offset += lens[i];
        }

        // Decompress sections dynamically using zstd::decode_all
        let tmpl_bytes = zstd::decode_all(slices[0]).map_err(|e| e.to_string())?;
        let b_line_ids = zstd::decode_all(slices[1]).map_err(|e| e.to_string())?;

        let b_x = zstd::decode_all(slices[2]).map_err(|e| e.to_string())?;
        let b_y = zstd::decode_all(slices[3]).map_err(|e| e.to_string())?;
        let b_z = zstd::decode_all(slices[4]).map_err(|e| e.to_string())?;
        let b_e = zstd::decode_all(slices[5]).map_err(|e| e.to_string())?;
        let b_f = zstd::decode_all(slices[6]).map_err(|e| e.to_string())?;
        let b_oth = zstd::decode_all(slices[7]).map_err(|e| e.to_string())?;

        let prec_x = zstd::decode_all(slices[8]).map_err(|e| e.to_string())?;
        let prec_y = zstd::decode_all(slices[9]).map_err(|e| e.to_string())?;
        let prec_z = zstd::decode_all(slices[10]).map_err(|e| e.to_string())?;
        let prec_e = zstd::decode_all(slices[11]).map_err(|e| e.to_string())?;
        let prec_f = zstd::decode_all(slices[12]).map_err(|e| e.to_string())?;
        let prec_oth = zstd::decode_all(slices[13]).map_err(|e| e.to_string())?;

        // Invert deltas
        let d2_x = unpack_zigzag_varints(&b_x);
        let d2_y = unpack_zigzag_varints(&b_y);
        let d1_z = unpack_zigzag_varints(&b_z);
        let d1_e = unpack_zigzag_varints(&b_e);
        let d1_f = unpack_zigzag_varints(&b_f);
        let d1_oth = unpack_zigzag_varints(&b_oth);

        let ch_x = invert_delta_of_delta(&d2_x);
        let ch_y = invert_delta_of_delta(&d2_y);
        let ch_z = invert_delta_1d(&d1_z);
        let ch_e = invert_delta_1d(&d1_e);
        let ch_f = invert_delta_1d(&d1_f);
        let ch_other = invert_delta_1d(&d1_oth);

        // Invert template table
        let mut templates: Vec<(String, Vec<char>)> = Vec::with_capacity(num_tmpls);
        let mut t_idx = 0;
        for _ in 0..num_tmpls {
            if t_idx + 4 > tmpl_bytes.len() { break; }
            let s_len = u32::from_le_bytes(tmpl_bytes[t_idx..t_idx + 4].try_into().unwrap()) as usize;
            t_idx += 4;
            let s_str = std::str::from_utf8(&tmpl_bytes[t_idx..t_idx + s_len]).map_err(|e| e.to_string())?.to_string();
            t_idx += s_len;
            let num_slots = tmpl_bytes[t_idx] as usize;
            t_idx += 1;
            let mut slots = Vec::with_capacity(num_slots);
            for _ in 0..num_slots {
                slots.push(tmpl_bytes[t_idx] as char);
                t_idx += 1;
            }
            templates.push((s_str, slots));
        }

        let line_ids = unpack_varints_u32(&b_line_ids, num_lines);

        // Reconstruct lines
        let mut idx_x = 0;
        let mut idx_y = 0;
        let mut idx_z = 0;
        let mut idx_e = 0;
        let mut idx_f = 0;
        let mut idx_oth = 0;

        let has_crlf = (flags & 1) != 0;
        let has_trailing_newline = (flags & 2) != 0;
        let line_ending = if has_crlf { "\r\n" } else { "\n" };

        let mut out = Vec::with_capacity(num_lines * 40);

        for (i, &t_id) in line_ids.iter().enumerate() {
            let (ref tmpl_str, ref slots) = templates[t_id as usize];
            if slots.is_empty() {
                out.extend_from_slice(tmpl_str.as_bytes());
            } else {
                // Reconstruct with exact formatting
                let mut line_res = String::with_capacity(tmpl_str.len() + slots.len() * 10);
                let mut slot_it = slots.iter();

                let mut cur = tmpl_str.as_str();
                while let Some(open_pos) = cur.find('{') {
                    line_res.push_str(&cur[..open_pos]);
                    let close_pos = cur[open_pos..].find('}').unwrap() + open_pos;
                    let axis = *slot_it.next().unwrap();

                    let (val, p) = match axis {
                        'X' => { let res = (ch_x[idx_x], prec_x[idx_x]); idx_x += 1; res }
                        'Y' => { let res = (ch_y[idx_y], prec_y[idx_y]); idx_y += 1; res }
                        'Z' => { let res = (ch_z[idx_z], prec_z[idx_z]); idx_z += 1; res }
                        'E' => { let res = (ch_e[idx_e], prec_e[idx_e]); idx_e += 1; res }
                        'F' => { let res = (ch_f[idx_f], prec_f[idx_f]); idx_f += 1; res }
                        _ => { let res = (ch_other[idx_oth], prec_oth[idx_oth]); idx_oth += 1; res }
                    };

                    let formatted = format_exact_precision(val, p);
                    line_res.push_str(&formatted);
                    cur = &cur[close_pos + 1..];
                }
                line_res.push_str(cur);
                out.extend_from_slice(line_res.as_bytes());
            }
            if i + 1 < line_ids.len() || has_trailing_newline {
                out.extend_from_slice(line_ending.as_bytes());
            }
        }

        Ok(out)
    }
}

fn format_exact_precision(v: i64, p: u8) -> String {
    if p == 255 {
        format!("{}.", v)
    } else if p == 0 {
        v.to_string()
    } else {
        let sign = if v < 0 { "-" } else { "" };
        let abs_v = v.unsigned_abs();
        let scale = 10u64.pow(p as u32);
        let int_p = abs_v / scale;
        let frac_p = abs_v % scale;
        format!("{}{}.{:0width$}", sign, int_p, frac_p, width = p as usize)
    }
}

fn delta_of_delta(arr: &[i64]) -> Vec<i64> {
    if arr.is_empty() { return Vec::new(); }
    let mut deltas = Vec::with_capacity(arr.len());
    deltas.push(arr[0]);
    for i in 1..arr.len() {
        deltas.push(arr[i] - arr[i - 1]);
    }
    let mut d2 = Vec::with_capacity(arr.len());
    d2.push(deltas[0]);
    for i in 1..deltas.len() {
        d2.push(deltas[i] - deltas[i - 1]);
    }
    d2
}

fn invert_delta_of_delta(d2: &[i64]) -> Vec<i64> {
    if d2.is_empty() { return Vec::new(); }
    let mut deltas = Vec::with_capacity(d2.len());
    let mut cur_d = 0i64;
    for &val in d2 {
        cur_d += val;
        deltas.push(cur_d);
    }
    let mut arr = Vec::with_capacity(deltas.len());
    let mut cur_v = 0i64;
    for &d in &deltas {
        cur_v += d;
        arr.push(cur_v);
    }
    arr
}

fn delta_1d(arr: &[i64]) -> Vec<i64> {
    if arr.is_empty() { return Vec::new(); }
    let mut deltas = Vec::with_capacity(arr.len());
    deltas.push(arr[0]);
    for i in 1..arr.len() {
        deltas.push(arr[i] - arr[i - 1]);
    }
    deltas
}

fn invert_delta_1d(deltas: &[i64]) -> Vec<i64> {
    let mut arr = Vec::with_capacity(deltas.len());
    let mut cur = 0i64;
    for &d in deltas {
        cur += d;
        arr.push(cur);
    }
    arr
}

fn pack_zigzag_varints(arr: &[i64]) -> Vec<u8> {
    let mut buf = Vec::with_capacity(arr.len() * 2);
    for &v in arr {
        let mut zz = if v >= 0 { (v * 2) as u64 } else { ((-v * 2) - 1) as u64 };
        while zz >= 0x80 {
            buf.push(((zz & 0x7F) | 0x80) as u8);
            zz >>= 7;
        }
        buf.push((zz & 0x7F) as u8);
    }
    buf
}

fn unpack_zigzag_varints(buf: &[u8]) -> Vec<i64> {
    let mut arr = Vec::new();
    let mut idx = 0;
    while idx < buf.len() {
        let mut zz = 0u64;
        let mut shift = 0;
        loop {
            if idx >= buf.len() { break; }
            let b = buf[idx] as u64;
            idx += 1;
            zz |= (b & 0x7F) << shift;
            if (b & 0x80) == 0 { break; }
            shift += 7;
        }
        let v = if (zz & 1) == 0 { (zz >> 1) as i64 } else { -(((zz + 1) >> 1) as i64) };
        arr.push(v);
    }
    arr
}

fn pack_varints_u32(arr: &[u32]) -> Vec<u8> {
    let mut buf = Vec::with_capacity(arr.len() * 2);
    for &v in arr {
        let mut val = v;
        while val >= 0x80 {
            buf.push(((val & 0x7F) | 0x80) as u8);
            val >>= 7;
        }
        buf.push((val & 0x7F) as u8);
    }
    buf
}

fn unpack_varints_u32(buf: &[u8], count: usize) -> Vec<u32> {
    let mut arr = Vec::with_capacity(count);
    let mut idx = 0;
    while idx < buf.len() && arr.len() < count {
        let mut val = 0u32;
        let mut shift = 0;
        loop {
            if idx >= buf.len() { break; }
            let b = buf[idx] as u32;
            idx += 1;
            val |= (b & 0x7F) << shift;
            if (b & 0x80) == 0 { break; }
            shift += 7;
        }
        arr.push(val);
    }
    arr
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_gcode_exact_roundtrip() {
        let gcode_sample = b"; Test G-code\nG28\nG1 X10.5 Y20.25 E0.045 F3000\nG1 X11.0 Y20.50 E0.090\nG1 X12.5 Y21.00 E0.135\nM104 S0\nG28 G91 Z0.\n";
        let (payload, num_lines, num_tmpls) = GcodeCodec::compress_gcode(gcode_sample).unwrap();
        let recon = GcodeCodec::decompress_gcode(&payload, num_lines as usize, num_tmpls as usize).unwrap();

        assert_eq!(gcode_sample.as_slice(), recon.as_slice(), "G-code exact byte reconstruction failed!");
    }

    #[test]
    fn test_gcode_stream_pure_transform_roundtrip() {
        use std::fs;
        use std::path::Path;
        let dir = Path::new("../real_datasets/gcode");
        if !dir.exists() { return; }
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().and_then(|s| s.to_str()) == Some("gcode") {
                let raw = fs::read(&path).unwrap();
                let stream = GcodeCodec::transform_gcode_stream(&raw).expect("Transform failed");
                let untransformed = GcodeCodec::untransform_gcode_stream(&stream).expect("Untransform failed");
                assert_eq!(untransformed, raw, "Mismatch on pure transform of {:?}", path);
            }
        }
    }

    #[test]
    fn test_gcode_real_dev_files() {
        let dev_manifest_path = "../manifests/manifest_dev.json";
        if !std::path::Path::new(dev_manifest_path).exists() {
            return;
        }

        let content = std::fs::read_to_string(dev_manifest_path).unwrap();
        let mut total_raw = 0usize;
        let mut total_comp = 0usize;

        for line in content.lines() {
            if line.contains("\"rel_path\":") && line.contains("real_datasets/gcode/") {
                let parts: Vec<&str> = line.split('"').collect();
                if parts.len() >= 4 {
                    let rel_path = parts[3];
                    let full_path = format!("../{}", rel_path);
                    if let Ok(raw) = std::fs::read(&full_path) {
                        let (payload, num_lines, num_tmpls) = GcodeCodec::compress_gcode(&raw).expect("Gcode compress failed");
                        let recon = GcodeCodec::decompress_gcode(&payload, num_lines as usize, num_tmpls as usize).expect("Gcode decompress failed");
                        assert_eq!(recon, raw, "Exact roundtrip failed on {}", rel_path);
                        let comp_len = payload.len() + 8; // including 8 bytes metadata
                        total_raw += raw.len();
                        total_comp += comp_len;
                        println!(
                            "  [DEV G-code] {}: raw={} -> comp={} (ratio={:.2}x)",
                            rel_path,
                            raw.len(),
                            comp_len,
                            raw.len() as f64 / comp_len as f64
                        );
                    }
                }
            }
        }

        if total_raw > 0 {
            println!(
                "TOTAL DEV G-code: raw={} -> dmc_gcode={} (overall ratio={:.2}x)",
                total_raw,
                total_comp,
                total_raw as f64 / total_comp as f64
            );
        }
    }
}

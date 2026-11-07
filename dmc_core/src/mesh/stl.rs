//! DMC-Mesh: High-Performance Lossless Binary & ASCII STL Compression.
//! Preserves 100% byte-for-byte mathematical exactness.
//! Exploits 6x vertex duplication, triangle connectivity, normal vector prediction,
//! and IEEE-754 floating-point bit-plane transposition.

use std::collections::HashMap;

pub struct StlCodec;

impl StlCodec {
    /// Bit-shuffle: transpose bytes of an array of u32s for maximum run-length & deflate/zstd efficiency.
    pub fn bit_shuffle_u32(data: &[u32]) -> Vec<u8> {
        let n = data.len();
        let mut out = vec![0u8; n * 4];
        let bytes: &[u8] = bytemuck_cast_u32_to_u8(data);
        for b in 0..4 {
            for i in 0..n {
                out[b * n + i] = bytes[i * 4 + b];
            }
        }
        out
    }

    /// Inverse bit-shuffle: untranspose bytes back into u32s.
    pub fn bit_unshuffle_u32(shuffled: &[u8], n: usize) -> Vec<u32> {
        let mut out_bytes = vec![0u8; n * 4];
        for b in 0..4 {
            for i in 0..n {
                out_bytes[i * 4 + b] = shuffled[b * n + i];
            }
        }
        bytemuck_cast_u8_to_u32(&out_bytes)
    }

    /// Compute unit normal vector from 3 vertices (IEEE-754 single precision).
    #[inline]
    pub fn compute_unit_normal(v0: [f32; 3], v1: [f32; 3], v2: [f32; 3]) -> [f32; 3] {
        let e1 = [v1[0] - v0[0], v1[1] - v0[1], v1[2] - v0[2]];
        let e2 = [v2[0] - v0[0], v2[1] - v0[1], v2[2] - v0[2]];
        let cx = e1[1] * e2[2] - e1[2] * e2[1];
        let cy = e1[2] * e2[0] - e1[0] * e2[2];
        let cz = e1[0] * e2[1] - e1[1] * e2[0];
        let len_sq = cx * cx + cy * cy + cz * cz;
        if len_sq > 1e-18 {
            let inv_len = 1.0 / len_sq.sqrt();
            [cx * inv_len, cy * inv_len, cz * inv_len]
        } else {
            [0.0, 0.0, 0.0]
        }
    }

    /// Compress raw binary STL into DMC-Mesh binary payload.
    pub fn compress_binary_stl(raw: &[u8]) -> Result<(Vec<u8>, u32, u32), String> {
        if raw.len() < 84 {
            return Err("STL file too short (< 84 bytes)".to_string());
        }
        let num_triangles = u32::from_le_bytes([raw[80], raw[81], raw[82], raw[83]]) as usize;
        let expected_len = 84 + num_triangles * 50;
        if raw.len() != expected_len {
            return Err(format!(
                "Invalid binary STL size: expected {} bytes for {} triangles, got {}",
                expected_len, num_triangles, raw.len()
            ));
        }

        let header_80 = &raw[0..80];

        // 1. Deduplicate unique vertices preserving exact bit patterns
        let mut vert_map: HashMap<[u8; 12], u32> = HashMap::with_capacity(num_triangles / 2);
        let mut unique_verts: Vec<[f32; 3]> = Vec::with_capacity(num_triangles / 2);
        let mut connectivity: Vec<u32> = Vec::with_capacity(num_triangles * 3);

        let mut actual_normals: Vec<[f32; 3]> = Vec::with_capacity(num_triangles);
        let mut attributes: Vec<u16> = Vec::with_capacity(num_triangles);

        for t in 0..num_triangles {
            let offset = 84 + t * 50;
            // Normal
            let nx = f32::from_le_bytes(raw[offset..offset + 4].try_into().unwrap());
            let ny = f32::from_le_bytes(raw[offset + 4..offset + 8].try_into().unwrap());
            let nz = f32::from_le_bytes(raw[offset + 8..offset + 12].try_into().unwrap());
            actual_normals.push([nx, ny, nz]);

            // Vertices
            for v_idx in 0..3 {
                let v_offset = offset + 12 + v_idx * 12;
                let mut v_bytes = [0u8; 12];
                v_bytes.copy_from_slice(&raw[v_offset..v_offset + 12]);

                let id = if let Some(&id) = vert_map.get(&v_bytes) {
                    id
                } else {
                    let id = unique_verts.len() as u32;
                    vert_map.insert(v_bytes, id);
                    let vx = f32::from_le_bytes(v_bytes[0..4].try_into().unwrap());
                    let vy = f32::from_le_bytes(v_bytes[4..8].try_into().unwrap());
                    let vz = f32::from_le_bytes(v_bytes[8..12].try_into().unwrap());
                    unique_verts.push([vx, vy, vz]);
                    id
                };
                connectivity.push(id);
            }

            // Attribute
            let attr = u16::from_le_bytes(raw[offset + 48..offset + 50].try_into().unwrap());
            attributes.push(attr);
        }

        let num_unique_verts = unique_verts.len();

        // 2. Predict normals from vertices & compute XOR bit residuals
        let mut norm_diffs = Vec::with_capacity(num_triangles * 3);
        for t in 0..num_triangles {
            let i0 = connectivity[t * 3] as usize;
            let i1 = connectivity[t * 3 + 1] as usize;
            let i2 = connectivity[t * 3 + 2] as usize;

            let calc = Self::compute_unit_normal(unique_verts[i0], unique_verts[i1], unique_verts[i2]);
            let act = actual_normals[t];

            norm_diffs.push(act[0].to_bits() ^ calc[0].to_bits());
            norm_diffs.push(act[1].to_bits() ^ calc[1].to_bits());
            norm_diffs.push(act[2].to_bits() ^ calc[2].to_bits());
        }

        // 3. Coordinate prediction (spatial XOR delta) + bit shuffle
        let mut coord_u32s = Vec::with_capacity(num_unique_verts * 3);
        let mut last_vx = 0u32;
        let mut last_vy = 0u32;
        let mut last_vz = 0u32;

        for v in &unique_verts {
            let cur_vx = v[0].to_bits();
            let cur_vy = v[1].to_bits();
            let cur_vz = v[2].to_bits();

            coord_u32s.push(cur_vx ^ last_vx);
            coord_u32s.push(cur_vy ^ last_vy);
            coord_u32s.push(cur_vz ^ last_vz);

            last_vx = cur_vx;
            last_vy = cur_vy;
            last_vz = cur_vz;
        }

        let shuffled_coords = Self::bit_shuffle_u32(&coord_u32s);
        let shuffled_norms = Self::bit_shuffle_u32(&norm_diffs);

        // 4. Connectivity delta encoding
        let mut conn_deltas = Vec::with_capacity(connectivity.len() * 4);
        let mut last_c = 0i64;
        for &c in &connectivity {
            let delta = c as i64 - last_c;
            last_c = c as i64;
            // Zigzag encode
            let zz = if delta >= 0 { (delta * 2) as u64 } else { ((-delta * 2) - 1) as u64 };
            // Varint encode
            let mut val = zz;
            while val >= 0x80 {
                conn_deltas.push(((val & 0x7F) | 0x80) as u8);
                val >>= 7;
            }
            conn_deltas.push((val & 0x7F) as u8);
        }

        // 5. Attributes bytes
        let attr_bytes: &[u8] = bytemuck_cast_u16_to_u8(&attributes);

        // 6. Compress each stream using Zstandard level 19
        let c_header = zstd::bulk::compress(header_80, 19).map_err(|e| e.to_string())?;
        let c_coords = zstd::bulk::compress(&shuffled_coords, 19).map_err(|e| e.to_string())?;
        let c_conn = zstd::bulk::compress(&conn_deltas, 19).map_err(|e| e.to_string())?;
        let c_norms = zstd::bulk::compress(&shuffled_norms, 19).map_err(|e| e.to_string())?;
        let c_attrs = zstd::bulk::compress(attr_bytes, 19).map_err(|e| e.to_string())?;

        // 7. Package payload:
        // [c_header_len: u32] + [c_coords_len: u32] + [c_conn_len: u32] + [c_norms_len: u32] + [c_attrs_len: u32]
        // + compressed sections
        let mut payload = Vec::with_capacity(20 + c_header.len() + c_coords.len() + c_conn.len() + c_norms.len() + c_attrs.len());
        payload.extend_from_slice(&(c_header.len() as u32).to_le_bytes());
        payload.extend_from_slice(&(c_coords.len() as u32).to_le_bytes());
        payload.extend_from_slice(&(c_conn.len() as u32).to_le_bytes());
        payload.extend_from_slice(&(c_norms.len() as u32).to_le_bytes());
        payload.extend_from_slice(&(c_attrs.len() as u32).to_le_bytes());

        payload.extend_from_slice(&c_header);
        payload.extend_from_slice(&c_coords);
        payload.extend_from_slice(&c_conn);
        payload.extend_from_slice(&c_norms);
        payload.extend_from_slice(&c_attrs);

        Ok((payload, num_triangles as u32, num_unique_verts as u32))
    }

    /// Decompress DMC-Mesh binary payload back into 100% byte-for-byte exact binary STL.
    pub fn decompress_binary_stl(payload: &[u8], num_triangles: usize, num_unique_verts: usize) -> Result<Vec<u8>, String> {
        if payload.len() < 20 {
            return Err("DMC-Mesh payload truncated (< 20 bytes)".to_string());
        }

        let len_hdr = u32::from_le_bytes(payload[0..4].try_into().unwrap()) as usize;
        let len_coords = u32::from_le_bytes(payload[4..8].try_into().unwrap()) as usize;
        let len_conn = u32::from_le_bytes(payload[8..12].try_into().unwrap()) as usize;
        let len_norms = u32::from_le_bytes(payload[12..16].try_into().unwrap()) as usize;
        let len_attrs = u32::from_le_bytes(payload[16..20].try_into().unwrap()) as usize;

        let mut offset = 20;
        let check_bound = |off: usize, len: usize, total: usize| -> Result<(), String> {
            if off + len > total { Err("Corrupted payload slice bounds".to_string()) } else { Ok(()) }
        };

        check_bound(offset, len_hdr, payload.len())?;
        let c_header = &payload[offset..offset + len_hdr];
        offset += len_hdr;

        check_bound(offset, len_coords, payload.len())?;
        let c_coords = &payload[offset..offset + len_coords];
        offset += len_coords;

        check_bound(offset, len_conn, payload.len())?;
        let c_conn = &payload[offset..offset + len_conn];
        offset += len_conn;

        check_bound(offset, len_norms, payload.len())?;
        let c_norms = &payload[offset..offset + len_norms];
        offset += len_norms;

        check_bound(offset, len_attrs, payload.len())?;
        let c_attrs = &payload[offset..offset + len_attrs];

        // 1. Decompress sections dynamically using zstd::decode_all
        let header_80 = zstd::decode_all(c_header).map_err(|e| e.to_string())?;
        let shuffled_coords = zstd::decode_all(c_coords).map_err(|e| e.to_string())?;
        let conn_deltas = zstd::decode_all(c_conn).map_err(|e| e.to_string())?;
        let shuffled_norms = zstd::decode_all(c_norms).map_err(|e| e.to_string())?;
        let attr_bytes = zstd::decode_all(c_attrs).map_err(|e| e.to_string())?;

        // 2. Invert coordinate unshuffle & XOR prediction
        let coord_u32s = Self::bit_unshuffle_u32(&shuffled_coords, num_unique_verts * 3);
        let mut unique_verts: Vec<[f32; 3]> = Vec::with_capacity(num_unique_verts);
        let mut last_vx = 0u32;
        let mut last_vy = 0u32;
        let mut last_vz = 0u32;

        for v_idx in 0..num_unique_verts {
            let dx = coord_u32s[v_idx * 3];
            let dy = coord_u32s[v_idx * 3 + 1];
            let dz = coord_u32s[v_idx * 3 + 2];

            let cur_vx = dx ^ last_vx;
            let cur_vy = dy ^ last_vy;
            let cur_vz = dz ^ last_vz;

            unique_verts.push([f32::from_bits(cur_vx), f32::from_bits(cur_vy), f32::from_bits(cur_vz)]);

            last_vx = cur_vx;
            last_vy = cur_vy;
            last_vz = cur_vz;
        }

        // 3. Invert connectivity varints & deltas
        let mut connectivity: Vec<u32> = Vec::with_capacity(num_triangles * 3);
        let mut delta_idx = 0;
        let mut last_c = 0i64;

        while connectivity.len() < num_triangles * 3 {
            let mut zz: u64 = 0;
            let mut shift = 0;
            loop {
                if delta_idx >= conn_deltas.len() {
                    return Err("Connectivity deltas buffer truncated".to_string());
                }
                let b = conn_deltas[delta_idx] as u64;
                delta_idx += 1;
                zz |= (b & 0x7F) << shift;
                if (b & 0x80) == 0 {
                    break;
                }
                shift += 7;
            }
            let delta = if (zz & 1) == 0 {
                (zz >> 1) as i64
            } else {
                -(((zz + 1) >> 1) as i64)
            };
            let c = last_c + delta;
            last_c = c;
            connectivity.push(c as u32);
        }

        // 4. Invert normal unshuffle & XOR prediction
        let norm_diffs = Self::bit_unshuffle_u32(&shuffled_norms, num_triangles * 3);
        let mut actual_normals: Vec<[f32; 3]> = Vec::with_capacity(num_triangles);

        for t in 0..num_triangles {
            let i0 = connectivity[t * 3] as usize;
            let i1 = connectivity[t * 3 + 1] as usize;
            let i2 = connectivity[t * 3 + 2] as usize;

            let calc = Self::compute_unit_normal(unique_verts[i0], unique_verts[i1], unique_verts[i2]);

            let dnx = norm_diffs[t * 3];
            let dny = norm_diffs[t * 3 + 1];
            let dnz = norm_diffs[t * 3 + 2];

            let act_x = f32::from_bits(dnx ^ calc[0].to_bits());
            let act_y = f32::from_bits(dny ^ calc[1].to_bits());
            let act_z = f32::from_bits(dnz ^ calc[2].to_bits());

            actual_normals.push([act_x, act_y, act_z]);
        }

        let attributes = bytemuck_cast_u8_to_u16(&attr_bytes);

        // 5. Assemble exact original binary STL
        let total_size = 84 + num_triangles * 50;
        let mut out = Vec::with_capacity(total_size);
        out.extend_from_slice(&header_80);
        out.extend_from_slice(&(num_triangles as u32).to_le_bytes());

        for t in 0..num_triangles {
            // Normal (12B)
            out.extend_from_slice(&actual_normals[t][0].to_le_bytes());
            out.extend_from_slice(&actual_normals[t][1].to_le_bytes());
            out.extend_from_slice(&actual_normals[t][2].to_le_bytes());

            // 3 Vertices (36B)
            for v_idx in 0..3 {
                let v = unique_verts[connectivity[t * 3 + v_idx] as usize];
                out.extend_from_slice(&v[0].to_le_bytes());
                out.extend_from_slice(&v[1].to_le_bytes());
                out.extend_from_slice(&v[2].to_le_bytes());
            }

            // Attribute (2B)
            out.extend_from_slice(&attributes[t].to_le_bytes());
        }

        Ok(out)
    }

    /// Pure stream transform: separates STL into coordinate, connectivity, normal, and attribute streams
    /// without lossy approximations or backend compression frames.
    pub fn transform_binary_stl_stream(raw: &[u8]) -> Result<Vec<u8>, String> {
        if raw.len() < 84 {
            return Err("STL file too short (< 84 bytes)".to_string());
        }
        let num_triangles = u32::from_le_bytes([raw[80], raw[81], raw[82], raw[83]]) as usize;
        let expected_len = 84 + num_triangles * 50;
        if raw.len() != expected_len {
            return Err(format!(
                "Invalid binary STL size: expected {} bytes for {} triangles, got {}",
                expected_len, num_triangles, raw.len()
            ));
        }

        let header_80 = &raw[0..80];

        // 1. Deduplicate unique vertices preserving exact bit patterns
        let mut vert_map: HashMap<[u8; 12], u32> = HashMap::with_capacity(num_triangles / 2);
        let mut unique_verts: Vec<[f32; 3]> = Vec::with_capacity(num_triangles / 2);
        let mut connectivity: Vec<u32> = Vec::with_capacity(num_triangles * 3);

        let mut actual_normals: Vec<[f32; 3]> = Vec::with_capacity(num_triangles);
        let mut attributes: Vec<u16> = Vec::with_capacity(num_triangles);

        for t in 0..num_triangles {
            let offset = 84 + t * 50;
            // Normal
            let nx = f32::from_le_bytes(raw[offset..offset + 4].try_into().unwrap());
            let ny = f32::from_le_bytes(raw[offset + 4..offset + 8].try_into().unwrap());
            let nz = f32::from_le_bytes(raw[offset + 8..offset + 12].try_into().unwrap());
            actual_normals.push([nx, ny, nz]);

            // Vertices
            for v_idx in 0..3 {
                let v_offset = offset + 12 + v_idx * 12;
                let mut v_bytes = [0u8; 12];
                v_bytes.copy_from_slice(&raw[v_offset..v_offset + 12]);

                let id = if let Some(&id) = vert_map.get(&v_bytes) {
                    id
                } else {
                    let id = unique_verts.len() as u32;
                    vert_map.insert(v_bytes, id);
                    let vx = f32::from_le_bytes(v_bytes[0..4].try_into().unwrap());
                    let vy = f32::from_le_bytes(v_bytes[4..8].try_into().unwrap());
                    let vz = f32::from_le_bytes(v_bytes[8..12].try_into().unwrap());
                    unique_verts.push([vx, vy, vz]);
                    id
                };
                connectivity.push(id);
            }

            // Attribute
            let attr = u16::from_le_bytes(raw[offset + 48..offset + 50].try_into().unwrap());
            attributes.push(attr);
        }

        let num_unique_verts = unique_verts.len();

        // 2. Predict normals from vertices & compute XOR bit residuals
        let mut norm_diffs = Vec::with_capacity(num_triangles * 3);
        for t in 0..num_triangles {
            let i0 = connectivity[t * 3] as usize;
            let i1 = connectivity[t * 3 + 1] as usize;
            let i2 = connectivity[t * 3 + 2] as usize;

            let calc = Self::compute_unit_normal(unique_verts[i0], unique_verts[i1], unique_verts[i2]);
            let act = actual_normals[t];

            norm_diffs.push(act[0].to_bits() ^ calc[0].to_bits());
            norm_diffs.push(act[1].to_bits() ^ calc[1].to_bits());
            norm_diffs.push(act[2].to_bits() ^ calc[2].to_bits());
        }

        // 3. Coordinate prediction (spatial XOR delta) + bit shuffle
        let mut coord_u32s = Vec::with_capacity(num_unique_verts * 3);
        let mut last_vx = 0u32;
        let mut last_vy = 0u32;
        let mut last_vz = 0u32;

        for v in &unique_verts {
            let cur_vx = v[0].to_bits();
            let cur_vy = v[1].to_bits();
            let cur_vz = v[2].to_bits();

            coord_u32s.push(cur_vx ^ last_vx);
            coord_u32s.push(cur_vy ^ last_vy);
            coord_u32s.push(cur_vz ^ last_vz);

            last_vx = cur_vx;
            last_vy = cur_vy;
            last_vz = cur_vz;
        }

        let shuffled_coords = Self::bit_shuffle_u32(&coord_u32s);
        let shuffled_norms = Self::bit_shuffle_u32(&norm_diffs);

        // 4. Connectivity delta encoding
        let mut conn_deltas = Vec::with_capacity(connectivity.len() * 4);
        let mut last_c = 0i64;
        for &c in &connectivity {
            let delta = c as i64 - last_c;
            last_c = c as i64;
            let zz = if delta >= 0 { (delta * 2) as u64 } else { ((-delta * 2) - 1) as u64 };
            let mut val = zz;
            while val >= 0x80 {
                conn_deltas.push(((val & 0x7F) | 0x80) as u8);
                val >>= 7;
            }
            conn_deltas.push((val & 0x7F) as u8);
        }

        // 5. Attributes bytes
        let attr_bytes: &[u8] = bytemuck_cast_u16_to_u8(&attributes);

        // Assemble unified stream
        let mut stream = Vec::with_capacity(96 + shuffled_coords.len() + conn_deltas.len() + shuffled_norms.len() + attr_bytes.len());
        stream.extend_from_slice(b"STL1");
        stream.extend_from_slice(&(num_triangles as u32).to_le_bytes());
        stream.extend_from_slice(&(num_unique_verts as u32).to_le_bytes());
        stream.extend_from_slice(header_80);

        stream.extend_from_slice(&(shuffled_coords.len() as u32).to_le_bytes());
        stream.extend_from_slice(&shuffled_coords);

        stream.extend_from_slice(&(conn_deltas.len() as u32).to_le_bytes());
        stream.extend_from_slice(&conn_deltas);

        stream.extend_from_slice(&(shuffled_norms.len() as u32).to_le_bytes());
        stream.extend_from_slice(&shuffled_norms);

        stream.extend_from_slice(&(attr_bytes.len() as u32).to_le_bytes());
        stream.extend_from_slice(attr_bytes);

        Ok(stream)
    }

    /// Reconstruct binary STL from pure transformed stream.
    pub fn untransform_binary_stl_stream(stream: &[u8]) -> Result<Vec<u8>, String> {
        if stream.len() < 92 || &stream[0..4] != b"STL1" {
            return Err("Invalid STL transformed stream header".to_string());
        }
        let num_triangles = u32::from_le_bytes(stream[4..8].try_into().unwrap()) as usize;
        let num_unique_verts = u32::from_le_bytes(stream[8..12].try_into().unwrap()) as usize;
        let header_80 = &stream[12..92];

        let mut offset = 92;
        let check_bound = |off: usize, len: usize, total: usize| -> Result<(), String> {
            if off + len > total { Err("Corrupted stream slice bounds".to_string()) } else { Ok(()) }
        };

        check_bound(offset, 4, stream.len())?;
        let len_coords = u32::from_le_bytes(stream[offset..offset + 4].try_into().unwrap()) as usize;
        offset += 4;
        check_bound(offset, len_coords, stream.len())?;
        let shuffled_coords = &stream[offset..offset + len_coords];
        offset += len_coords;

        check_bound(offset, 4, stream.len())?;
        let len_conn = u32::from_le_bytes(stream[offset..offset + 4].try_into().unwrap()) as usize;
        offset += 4;
        check_bound(offset, len_conn, stream.len())?;
        let conn_deltas = &stream[offset..offset + len_conn];
        offset += len_conn;

        check_bound(offset, 4, stream.len())?;
        let len_norms = u32::from_le_bytes(stream[offset..offset + 4].try_into().unwrap()) as usize;
        offset += 4;
        check_bound(offset, len_norms, stream.len())?;
        let shuffled_norms = &stream[offset..offset + len_norms];
        offset += len_norms;

        check_bound(offset, 4, stream.len())?;
        let len_attrs = u32::from_le_bytes(stream[offset..offset + 4].try_into().unwrap()) as usize;
        offset += 4;
        check_bound(offset, len_attrs, stream.len())?;
        let attr_bytes = &stream[offset..offset + len_attrs];

        // 2. Invert coordinate unshuffle & XOR prediction
        let coord_u32s = Self::bit_unshuffle_u32(shuffled_coords, num_unique_verts * 3);
        let mut unique_verts: Vec<[f32; 3]> = Vec::with_capacity(num_unique_verts);
        let mut last_vx = 0u32;
        let mut last_vy = 0u32;
        let mut last_vz = 0u32;

        for v_idx in 0..num_unique_verts {
            let dx = coord_u32s[v_idx * 3];
            let dy = coord_u32s[v_idx * 3 + 1];
            let dz = coord_u32s[v_idx * 3 + 2];

            let cur_vx = dx ^ last_vx;
            let cur_vy = dy ^ last_vy;
            let cur_vz = dz ^ last_vz;

            unique_verts.push([f32::from_bits(cur_vx), f32::from_bits(cur_vy), f32::from_bits(cur_vz)]);

            last_vx = cur_vx;
            last_vy = cur_vy;
            last_vz = cur_vz;
        }

        // 3. Invert connectivity varints & deltas
        let mut connectivity: Vec<u32> = Vec::with_capacity(num_triangles * 3);
        let mut delta_idx = 0;
        let mut last_c = 0i64;

        while connectivity.len() < num_triangles * 3 {
            let mut zz: u64 = 0;
            let mut shift = 0;
            loop {
                if delta_idx >= conn_deltas.len() {
                    return Err("Connectivity deltas buffer truncated".to_string());
                }
                let b = conn_deltas[delta_idx] as u64;
                delta_idx += 1;
                zz |= (b & 0x7F) << shift;
                if (b & 0x80) == 0 {
                    break;
                }
                shift += 7;
            }
            let delta = if (zz & 1) == 0 {
                (zz >> 1) as i64
            } else {
                -(((zz + 1) >> 1) as i64)
            };
            let c = last_c + delta;
            last_c = c;
            connectivity.push(c as u32);
        }

        // 4. Invert normal unshuffle & XOR prediction
        let norm_diffs = Self::bit_unshuffle_u32(shuffled_norms, num_triangles * 3);
        let mut actual_normals: Vec<[f32; 3]> = Vec::with_capacity(num_triangles);

        for t in 0..num_triangles {
            let i0 = connectivity[t * 3] as usize;
            let i1 = connectivity[t * 3 + 1] as usize;
            let i2 = connectivity[t * 3 + 2] as usize;

            let calc = Self::compute_unit_normal(unique_verts[i0], unique_verts[i1], unique_verts[i2]);

            let dnx = norm_diffs[t * 3];
            let dny = norm_diffs[t * 3 + 1];
            let dnz = norm_diffs[t * 3 + 2];

            let act_x = f32::from_bits(dnx ^ calc[0].to_bits());
            let act_y = f32::from_bits(dny ^ calc[1].to_bits());
            let act_z = f32::from_bits(dnz ^ calc[2].to_bits());

            actual_normals.push([act_x, act_y, act_z]);
        }

        let attributes = bytemuck_cast_u8_to_u16(attr_bytes);

        // 5. Assemble exact original binary STL
        let total_size = 84 + num_triangles * 50;
        let mut out = Vec::with_capacity(total_size);
        out.extend_from_slice(header_80);
        out.extend_from_slice(&(num_triangles as u32).to_le_bytes());

        for t in 0..num_triangles {
            // Normal (12B)
            out.extend_from_slice(&actual_normals[t][0].to_le_bytes());
            out.extend_from_slice(&actual_normals[t][1].to_le_bytes());
            out.extend_from_slice(&actual_normals[t][2].to_le_bytes());

            // 3 Vertices (36B)
            for v_idx in 0..3 {
                let v = unique_verts[connectivity[t * 3 + v_idx] as usize];
                out.extend_from_slice(&v[0].to_le_bytes());
                out.extend_from_slice(&v[1].to_le_bytes());
                out.extend_from_slice(&v[2].to_le_bytes());
            }

            // Attribute (2B)
            out.extend_from_slice(&attributes[t].to_le_bytes());
        }

        Ok(out)
    }
}

// Zero-copy byte casting helpers
fn bytemuck_cast_u32_to_u8(slice: &[u32]) -> &[u8] {
    unsafe {
        std::slice::from_raw_parts(slice.as_ptr() as *const u8, slice.len() * 4)
    }
}

fn bytemuck_cast_u8_to_u32(slice: &[u8]) -> Vec<u32> {
    let mut out = vec![0u32; slice.len() / 4];
    unsafe {
        std::ptr::copy_nonoverlapping(slice.as_ptr(), out.as_mut_ptr() as *mut u8, slice.len());
    }
    out
}

fn bytemuck_cast_u16_to_u8(slice: &[u16]) -> &[u8] {
    unsafe {
        std::slice::from_raw_parts(slice.as_ptr() as *const u8, slice.len() * 2)
    }
}

fn bytemuck_cast_u8_to_u16(slice: &[u8]) -> Vec<u16> {
    let mut out = vec![0u16; slice.len() / 2];
    unsafe {
        std::ptr::copy_nonoverlapping(slice.as_ptr(), out.as_mut_ptr() as *mut u8, slice.len());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_stl_exact_roundtrip() {
        // Construct a synthetic 4-triangle pyramid
        let mut raw = Vec::new();
        raw.extend_from_slice(&[0x41u8; 80]); // header
        raw.extend_from_slice(&(4u32).to_le_bytes()); // 4 triangles

        let verts = [
            [0.0f32, 0.0f32, 0.0f32],
            [1.0f32, 0.0f32, 0.0f32],
            [0.5f32, 1.0f32, 0.0f32],
            [0.5f32, 0.5f32, 1.0f32],
        ];

        let faces = [
            [0, 1, 2],
            [0, 1, 3],
            [1, 2, 3],
            [2, 0, 3],
        ];

        for f in &faces {
            let n = StlCodec::compute_unit_normal(verts[f[0]], verts[f[1]], verts[f[2]]);
            // Normal
            raw.extend_from_slice(&n[0].to_le_bytes());
            raw.extend_from_slice(&n[1].to_le_bytes());
            raw.extend_from_slice(&n[2].to_le_bytes());
            // Vertices
            for &vi in f {
                raw.extend_from_slice(&verts[vi][0].to_le_bytes());
                raw.extend_from_slice(&verts[vi][1].to_le_bytes());
                raw.extend_from_slice(&verts[vi][2].to_le_bytes());
            }
            raw.extend_from_slice(&0u16.to_le_bytes()); // attr
        }

        let (payload, num_t, num_v) = StlCodec::compress_binary_stl(&raw).unwrap();
        let recon = StlCodec::decompress_binary_stl(&payload, num_t as usize, num_v as usize).unwrap();

        assert_eq!(raw.len(), recon.len());
        assert_eq!(raw, recon, "Exact binary equality failed on STL roundtrip!");

        // Also test pure stream transform
        let stream = StlCodec::transform_binary_stl_stream(&raw).unwrap();
        let recon_stream = StlCodec::untransform_binary_stl_stream(&stream).unwrap();
        assert_eq!(raw, recon_stream, "Exact binary equality failed on pure stream STL roundtrip!");
    }
}

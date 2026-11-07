//! DMC 7.0 Reversible Container Opener & Deflate Normalization Engine.
//! Opens ZIP, DOCX, XLSX, PPTX, GZ, PNG, and PDF containers, decompresses inner
//! Deflate streams for solid multi-file compression, and guarantees 100% bit-exact
//! reconstruction down to the single bit.

use crate::error::DmcError;
use std::io::Read;

pub const CONTAINER_TYPE_ZIP: u8 = 1;
pub const CONTAINER_TYPE_GZIP: u8 = 2;
pub const CONTAINER_TYPE_PNG: u8 = 3;
pub const CONTAINER_TYPE_PDF: u8 = 4;

unsafe extern "C" fn zalloc_cb(_opaque: *mut std::ffi::c_void, items: u32, size: u32) -> *mut std::ffi::c_void {
    let sz = items as usize * size as usize;
    unsafe {
        let layout = std::alloc::Layout::from_size_align_unchecked(sz + 16, 16);
        let ptr = std::alloc::alloc(layout);
        if ptr.is_null() {
            return std::ptr::null_mut();
        }
        *(ptr as *mut usize) = sz;
        ptr.add(16) as *mut std::ffi::c_void
    }
}

unsafe extern "C" fn zfree_cb(_opaque: *mut std::ffi::c_void, address: *mut std::ffi::c_void) {
    if !address.is_null() {
        unsafe {
            let ptr = (address as *mut u8).sub(16);
            let sz = *(ptr as *mut usize);
            let layout = std::alloc::Layout::from_size_align_unchecked(sz + 16, 16);
            std::alloc::dealloc(ptr, layout);
        }
    }
}

/// Decompresses a raw Deflate stream (window_bits = -15, no zlib header/trailer).
pub fn inflate_raw(data: &[u8]) -> Result<Vec<u8>, DmcError> {
    let mut decoder = flate2::read::DeflateDecoder::new(data);
    let mut out = Vec::new();
    decoder.read_to_end(&mut out).map_err(|e| DmcError::CorruptPayload(e.to_string()))?;
    Ok(out)
}

/// Compresses data into a raw Deflate stream with specific zlib parameters (window_bits = -15).
pub fn deflate_raw(data: &[u8], level: i32, mem_level: i32, strategy: i32) -> Result<Vec<u8>, DmcError> {
    let mut dest = vec![0u8; data.len() + 1024 + data.len() / 8];
    let mut stream = libz_sys::z_stream {
        next_in: data.as_ptr() as *mut u8,
        avail_in: data.len() as u32,
        total_in: 0,
        next_out: dest.as_mut_ptr(),
        avail_out: dest.len() as u32,
        total_out: 0,
        msg: std::ptr::null_mut(),
        state: std::ptr::null_mut(),
        zalloc: zalloc_cb,
        zfree: zfree_cb,
        opaque: std::ptr::null_mut(),
        data_type: 0,
        adler: 0,
        reserved: 0,
    };

    let ver = unsafe { libz_sys::zlibVersion() };
    let ret = unsafe {
        libz_sys::deflateInit2_(
            &mut stream,
            level,
            libz_sys::Z_DEFLATED,
            -15, // Raw Deflate: negative window_bits disables zlib header and adler32
            mem_level,
            strategy,
            ver,
            std::mem::size_of::<libz_sys::z_stream>() as i32,
        )
    };

    if ret != libz_sys::Z_OK {
        return Err(DmcError::CorruptPayload("deflateInit2_ failed".to_string()));
    }

    let ret = unsafe { libz_sys::deflate(&mut stream, libz_sys::Z_FINISH) };
    let comp_len = stream.total_out as usize;
    unsafe { libz_sys::deflateEnd(&mut stream) };

    if ret != libz_sys::Z_STREAM_END {
        return Err(DmcError::CorruptPayload("deflate finish failed".to_string()));
    }

    dest.truncate(comp_len);
    Ok(dest)
}

/// Searches standard zlib parameter space for an exact bit-for-bit match.
pub fn find_exact_deflate_match(
    uncompressed: &[u8],
    target_compressed: &[u8],
) -> Option<(i32, i32, i32)> {
    let levels = [6, 9, 1, 4, 2, 3, 5, 7, 8];
    let mem_levels = [8, 9, 7];
    let strategies = [0, 1, 2];

    for &lvl in &levels {
        for &mem in &mem_levels {
            for &strat in &strategies {
                if let Ok(comp) = deflate_raw(uncompressed, lvl, mem, strat) {
                    if comp == target_compressed {
                        return Some((lvl, mem, strat));
                    }
                }
            }
        }
    }
    None
}

/// Computes run-length encoded XOR difference patch between two byte slices.
pub fn create_diff_patch(orig: &[u8], generated: &[u8]) -> Vec<u8> {
    let mut patch = Vec::new();
    let min_len = orig.len().min(generated.len());
    let mut diffs: Vec<(usize, u8)> = Vec::new();

    for i in 0..min_len {
        let x = orig[i] ^ generated[i];
        if x != 0 {
            diffs.push((i, x));
        }
    }

    patch.extend_from_slice(&(orig.len() as u32).to_le_bytes());
    patch.extend_from_slice(&(diffs.len() as u32).to_le_bytes());
    for (pos, val) in diffs {
        patch.extend_from_slice(&(pos as u32).to_le_bytes());
        patch.push(val);
    }

    if orig.len() > generated.len() {
        let extra = &orig[generated.len()..];
        patch.extend_from_slice(&(extra.len() as u32).to_le_bytes());
        patch.extend_from_slice(extra);
    } else {
        patch.extend_from_slice(&0u32.to_le_bytes());
    }

    patch
}

/// Applies a difference patch to restore the exact original bytes.
pub fn apply_diff_patch(generated: &[u8], patch: &[u8]) -> Result<Vec<u8>, DmcError> {
    if patch.len() < 8 {
        return Err(DmcError::CorruptPayload("Truncated patch".to_string()));
    }
    let orig_len = u32::from_le_bytes([patch[0], patch[1], patch[2], patch[3]]) as usize;
    let diff_count = u32::from_le_bytes([patch[4], patch[5], patch[6], patch[7]]) as usize;

    let mut out = vec![0u8; orig_len];
    let copy_len = orig_len.min(generated.len());
    out[..copy_len].copy_from_slice(&generated[..copy_len]);

    let mut offset = 8;
    for _ in 0..diff_count {
        if offset + 5 > patch.len() {
            return Err(DmcError::CorruptPayload("Corrupt diff record in patch".to_string()));
        }
        let pos = u32::from_le_bytes([patch[offset], patch[offset+1], patch[offset+2], patch[offset+3]]) as usize;
        let val = patch[offset + 4];
        offset += 5;
        if pos < out.len() {
            out[pos] ^= val;
        }
    }

    if offset + 4 <= patch.len() {
        let extra_len = u32::from_le_bytes([patch[offset], patch[offset+1], patch[offset+2], patch[offset+3]]) as usize;
        offset += 4;
        if extra_len > 0 && offset + extra_len <= patch.len() {
            let start = generated.len();
            if start + extra_len <= out.len() {
                out[start..start + extra_len].copy_from_slice(&patch[offset..offset + extra_len]);
            }
        }
    }

    Ok(out)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeflateMemberInfo {
    pub offset_in_container: usize,
    pub compressed_size: usize,
    pub uncompressed_size: usize,
    pub level: i32,
    pub mem_level: i32,
    pub strategy: i32,
    pub patch: Option<Vec<u8>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContainerOpenResult {
    pub container_type: u8,
    pub skeleton: Vec<u8>,
    pub members_info: Vec<DeflateMemberInfo>,
    pub uncompressed_streams: Vec<Vec<u8>>,
}

impl ContainerOpenResult {
    /// Serializes metadata (skeleton and members info) into a binary header block.
    pub fn serialize_recipe(&self) -> Vec<u8> {
        let mut out = Vec::new();
        out.push(self.container_type);
        out.extend_from_slice(&(self.skeleton.len() as u32).to_le_bytes());
        out.extend_from_slice(&self.skeleton);
        out.extend_from_slice(&(self.members_info.len() as u32).to_le_bytes());
        for m in &self.members_info {
            out.extend_from_slice(&(m.offset_in_container as u64).to_le_bytes());
            out.extend_from_slice(&(m.compressed_size as u32).to_le_bytes());
            out.extend_from_slice(&(m.uncompressed_size as u32).to_le_bytes());
            out.push(m.level as u8);
            out.push(m.mem_level as u8);
            out.push(m.strategy as u8);
            if let Some(p) = &m.patch {
                out.extend_from_slice(&(p.len() as u32).to_le_bytes());
                out.extend_from_slice(p);
            } else {
                out.extend_from_slice(&0u32.to_le_bytes());
            }
        }
        out
    }

    /// Deserializes recipe from binary header block.
    pub fn deserialize_recipe(data: &[u8]) -> Result<(Self, usize), DmcError> {
        if data.len() < 5 {
            return Err(DmcError::CorruptPayload("Truncated container recipe".to_string()));
        }
        let container_type = data[0];
        let skel_len = u32::from_le_bytes([data[1], data[2], data[3], data[4]]) as usize;
        let mut offset = 5;
        if data.len() < offset + skel_len + 4 {
            return Err(DmcError::CorruptPayload("Truncated skeleton".to_string()));
        }
        let skeleton = data[offset..offset + skel_len].to_vec();
        offset += skel_len;

        let num_members = u32::from_le_bytes([data[offset], data[offset+1], data[offset+2], data[offset+3]]) as usize;
        offset += 4;

        let mut members_info = Vec::with_capacity(num_members);
        for _ in 0..num_members {
            if data.len() < offset + 8 + 4 + 4 + 3 + 4 {
                return Err(DmcError::CorruptPayload("Truncated member info".to_string()));
            }
            let offset_in_container = u64::from_le_bytes([
                data[offset], data[offset+1], data[offset+2], data[offset+3],
                data[offset+4], data[offset+5], data[offset+6], data[offset+7]
            ]) as usize;
            offset += 8;

            let compressed_size = u32::from_le_bytes([data[offset], data[offset+1], data[offset+2], data[offset+3]]) as usize;
            offset += 4;

            let uncompressed_size = u32::from_le_bytes([data[offset], data[offset+1], data[offset+2], data[offset+3]]) as usize;
            offset += 4;

            let level = data[offset] as i32;
            let mem_level = data[offset + 1] as i32;
            let strategy = data[offset + 2] as i32;
            offset += 3;

            let patch_len = u32::from_le_bytes([data[offset], data[offset+1], data[offset+2], data[offset+3]]) as usize;
            offset += 4;

            let patch = if patch_len > 0 {
                if data.len() < offset + patch_len {
                    return Err(DmcError::CorruptPayload("Truncated member patch".to_string()));
                }
                let p = data[offset..offset + patch_len].to_vec();
                offset += patch_len;
                Some(p)
            } else {
                None
            };

            members_info.push(DeflateMemberInfo {
                offset_in_container,
                compressed_size,
                uncompressed_size,
                level,
                mem_level,
                strategy,
                patch,
            });
        }

        Ok((Self {
            container_type,
            skeleton,
            members_info,
            uncompressed_streams: Vec::new(),
        }, offset))
    }
}

/// Opens a ZIP / DOCX / XLSX / PPTX / JAR / APK container, extracting all Deflate payloads.
pub fn open_zip_container(data: &[u8]) -> Result<ContainerOpenResult, DmcError> {
    if data.len() < 22 || !data.starts_with(b"PK\x03\x04") {
        return Err(DmcError::CorruptPayload("Not a ZIP container".to_string()));
    }

    // Find EOCD by scanning backwards from end (up to 65557 bytes)
    let search_len = data.len().min(65557);
    let search_start = data.len() - search_len;
    let mut eocd_offset = None;
    for i in (search_start..=data.len() - 22).rev() {
        if &data[i..i+4] == b"PK\x05\x06" {
            eocd_offset = Some(i);
            break;
        }
    }

    let eocd_pos = match eocd_offset {
        Some(pos) => pos,
        None => return Err(DmcError::CorruptPayload("ZIP EOCD not found".to_string())),
    };

    let cd_size = u32::from_le_bytes([data[eocd_pos+12], data[eocd_pos+13], data[eocd_pos+14], data[eocd_pos+15]]) as usize;
    let cd_offset = u32::from_le_bytes([data[eocd_pos+16], data[eocd_pos+17], data[eocd_pos+18], data[eocd_pos+19]]) as usize;

    if cd_offset + cd_size > data.len() {
        return Err(DmcError::CorruptPayload("ZIP Central Directory out of bounds".to_string()));
    }

    let mut members_info = Vec::new();
    let mut uncompressed_streams = Vec::new();
    let mut skeleton = data.to_vec();

    let mut pos = cd_offset;
    while pos + 46 <= cd_offset + cd_size && &data[pos..pos+4] == b"PK\x01\x02" {
        let method = u16::from_le_bytes([data[pos+10], data[pos+11]]);
        let comp_size = u32::from_le_bytes([data[pos+20], data[pos+21], data[pos+22], data[pos+23]]) as usize;
        let uncomp_size = u32::from_le_bytes([data[pos+24], data[pos+25], data[pos+26], data[pos+27]]) as usize;
        let fn_len = u16::from_le_bytes([data[pos+28], data[pos+29]]) as usize;
        let ex_len = u16::from_le_bytes([data[pos+30], data[pos+31]]) as usize;
        let com_len = u16::from_le_bytes([data[pos+32], data[pos+33]]) as usize;
        let lh_offset = u32::from_le_bytes([data[pos+42], data[pos+43], data[pos+44], data[pos+45]]) as usize;

        if lh_offset + 30 <= data.len() && &data[lh_offset..lh_offset+4] == b"PK\x03\x04" {
            let lh_fn_len = u16::from_le_bytes([data[lh_offset+26], data[lh_offset+27]]) as usize;
            let lh_ex_len = u16::from_le_bytes([data[lh_offset+28], data[lh_offset+29]]) as usize;
            let payload_offset = lh_offset + 30 + lh_fn_len + lh_ex_len;

            if method == 8 && comp_size > 0 && payload_offset + comp_size <= data.len() {
                let comp_slice = &data[payload_offset..payload_offset + comp_size];
                if let Ok(uncomp) = inflate_raw(comp_slice) {
                    if uncomp.len() == uncomp_size {
                        let matched = find_exact_deflate_match(&uncomp, comp_slice);
                        let (level, mem_level, strategy, patch) = match matched {
                            Some((lvl, mem, strat)) => (lvl, mem, strat, None),
                            None => {
                                // Default to level 6, compute minimal diff patch
                                let generated = deflate_raw(&uncomp, 6, 8, 0).unwrap_or_default();
                                let p = create_diff_patch(comp_slice, &generated);
                                if p.len() < comp_slice.len() {
                                    (6, 8, 0, Some(p))
                                } else {
                                    // Patch too large: leave untouched in skeleton
                                    pos += 46 + fn_len + ex_len + com_len;
                                    continue;
                                }
                            }
                        };

                        members_info.push(DeflateMemberInfo {
                            offset_in_container: payload_offset,
                            compressed_size: comp_size,
                            uncompressed_size: uncomp_size,
                            level,
                            mem_level,
                            strategy,
                            patch,
                        });
                        uncompressed_streams.push(uncomp);

                        // Clear payload in skeleton
                        for b in &mut skeleton[payload_offset..payload_offset + comp_size] {
                            *b = 0;
                        }
                    }
                }
            }
        }

        pos += 46 + fn_len + ex_len + com_len;
    }

    if members_info.is_empty() {
        return Err(DmcError::CorruptPayload("No compressible Deflate streams in ZIP".to_string()));
    }

    Ok(ContainerOpenResult {
        container_type: CONTAINER_TYPE_ZIP,
        skeleton,
        members_info,
        uncompressed_streams,
    })
}

/// Reconstructs exact original ZIP/DOCX container from skeleton and uncompressed streams.
pub fn reconstruct_zip_container(res: &ContainerOpenResult) -> Result<Vec<u8>, DmcError> {
    if res.members_info.len() != res.uncompressed_streams.len() {
        return Err(DmcError::CorruptPayload("Mismatched member count in reconstruction".to_string()));
    }

    let mut out = res.skeleton.clone();
    for (info, uncomp) in res.members_info.iter().zip(res.uncompressed_streams.iter()) {
        let generated = deflate_raw(uncomp, info.level, info.mem_level, info.strategy)?;
        let final_comp = if let Some(p) = &info.patch {
            apply_diff_patch(&generated, p)?
        } else {
            generated
        };

        if final_comp.len() != info.compressed_size {
            return Err(DmcError::CorruptPayload("Reconstructed compressed size mismatch".to_string()));
        }

        let start = info.offset_in_container;
        let end = start + info.compressed_size;
        if end > out.len() {
            return Err(DmcError::CorruptPayload("Member out of skeleton bounds".to_string()));
        }
        out[start..end].copy_from_slice(&final_comp);
    }

    Ok(out)
}

/// Opens a Gzip container (`.gz`), extracting the uncompressed payload.
pub fn open_gzip_container(data: &[u8]) -> Result<ContainerOpenResult, DmcError> {
    if data.len() < 18 || data[0] != 0x1F || data[1] != 0x8B || data[2] != 0x08 {
        return Err(DmcError::CorruptPayload("Not a Gzip stream".to_string()));
    }

    let flg = data[3];
    let mut header_end = 10;

    if (flg & 0x04) != 0 { // FEXTRA
        if header_end + 2 > data.len() { return Err(DmcError::CorruptPayload("Truncated GZ extra".to_string())); }
        let xlen = u16::from_le_bytes([data[header_end], data[header_end+1]]) as usize;
        header_end += 2 + xlen;
    }
    if (flg & 0x08) != 0 { // FNAME
        while header_end < data.len() && data[header_end] != 0 { header_end += 1; }
        header_end += 1; // skip null
    }
    if (flg & 0x10) != 0 { // FCOMMENT
        while header_end < data.len() && data[header_end] != 0 { header_end += 1; }
        header_end += 1; // skip null
    }
    if (flg & 0x02) != 0 { // FHCRC
        header_end += 2;
    }

    if header_end + 8 > data.len() {
        return Err(DmcError::CorruptPayload("Truncated GZ payload".to_string()));
    }

    let payload_offset = header_end;
    let payload_len = data.len() - header_end - 8;
    let comp_slice = &data[payload_offset..payload_offset + payload_len];

    let uncomp = inflate_raw(comp_slice)?;
    let matched = find_exact_deflate_match(&uncomp, comp_slice);
    let (level, mem_level, strategy, patch) = match matched {
        Some((lvl, mem, strat)) => (lvl, mem, strat, None),
        None => {
            let generated = deflate_raw(&uncomp, 6, 8, 0).unwrap_or_default();
            let p = create_diff_patch(comp_slice, &generated);
            (6, 8, 0, Some(p))
        }
    };

    let mut skeleton = data.to_vec();
    for b in &mut skeleton[payload_offset..payload_offset + payload_len] {
        *b = 0;
    }

    let member_info = DeflateMemberInfo {
        offset_in_container: payload_offset,
        compressed_size: payload_len,
        uncompressed_size: uncomp.len(),
        level,
        mem_level,
        strategy,
        patch,
    };

    Ok(ContainerOpenResult {
        container_type: CONTAINER_TYPE_GZIP,
        skeleton,
        members_info: vec![member_info],
        uncompressed_streams: vec![uncomp],
    })
}

/// Reconstructs exact original Gzip container.
pub fn reconstruct_gzip_container(res: &ContainerOpenResult) -> Result<Vec<u8>, DmcError> {
    reconstruct_zip_container(res)
}

/// Decompresses standard RFC 1950 zlib wrapper stream.
pub fn inflate_zlib(data: &[u8]) -> Result<Vec<u8>, DmcError> {
    let mut decoder = flate2::read::ZlibDecoder::new(data);
    let mut out = Vec::new();
    decoder.read_to_end(&mut out).map_err(|e| DmcError::CorruptPayload(e.to_string()))?;
    Ok(out)
}

/// Compresses data into RFC 1950 zlib wrapper stream (window_bits = 15).
pub fn deflate_zlib(data: &[u8], level: i32, mem_level: i32, strategy: i32) -> Result<Vec<u8>, DmcError> {
    let mut dest = vec![0u8; data.len() + 1024 + data.len() / 8];
    let mut stream = libz_sys::z_stream {
        next_in: data.as_ptr() as *mut u8,
        avail_in: data.len() as u32,
        total_in: 0,
        next_out: dest.as_mut_ptr(),
        avail_out: dest.len() as u32,
        total_out: 0,
        msg: std::ptr::null_mut(),
        state: std::ptr::null_mut(),
        zalloc: zalloc_cb,
        zfree: zfree_cb,
        opaque: std::ptr::null_mut(),
        data_type: 0,
        adler: 0,
        reserved: 0,
    };

    let ver = unsafe { libz_sys::zlibVersion() };
    let ret = unsafe {
        libz_sys::deflateInit2_(
            &mut stream,
            level,
            libz_sys::Z_DEFLATED,
            15, // RFC 1950 zlib wrapper
            mem_level,
            strategy,
            ver,
            std::mem::size_of::<libz_sys::z_stream>() as i32,
        )
    };

    if ret != libz_sys::Z_OK {
        return Err(DmcError::CorruptPayload("deflateInit2_ zlib failed".to_string()));
    }

    let ret = unsafe { libz_sys::deflate(&mut stream, libz_sys::Z_FINISH) };
    let comp_len = stream.total_out as usize;
    unsafe { libz_sys::deflateEnd(&mut stream) };

    if ret != libz_sys::Z_STREAM_END {
        return Err(DmcError::CorruptPayload("deflate zlib finish failed".to_string()));
    }

    dest.truncate(comp_len);
    Ok(dest)
}

pub fn find_exact_deflate_zlib_match(
    uncompressed: &[u8],
    target_compressed: &[u8],
) -> Option<(i32, i32, i32)> {
    let levels = [6, 9, 1, 4, 2, 3, 5, 7, 8];
    let mem_levels = [8, 9, 7];
    let strategies = [0, 1, 2];

    for &lvl in &levels {
        for &mem in &mem_levels {
            for &strat in &strategies {
                if let Ok(comp) = deflate_zlib(uncompressed, lvl, mem, strat) {
                    if comp == target_compressed {
                        return Some((lvl, mem, strat));
                    }
                }
            }
        }
    }
    None
}

/// Opens a PDF container, extracting internal FlateDecode streams.
pub fn open_pdf_container(data: &[u8]) -> Result<ContainerOpenResult, DmcError> {
    if !data.starts_with(b"%PDF-") {
        return Err(DmcError::CorruptPayload("Not a PDF file".to_string()));
    }

    let mut members_info = Vec::new();
    let mut uncompressed_streams = Vec::new();
    let mut skeleton = data.to_vec();

    let mut pos = 0;
    while pos < data.len() {
        if let Some(stream_rel) = data[pos..].windows(6).position(|w| w == b"stream") {
            let stream_kw = pos + stream_rel;
            let mut stream_start = stream_kw + 6;
            if stream_start < data.len() && data[stream_start] == b'\r' { stream_start += 1; }
            if stream_start < data.len() && data[stream_start] == b'\n' { stream_start += 1; }

            if let Some(end_rel) = data[stream_start..].windows(9).position(|w| w == b"endstream") {
                let mut stream_end = stream_start + end_rel;
                if stream_end > stream_start && data[stream_end - 1] == b'\n' { stream_end -= 1; }
                if stream_end > stream_start && data[stream_end - 1] == b'\r' { stream_end -= 1; }

                if stream_end > stream_start {
                    let comp_slice = &data[stream_start..stream_end];
                    if let Ok(uncomp) = inflate_zlib(comp_slice) {
                        if !uncomp.is_empty() {
                            let matched = find_exact_deflate_zlib_match(&uncomp, comp_slice);
                            let (level, mem_level, strategy, patch) = match matched {
                                Some((lvl, mem, strat)) => (lvl, mem, strat, None),
                                None => {
                                    let gen_bytes = deflate_zlib(&uncomp, 6, 8, 0).unwrap_or_default();
                                    let p = create_diff_patch(comp_slice, &gen_bytes);
                                    (6, 8, 0, Some(p))
                                }
                            };

                            let comp_size = stream_end - stream_start;
                            members_info.push(DeflateMemberInfo {
                                offset_in_container: stream_start,
                                compressed_size: comp_size,
                                uncompressed_size: uncomp.len(),
                                level,
                                mem_level,
                                strategy,
                                patch,
                            });
                            uncompressed_streams.push(uncomp);

                            for b in &mut skeleton[stream_start..stream_end] {
                                *b = 0;
                            }
                        }
                    }
                }
                pos = stream_start + end_rel + 9;
                continue;
            }
        }
        break;
    }

    if members_info.is_empty() {
        return Err(DmcError::CorruptPayload("No compressible zlib streams in PDF".to_string()));
    }

    Ok(ContainerOpenResult {
        container_type: CONTAINER_TYPE_PDF,
        skeleton,
        members_info,
        uncompressed_streams,
    })
}

/// Reconstructs exact original PDF container from skeleton and uncompressed streams.
pub fn reconstruct_pdf_container(res: &ContainerOpenResult) -> Result<Vec<u8>, DmcError> {
    if res.members_info.len() != res.uncompressed_streams.len() {
        return Err(DmcError::CorruptPayload("Mismatched member count in PDF reconstruction".to_string()));
    }

    let mut out = res.skeleton.clone();
    for (info, uncomp) in res.members_info.iter().zip(res.uncompressed_streams.iter()) {
        let generated = deflate_zlib(uncomp, info.level, info.mem_level, info.strategy)?;
        let final_comp = if let Some(p) = &info.patch {
            apply_diff_patch(&generated, p)?
        } else {
            generated
        };

        if final_comp.len() != info.compressed_size {
            return Err(DmcError::CorruptPayload("Reconstructed PDF compressed stream size mismatch".to_string()));
        }

        let start = info.offset_in_container;
        let end = start + info.compressed_size;
        if end > out.len() {
            return Err(DmcError::CorruptPayload("PDF stream out of skeleton bounds".to_string()));
        }
        out[start..end].copy_from_slice(&final_comp);
    }

    Ok(out)
}

/// Opens a PNG image container, extracting all IDAT chunks as a unified zlib stream.
pub fn open_png_container(data: &[u8]) -> Result<ContainerOpenResult, DmcError> {
    const PNG_SIG: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
    if data.len() < 8 || &data[..8] != PNG_SIG {
        return Err(DmcError::CorruptPayload("Not a PNG file".to_string()));
    }

    let mut skeleton = data.to_vec();
    let mut members_info = Vec::new();
    let mut combined_idat = Vec::new();
    let mut idat_slices = Vec::new();

    let mut pos = 8;
    while pos + 12 <= data.len() {
        let chunk_len = u32::from_be_bytes([data[pos], data[pos+1], data[pos+2], data[pos+3]]) as usize;
        let chunk_type = &data[pos+4..pos+8];
        let data_start = pos + 8;
        let data_end = data_start + chunk_len;
        let crc_end = data_end + 4;
        if crc_end > data.len() {
            return Err(DmcError::CorruptPayload("PNG chunk extends beyond EOF".to_string()));
        }

        if chunk_type == b"IDAT" {
            idat_slices.push((data_start, chunk_len));
            combined_idat.extend_from_slice(&data[data_start..data_end]);
            for b in &mut skeleton[data_start..data_end] {
                *b = 0;
            }
        }

        if chunk_type == b"IEND" {
            break;
        }

        pos = crc_end;
    }

    if combined_idat.is_empty() {
        return Err(DmcError::CorruptPayload("No IDAT chunks in PNG".to_string()));
    }

    let uncomp = inflate_zlib(&combined_idat)?;
    if uncomp.is_empty() {
        return Err(DmcError::CorruptPayload("Empty uncompressed IDAT stream".to_string()));
    }

    let matched = find_exact_deflate_zlib_match(&uncomp, &combined_idat);
    let (level, mem_level, strategy, patch) = match matched {
        Some((lvl, mem, strat)) => (lvl, mem, strat, None),
        None => {
            let gen_bytes = deflate_zlib(&uncomp, 6, 8, 0).unwrap_or_default();
            let p = create_diff_patch(&combined_idat, &gen_bytes);
            (6, 8, 0, Some(p))
        }
    };

    for (i, &(offset, c_len)) in idat_slices.iter().enumerate() {
        if i == 0 {
            members_info.push(DeflateMemberInfo {
                offset_in_container: offset,
                compressed_size: c_len,
                uncompressed_size: uncomp.len(),
                level,
                mem_level,
                strategy,
                patch: patch.clone(),
            });
        } else {
            members_info.push(DeflateMemberInfo {
                offset_in_container: offset,
                compressed_size: c_len,
                uncompressed_size: 0,
                level: 0,
                mem_level: 0,
                strategy: 0,
                patch: None,
            });
        }
    }

    Ok(ContainerOpenResult {
        container_type: CONTAINER_TYPE_PNG,
        skeleton,
        members_info,
        uncompressed_streams: vec![uncomp],
    })
}

/// Reconstructs exact original PNG container from skeleton and uncompressed streams.
pub fn reconstruct_png_container(res: &ContainerOpenResult) -> Result<Vec<u8>, DmcError> {
    if res.uncompressed_streams.is_empty() || res.members_info.is_empty() {
        return Err(DmcError::CorruptPayload("No streams to reconstruct PNG".to_string()));
    }
    let uncomp = &res.uncompressed_streams[0];
    let primary_info = &res.members_info[0];
    let generated = deflate_zlib(uncomp, primary_info.level, primary_info.mem_level, primary_info.strategy)?;
    let final_comp = if let Some(p) = &primary_info.patch {
        apply_diff_patch(&generated, p)?
    } else {
        generated
    };

    let total_expected_len: usize = res.members_info.iter().map(|m| m.compressed_size).sum();
    if final_comp.len() != total_expected_len {
        return Err(DmcError::CorruptPayload("Reconstructed PNG IDAT stream size mismatch".to_string()));
    }

    let mut out = res.skeleton.clone();
    let mut comp_offset = 0;
    for info in &res.members_info {
        let start = info.offset_in_container;
        let end = start + info.compressed_size;
        if end > out.len() {
            return Err(DmcError::CorruptPayload("PNG IDAT out of skeleton bounds".to_string()));
        }
        out[start..end].copy_from_slice(&final_comp[comp_offset..comp_offset + info.compressed_size]);
        comp_offset += info.compressed_size;
    }

    Ok(out)
}

/// Opens a container if format is recognized (ZIP, DOCX, XLSX, PPTX, GZ, PNG, PDF).
pub fn open_container_if_applicable(data: &[u8]) -> Option<ContainerOpenResult> {
    if data.starts_with(b"PK\x03\x04") {
        if let Ok(res) = open_zip_container(data) {
            return Some(res);
        }
    }
    if data.starts_with(b"\x1F\x8B\x08") {
        if let Ok(res) = open_gzip_container(data) {
            return Some(res);
        }
    }
    if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        if let Ok(res) = open_png_container(data) {
            return Some(res);
        }
    }
    if data.starts_with(b"%PDF-") {
        if let Ok(res) = open_pdf_container(data) {
            return Some(res);
        }
    }
    None
}

/// Reconstructs container given its open result and uncompressed streams.
pub fn reconstruct_container(res: &ContainerOpenResult) -> Result<Vec<u8>, DmcError> {
    match res.container_type {
        CONTAINER_TYPE_ZIP | CONTAINER_TYPE_GZIP => reconstruct_zip_container(res),
        CONTAINER_TYPE_PNG => reconstruct_png_container(res),
        CONTAINER_TYPE_PDF => reconstruct_pdf_container(res),
        _ => Err(DmcError::CorruptPayload("Unknown container type".to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_deflate_raw_roundtrip() {
        let raw = b"DMC 7.0 Container Opener test: Repeated XML data <tag>content</tag>";
        let comp = deflate_raw(raw, 6, 8, 0).expect("deflate_raw failed");
        let decomp = inflate_raw(&comp).expect("inflate_raw failed");
        assert_eq!(&decomp[..], &raw[..]);

        let matched = find_exact_deflate_match(raw, &comp);
        assert_eq!(matched, Some((6, 8, 0)));
    }

    #[test]
    fn test_diff_patch_roundtrip() {
        let orig = b"The quick brown fox jumps over the lazy dog";
        let mut altered = orig.to_vec();
        altered[4] = b'Q';
        altered[10] = b'B';

        let patch = create_diff_patch(orig, &altered);
        let restored = apply_diff_patch(&altered, &patch).expect("apply_diff_patch failed");
        assert_eq!(&restored[..], &orig[..]);
    }

    #[test]
    fn test_gzip_container_roundtrip() {
        let raw_payload = b"DMC 7.0 Gzip container test payload with repeating text words words words.";
        let comp_deflate = deflate_raw(raw_payload, 6, 8, 0).unwrap();

        let mut gz = Vec::new();
        gz.extend_from_slice(&[0x1F, 0x8B, 0x08, 0x00]); // magic + deflate + flags
        gz.extend_from_slice(&[0x00, 0x00, 0x00, 0x00]); // mtime
        gz.extend_from_slice(&[0x02, 0x03]); // xfl + os
        gz.extend_from_slice(&comp_deflate);
        let crc = crate::checksum::crc32c(raw_payload); // placeholder crc
        gz.extend_from_slice(&crc.to_le_bytes());
        gz.extend_from_slice(&(raw_payload.len() as u32).to_le_bytes());

        let opened = open_gzip_container(&gz).expect("open_gzip failed");
        assert_eq!(opened.uncompressed_streams.len(), 1);
        assert_eq!(&opened.uncompressed_streams[0][..], &raw_payload[..]);

        let reconstructed = reconstruct_gzip_container(&opened).expect("reconstruct_gzip failed");
        assert_eq!(reconstructed, gz, "Gzip exact byte reconstruction failed!");
    }

    #[test]
    fn test_zip_container_roundtrip() {
        let f1_data = b"File 1: Hello from DMC 7.0 ZIP container test! <w:p>Paragraph 1</w:p>";
        let f2_data = b"File 2: Styles XML definition <w:style w:type=\"paragraph\">Normal</w:style>";
        let f1_comp = deflate_raw(f1_data, 6, 8, 0).unwrap();
        let f2_comp = deflate_raw(f2_data, 6, 8, 0).unwrap();

        let mut zip = Vec::new();
        // File 1 Local Header
        let lh1_offset = zip.len();
        zip.extend_from_slice(b"PK\x03\x04");
        zip.extend_from_slice(&[20, 0, 0, 0, 8, 0, 0, 0, 0, 0]);
        zip.extend_from_slice(&[0x12, 0x34, 0x56, 0x78]); // CRC
        zip.extend_from_slice(&(f1_comp.len() as u32).to_le_bytes());
        zip.extend_from_slice(&(f1_data.len() as u32).to_le_bytes());
        let fn1 = b"doc.xml";
        zip.extend_from_slice(&(fn1.len() as u16).to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes()); // ex_len
        zip.extend_from_slice(fn1);
        zip.extend_from_slice(&f1_comp);

        // File 2 Local Header
        let lh2_offset = zip.len();
        zip.extend_from_slice(b"PK\x03\x04");
        zip.extend_from_slice(&[20, 0, 0, 0, 8, 0, 0, 0, 0, 0]);
        zip.extend_from_slice(&[0x9A, 0xBC, 0xDE, 0xF0]); // CRC
        zip.extend_from_slice(&(f2_comp.len() as u32).to_le_bytes());
        zip.extend_from_slice(&(f2_data.len() as u32).to_le_bytes());
        let fn2 = b"style.xml";
        zip.extend_from_slice(&(fn2.len() as u16).to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes()); // ex_len
        zip.extend_from_slice(fn2);
        zip.extend_from_slice(&f2_comp);

        // Central Directory
        let cd_offset = zip.len();
        // CD 1
        zip.extend_from_slice(b"PK\x01\x02");
        zip.extend_from_slice(&[20, 0, 20, 0, 0, 0, 8, 0, 0, 0, 0, 0]);
        zip.extend_from_slice(&[0x12, 0x34, 0x56, 0x78]);
        zip.extend_from_slice(&(f1_comp.len() as u32).to_le_bytes());
        zip.extend_from_slice(&(f1_data.len() as u32).to_le_bytes());
        zip.extend_from_slice(&(fn1.len() as u16).to_le_bytes());
        zip.extend_from_slice(&[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        zip.extend_from_slice(&(lh1_offset as u32).to_le_bytes());
        zip.extend_from_slice(fn1);

        // CD 2
        zip.extend_from_slice(b"PK\x01\x02");
        zip.extend_from_slice(&[20, 0, 20, 0, 0, 0, 8, 0, 0, 0, 0, 0]);
        zip.extend_from_slice(&[0x9A, 0xBC, 0xDE, 0xF0]);
        zip.extend_from_slice(&(f2_comp.len() as u32).to_le_bytes());
        zip.extend_from_slice(&(f2_data.len() as u32).to_le_bytes());
        zip.extend_from_slice(&(fn2.len() as u16).to_le_bytes());
        zip.extend_from_slice(&[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        zip.extend_from_slice(&(lh2_offset as u32).to_le_bytes());
        zip.extend_from_slice(fn2);

        let cd_size = zip.len() - cd_offset;

        // EOCD
        zip.extend_from_slice(b"PK\x05\x06");
        zip.extend_from_slice(&[0, 0, 0, 0, 2, 0, 2, 0]);
        zip.extend_from_slice(&(cd_size as u32).to_le_bytes());
        zip.extend_from_slice(&(cd_offset as u32).to_le_bytes());
        zip.extend_from_slice(&[0, 0]); // comment_len

        let opened = open_zip_container(&zip).expect("open_zip failed");
        assert_eq!(opened.uncompressed_streams.len(), 2);
        assert_eq!(&opened.uncompressed_streams[0][..], &f1_data[..]);
        assert_eq!(&opened.uncompressed_streams[1][..], &f2_data[..]);

        let reconstructed = reconstruct_zip_container(&opened).expect("reconstruct_zip failed");
        assert_eq!(reconstructed, zip, "ZIP exact byte reconstruction failed!");
    }

    #[test]
    fn test_pdf_container_roundtrip() {
        let raw_stream = b"BT /F1 12 Tf 72 712 Td (DMC 7.0 Lossless PDF Test) Tj ET";
        let comp_stream = deflate_zlib(raw_stream, 6, 8, 0).unwrap();

        let mut pdf = Vec::new();
        pdf.extend_from_slice(b"%PDF-1.4\n1 0 obj\n<< /Length 100 /Filter /FlateDecode >>\nstream\n");
        pdf.extend_from_slice(&comp_stream);
        pdf.extend_from_slice(b"\nendstream\nendobj\nxref\n0 2\n0000000000 65535 f \n0000000009 00000 n \ntrailer\n<< /Size 2 >>\nstartxref\n100\n%%EOF");

        let opened = open_pdf_container(&pdf).expect("open_pdf failed");
        assert_eq!(opened.uncompressed_streams.len(), 1);
        assert_eq!(&opened.uncompressed_streams[0][..], &raw_stream[..]);

        let reconstructed = reconstruct_pdf_container(&opened).expect("reconstruct_pdf failed");
        assert_eq!(reconstructed, pdf, "PDF exact byte reconstruction failed!");
    }

    #[test]
    fn test_png_container_roundtrip() {
        let raw_scanlines = b"\x00\xFF\x00\x00\x00\x00\xFF\x00\x00\x00\x00\xFF"; // 3 scanlines of RGB
        let comp_idat = deflate_zlib(raw_scanlines, 6, 8, 0).unwrap();

        let mut png = Vec::new();
        png.extend_from_slice(b"\x89PNG\r\n\x1a\n");

        // IHDR chunk: 1x3 RGB
        let mut ihdr_data = Vec::new();
        ihdr_data.extend_from_slice(&1u32.to_be_bytes()); // width = 1
        ihdr_data.extend_from_slice(&3u32.to_be_bytes()); // height = 3
        ihdr_data.extend_from_slice(&[8, 2, 0, 0, 0]); // bit_depth=8, color_type=2 (RGB), flate, no filter, no interlace

        png.extend_from_slice(&(ihdr_data.len() as u32).to_be_bytes());
        png.extend_from_slice(b"IHDR");
        png.extend_from_slice(&ihdr_data);
        let mut ihdr_full = b"IHDR".to_vec();
        ihdr_full.extend_from_slice(&ihdr_data);
        let ihdr_crc = unsafe { libz_sys::crc32(0, ihdr_full.as_ptr(), ihdr_full.len() as u32) as u32 };
        png.extend_from_slice(&ihdr_crc.to_be_bytes());

        // IDAT chunk
        png.extend_from_slice(&(comp_idat.len() as u32).to_be_bytes());
        png.extend_from_slice(b"IDAT");
        png.extend_from_slice(&comp_idat);
        let mut idat_full = b"IDAT".to_vec();
        idat_full.extend_from_slice(&comp_idat);
        let idat_crc = unsafe { libz_sys::crc32(0, idat_full.as_ptr(), idat_full.len() as u32) as u32 };
        png.extend_from_slice(&idat_crc.to_be_bytes());

        // IEND chunk
        png.extend_from_slice(&0u32.to_be_bytes());
        png.extend_from_slice(b"IEND");
        let iend_crc = unsafe { libz_sys::crc32(0, b"IEND".as_ptr(), 4) as u32 };
        png.extend_from_slice(&iend_crc.to_be_bytes());

        let opened = open_png_container(&png).expect("open_png failed");
        assert_eq!(opened.uncompressed_streams.len(), 1);
        assert_eq!(&opened.uncompressed_streams[0][..], &raw_scanlines[..]);

        let reconstructed = reconstruct_png_container(&opened).expect("reconstruct_png failed");
        assert_eq!(reconstructed, png, "PNG exact byte reconstruction failed!");
    }
}

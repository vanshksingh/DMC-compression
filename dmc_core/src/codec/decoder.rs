//! DMC Adaptive Multidimensional Lossless Decoder (DMC 3.0).
//! Inverts all reversible transforms and predictors with deterministic exactness.

use crate::format::{DmcHeader, EntropyStrategy, PipelineMode, HEADER_SIZE};
use crate::transforms::color::inverse_color_transform;
use crate::types::{ColorTransformMode, ImageBuffer};
use flate2::read::DeflateDecoder;
use std::io::Read;

pub struct DmcDecoder;

impl DmcDecoder {
    pub fn new() -> Self {
        Self
    }

    /// Decompress Deflate stream into raw byte vector
    fn decompress_stream(compressed: &[u8], expected_len: usize) -> Result<Vec<u8>, String> {
        let mut decoder = DeflateDecoder::new(compressed);
        let mut decompressed = Vec::with_capacity(expected_len);
        decoder
            .read_to_end(&mut decompressed)
            .map_err(|e| format!("Deflate decompression failed: {}", e))?;
        Ok(decompressed)
    }

    /// Unpack sub-byte bit streams into raw indices
    pub fn unpack_indices(packed: &[u8], k: usize, num_pixels: usize) -> Vec<u8> {
        let mut indices = Vec::with_capacity(num_pixels);
        if k <= 2 {
            for &b in packed {
                for i in (0..8).rev() {
                    if indices.len() < num_pixels {
                        indices.push((b >> i) & 1);
                    }
                }
            }
        } else if k <= 4 {
            for &b in packed {
                for i in (0..4).rev() {
                    if indices.len() < num_pixels {
                        indices.push((b >> (i * 2)) & 3);
                    }
                }
            }
        } else if k <= 16 {
            for &b in packed {
                if indices.len() < num_pixels {
                    indices.push((b >> 4) & 0x0F);
                }
                if indices.len() < num_pixels {
                    indices.push(b & 0x0F);
                }
            }
        } else {
            indices.extend_from_slice(&packed[..num_pixels.min(packed.len())]);
        }
        indices
    }

    /// Unfilter a 2D plane (e.g. index map or grayscale channel)
    pub fn unfilter_2d_plane(
        filtered: &[u8],
        width: usize,
        height: usize,
    ) -> Result<Vec<u8>, String> {
        let line_len = width + 1;
        if filtered.len() < height * line_len {
            return Err("Filtered plane buffer truncated".to_string());
        }

        let mut plane = vec![0u8; width * height];

        for y in 0..height {
            let offset = y * line_len;
            let filter_mode = filtered[offset];
            let diff_line = &filtered[offset + 1..offset + line_len];

            for x in 0..width {
                let w = if x > 0 { plane[y * width + (x - 1)] as i32 } else { 0 };
                let n = if y > 0 { plane[(y - 1) * width + x] as i32 } else { w };
                let nw = if x > 0 && y > 0 { plane[(y - 1) * width + (x - 1)] as i32 } else { w };

                let pred = match filter_mode {
                    0 => 0,
                    1 => w,
                    2 => n,
                    3 => (w + n) >> 1,
                    4 => {
                        let p = w + n - nw;
                        let pa = (p - w).abs();
                        let pb = (p - n).abs();
                        let pc = (p - nw).abs();
                        if pa <= pb && pa <= pc {
                            w
                        } else if pb <= pc {
                            n
                        } else {
                            nw
                        }
                    }
                    _ => {
                        // MED
                        if nw >= w.max(n) {
                            w.min(n)
                        } else if nw <= w.min(n) {
                            w.max(n)
                        } else {
                            w + n - nw
                        }
                    }
                };

                let diff = diff_line[x] as i32;
                let orig = (pred + diff) & 0xFF;
                plane[y * width + x] = orig as u8;
            }
        }

        Ok(plane)
    }

    /// Unfilter interleaved multi-channel data
    pub fn unfilter_interleaved(
        filtered: &[u8],
        width: usize,
        height: usize,
        channels: usize,
    ) -> Result<Vec<Vec<i32>>, String> {
        let line_len = width * channels + 1;
        if filtered.len() < height * line_len {
            return Err("Filtered interleaved buffer truncated".to_string());
        }

        let mut planes: Vec<Vec<i32>> = vec![vec![0; width * height]; channels];

        for y in 0..height {
            let offset = y * line_len;
            let filter_mode = filtered[offset];
            let diff_line = &filtered[offset + 1..offset + line_len];

            for x in 0..width {
                for c in 0..channels {
                    let w = if x > 0 { planes[c][y * width + (x - 1)] } else { 0 };
                    let n = if y > 0 { planes[c][(y - 1) * width + x] } else { w };
                    let nw = if x > 0 && y > 0 { planes[c][(y - 1) * width + (x - 1)] } else { w };

                    let pred = match filter_mode {
                        0 => 0,
                        1 => w,
                        2 => n,
                        3 => (w + n) >> 1,
                        4 => {
                            let p = w + n - nw;
                            let pa = (p - w).abs();
                            let pb = (p - n).abs();
                            let pc = (p - nw).abs();
                            if pa <= pb && pa <= pc {
                                w
                            } else if pb <= pc {
                                n
                            } else {
                                nw
                            }
                        }
                        _ => {
                            if nw >= w.max(n) {
                                w.min(n)
                            } else if nw <= w.min(n) {
                                w.max(n)
                            } else {
                                w + n - nw
                            }
                        }
                    };

                    let diff = diff_line[x * channels + c] as i32;
                    let orig = (pred + diff) & 0xFF;
                    planes[c][y * width + x] = orig;
                }
            }
        }

        Ok(planes)
    }

    /// Horizontal block flip helper
    fn hflip_block(block: &[u8], b: usize, ch: usize) -> Vec<u8> {
        let mut out = vec![0u8; block.len()];
        let stride = b * ch;
        for y in 0..b {
            for x in 0..b {
                let src = y * stride + x * ch;
                let dst = y * stride + (b - 1 - x) * ch;
                out[dst..dst + ch].copy_from_slice(&block[src..src + ch]);
            }
        }
        out
    }

    /// Vertical block flip helper
    fn vflip_block(block: &[u8], b: usize, ch: usize) -> Vec<u8> {
        let mut out = vec![0u8; block.len()];
        let stride = b * ch;
        for y in 0..b {
            let src = y * stride;
            let dst = (b - 1 - y) * stride;
            out[dst..dst + stride].copy_from_slice(&block[src..src + stride]);
        }
        out
    }

    /// Put block into planar image buffers
    fn put_block(channels: &mut [Vec<i32>], width: usize, bx: usize, by: usize, b: usize, block: &[u8]) {
        let ch_count = channels.len();
        let mut offset = 0;
        for y in (by * b)..((by + 1) * b) {
            for x in (bx * b)..((bx + 1) * b) {
                for c in 0..ch_count {
                    channels[c][y * width + x] = block[offset] as i32;
                    offset += 1;
                }
            }
        }
    }

    /// Decompress a DMC binary stream into an exact reconstructed ImageBuffer
    pub fn decode(&self, bytes: &[u8]) -> Result<ImageBuffer, String> {
        let header = DmcHeader::from_bytes(bytes)?;
        let width = header.width as usize;
        let height = header.height as usize;
        let channels = header.channels as usize;
        let num_pixels = width * height;

        let payload = &bytes[HEADER_SIZE..];

        let mut recon = ImageBuffer::new(width, height, channels);

        match header.pipeline_mode {
            PipelineMode::Palette => {
                let k = if header.submode == 0 { 256 } else { header.submode as usize };
                let palette_bytes = k * channels;
                if payload.len() < palette_bytes {
                    return Err("Truncated palette table".to_string());
                }

                let mut palette: Vec<Vec<i32>> = Vec::with_capacity(k);
                for i in 0..k {
                    let mut col = Vec::with_capacity(channels);
                    for c in 0..channels {
                        col.push(payload[i * channels + c] as i32);
                    }
                    palette.push(col);
                }

                let comp_indices = &payload[palette_bytes..];

                let index_plane = if header.entropy_strategy == EntropyStrategy::BitPacked {
                    let expected_packed_len = if k <= 2 {
                        (num_pixels + 7) / 8
                    } else if k <= 4 {
                        (num_pixels + 3) / 4
                    } else {
                        (num_pixels + 1) / 2
                    };
                    let decompressed_packed = Self::decompress_stream(comp_indices, expected_packed_len)?;
                    Self::unpack_indices(&decompressed_packed, k, num_pixels)
                } else if header.entropy_strategy == EntropyStrategy::Filtered {
                    let expected_filtered_len = height * (width + 1);
                    let decompressed_filtered = Self::decompress_stream(comp_indices, expected_filtered_len)?;
                    Self::unfilter_2d_plane(&decompressed_filtered, width, height)?
                } else {
                    Self::decompress_stream(comp_indices, num_pixels)?
                };

                for i in 0..num_pixels {
                    let idx = index_plane[i] as usize;
                    if idx >= k {
                        return Err(format!("Corrupt index {} >= palette size {}", idx, k));
                    }
                    for c in 0..channels {
                        recon.data[c][i] = palette[idx][c];
                    }
                }
            }

            PipelineMode::Continuous2D => {
                let expected_filtered_len = height * (width * channels + 1);
                let decompressed_filtered = Self::decompress_stream(payload, expected_filtered_len)?;

                let planes = Self::unfilter_interleaved(&decompressed_filtered, width, height, channels)?;
                recon.data = planes;

                let color_mode = ColorTransformMode::from_u8(header.submode);
                if color_mode != ColorTransformMode::None {
                    inverse_color_transform(&mut recon, color_mode);
                }
            }

            PipelineMode::RecursiveResidual => {
                let is_gcs = (header.submode & 0x01) != 0;
                let is_r2 = (header.submode & 0x02) != 0;

                let expected_len = num_pixels * channels;
                let decompressed = Self::decompress_stream(payload, expected_len)?;

                // De-interleave residual channels
                let mut r_channels = vec![vec![0u8; num_pixels]; channels];
                for i in 0..num_pixels {
                    for c in 0..channels {
                        r_channels[c][i] = decompressed[i * channels + c];
                    }
                }

                // If R2: invert horizontal delta-of-residuals to recover R1
                if is_r2 {
                    for c in 0..channels {
                        for y in 0..height {
                            let mut w = 0i32;
                            for x in 0..width {
                                let diff = r_channels[c][y * width + x] as i32;
                                let r1_val = (w.wrapping_add(diff) & 0xFF) as u8;
                                r_channels[c][y * width + x] = r1_val;
                                w = r1_val as i32;
                            }
                        }
                    }
                }

                // Invert MED prediction on R1 to recover original pixels
                for c in 0..channels {
                    for y in 0..height {
                        for x in 0..width {
                            let w = if x > 0 { recon.data[c][y * width + (x - 1)] } else { 0 };
                            let n = if y > 0 { recon.data[c][(y - 1) * width + x] } else { w };
                            let nw = if x > 0 && y > 0 { recon.data[c][(y - 1) * width + (x - 1)] } else { w };
                            let pred = if nw >= w.max(n) {
                                w.min(n)
                            } else if nw <= w.min(n) {
                                w.max(n)
                            } else {
                                w + n - nw
                            };
                            let diff = r_channels[c][y * width + x] as i32;
                            let orig = (pred + diff) & 0xFF;
                            recon.data[c][y * width + x] = orig;
                        }
                    }
                }

                if is_gcs {
                    inverse_color_transform(&mut recon, ColorTransformMode::Gcs);
                }
            }

            PipelineMode::NonLocalDictionary => {
                let is_compact = (header.submode & 0x80) != 0;
                let block_sz = (header.submode & 0x7F) as usize;
                if block_sz == 0 || width % block_sz != 0 || height % block_sz != 0 {
                    return Err(format!("Invalid NLSD block size {} for {}x{}", block_sz, width, height));
                }

                if payload.len() < 4 {
                    return Err("NLSD payload truncated (missing tokens len)".to_string());
                }

                let tokens_len = u32::from_le_bytes([payload[0], payload[1], payload[2], payload[3]]) as usize;
                if payload.len() < 4 + tokens_len {
                    return Err("NLSD payload truncated (tokens buffer too short)".to_string());
                }

                let comp_tokens = &payload[4..4 + tokens_len];
                let comp_novel = &payload[4 + tokens_len..];

                let num_bx = width / block_sz;
                let num_by = height / block_sz;
                let blk_bytes_len = block_sz * block_sz * channels;
                let mut dict_blocks: Vec<Vec<u8>> = Vec::new();
                let mut novel_offset = 0;

                if is_compact {
                    let decomp_tokens = Self::decompress_stream(comp_tokens, num_bx * num_by)?;
                    let decomp_novel = if !comp_novel.is_empty() {
                        Self::decompress_stream(comp_novel, 0)?
                    } else {
                        Vec::new()
                    };

                    if decomp_tokens.len() < num_bx * num_by {
                        return Err("Decompressed compact tokens buffer truncated".to_string());
                    }

                    for by in 0..num_by {
                        for bx in 0..num_bx {
                            let token = decomp_tokens[by * num_bx + bx] as usize;
                            if token == dict_blocks.len() {
                                // Novel block
                                if novel_offset + blk_bytes_len > decomp_novel.len() {
                                    return Err("Decompressed novel buffer truncated in compact NLSD".to_string());
                                }
                                let blk = decomp_novel[novel_offset..novel_offset + blk_bytes_len].to_vec();
                                novel_offset += blk_bytes_len;
                                Self::put_block(&mut recon.data, width, bx, by, block_sz, &blk);
                                dict_blocks.push(blk);
                            } else if token < dict_blocks.len() {
                                // Reference to existing block
                                let blk = &dict_blocks[token];
                                Self::put_block(&mut recon.data, width, bx, by, block_sz, blk);
                            } else {
                                return Err(format!("Corrupt compact token {} > dict size {}", token, dict_blocks.len()));
                            }
                        }
                    }
                } else {
                    let expected_tokens_len = num_bx * num_by * 3;
                    let decomp_tokens = Self::decompress_stream(comp_tokens, expected_tokens_len)?;
                    let decomp_novel = if !comp_novel.is_empty() {
                        Self::decompress_stream(comp_novel, 0)?
                    } else {
                        Vec::new()
                    };

                    let mut token_offset = 0;

                    for by in 0..num_by {
                        for bx in 0..num_bx {
                            if token_offset + 3 > decomp_tokens.len() {
                                return Err("Decompressed tokens buffer truncated".to_string());
                            }
                            let match_type = decomp_tokens[token_offset];
                            let d_id = u16::from_le_bytes([
                                decomp_tokens[token_offset + 1],
                                decomp_tokens[token_offset + 2],
                            ]) as usize;
                            token_offset += 3;

                            match match_type {
                                3 => {
                                    // Novel block
                                    if novel_offset + blk_bytes_len > decomp_novel.len() {
                                        return Err("Decompressed novel buffer truncated".to_string());
                                    }
                                    let blk = decomp_novel[novel_offset..novel_offset + blk_bytes_len].to_vec();
                                    novel_offset += blk_bytes_len;
                                    Self::put_block(&mut recon.data, width, bx, by, block_sz, &blk);
                                    dict_blocks.push(blk);
                                }
                                0 => {
                                    // Exact match
                                    if d_id >= dict_blocks.len() {
                                        return Err(format!("Corrupt dict id {} >= size {}", d_id, dict_blocks.len()));
                                    }
                                    let blk = &dict_blocks[d_id];
                                    Self::put_block(&mut recon.data, width, bx, by, block_sz, blk);
                                }
                                1 => {
                                    // H-Flip match
                                    if d_id >= dict_blocks.len() {
                                        return Err(format!("Corrupt dict id {} >= size {}", d_id, dict_blocks.len()));
                                    }
                                    let flipped = Self::hflip_block(&dict_blocks[d_id], block_sz, channels);
                                    Self::put_block(&mut recon.data, width, bx, by, block_sz, &flipped);
                                }
                                2 => {
                                    // V-Flip match
                                    if d_id >= dict_blocks.len() {
                                        return Err(format!("Corrupt dict id {} >= size {}", d_id, dict_blocks.len()));
                                    }
                                    let flipped = Self::vflip_block(&dict_blocks[d_id], block_sz, channels);
                                    Self::put_block(&mut recon.data, width, bx, by, block_sz, &flipped);
                                }
                                _ => {
                                    return Err(format!("Unknown NLSD match type {}", match_type));
                                }
                            }
                        }
                    }
                }
            }

            PipelineMode::PlanarSpectral => {
                let plane_filtered_len = height * (width + 1);
                let expected_filtered_len = plane_filtered_len * channels;
                let decompressed_filtered = Self::decompress_stream(payload, expected_filtered_len)?;

                for c in 0..channels {
                    let start = c * plane_filtered_len;
                    let end = start + plane_filtered_len;
                    if end > decompressed_filtered.len() {
                        return Err("Planar buffer truncated".to_string());
                    }
                    let plane_u8 = Self::unfilter_2d_plane(&decompressed_filtered[start..end], width, height)?;
                    recon.data[c] = plane_u8.into_iter().map(|v| v as i32).collect();
                }

                let color_mode = ColorTransformMode::from_u8(header.submode);
                if color_mode != ColorTransformMode::None {
                    inverse_color_transform(&mut recon, color_mode);
                }
            }

            _ => {
                return Err(format!("Pipeline mode {:?} not handled by ImageDecoder", header.pipeline_mode));
            }
        }

        Ok(recon)
    }
}

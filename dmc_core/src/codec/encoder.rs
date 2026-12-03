//! DMC Adaptive Multidimensional Lossless Encoder (DMC 3.0).
//! Automatically explores and selects the optimal representation across:
//! 1. Global Multidimensional Palette Indexing with Sub-Byte Bit Packing (1/2/4/8-bit)
//! 2. Continuous-Tone 2D Spatial-Spectral Adaptive Filtering (RGB / GCS in Z_256)
//! 3. Recursive Residual Adaptive Spatial Mode (RRAS: R1 / R2 residual differencing)
//! 4. Non-Local Spatial Dictionary (NLSD: 2D Block Matching 8x8 & 16x16 with Symmetries)
//! 5. Rate-Distortion Optimization across all representations.

use crate::format::{DmcHeader, EntropyStrategy, PipelineMode, HEADER_SIZE};
use crate::transforms::color::forward_color_transform;
use crate::types::{ColorTransformMode, ImageBuffer};
use flate2::write::DeflateEncoder;
use flate2::Compression;
use std::collections::{BTreeMap, HashMap};
use std::io::Write;

pub struct DmcEncoder;

impl DmcEncoder {
    pub fn new() -> Self {
        Self
    }

    /// Compress raw byte stream with Deflate using max compression (level 9)
    /// Evaluates both Default and Filtered strategies and selects the most compact bitstream
    pub fn compress_stream(data: &[u8], strategy: EntropyStrategy) -> Vec<u8> {
        let mut dest1 = vec![0u8; data.len() + 1024];
        let mut config_def = zlib_rs::DeflateConfig::default();
        config_def.level = 9;
        config_def.window_bits = -15; // raw deflate stream
        config_def.strategy = zlib_rs::deflate::Strategy::Default;

        let (out_def, err_def) = zlib_rs::deflate::compress_slice(&mut dest1, data, config_def);
        let sz_def = if err_def == zlib_rs::ReturnCode::Ok || err_def == zlib_rs::ReturnCode::StreamEnd {
            out_def.len()
        } else {
            usize::MAX
        };

        if strategy == EntropyStrategy::Filtered {
            let mut dest2 = vec![0u8; data.len() + 1024];
            let mut config_filt = zlib_rs::DeflateConfig::default();
            config_filt.level = 9;
            config_filt.window_bits = -15;
            config_filt.strategy = zlib_rs::deflate::Strategy::Filtered;

            let (out_filt, err_filt) = zlib_rs::deflate::compress_slice(&mut dest2, data, config_filt);
            if err_filt == zlib_rs::ReturnCode::Ok || err_filt == zlib_rs::ReturnCode::StreamEnd {
                if out_filt.len() < sz_def {
                    return out_filt.to_vec();
                }
            }
        }

        if sz_def != usize::MAX {
            out_def.to_vec()
        } else {
            let mut encoder = DeflateEncoder::new(Vec::with_capacity(data.len() / 2), Compression::best());
            encoder.write_all(data).unwrap();
            encoder.finish().unwrap()
        }
    }

    /// Evaluate 2D spatial prediction on a single-channel 2D plane (e.g. index map or grayscale)
    pub fn filter_2d_plane(plane: &[u8], width: usize, height: usize) -> Vec<u8> {
        let mut filtered = Vec::with_capacity(height * (width + 1));

        for y in 0..height {
            let mut best_filter = 0u8;
            let mut best_line = vec![0u8; width];
            let mut min_energy = i64::MAX;

            // Modes: 0: None, 1: Left, 2: Up, 3: Average, 4: Paeth, 5: MED
            for mode in 0..6 {
                let mut line = vec![0u8; width];
                let mut energy = 0i64;

                for x in 0..width {
                    let w = if x > 0 { plane[y * width + (x - 1)] as i32 } else { 0 };
                    let n = if y > 0 { plane[(y - 1) * width + x] as i32 } else { w };
                    let nw = if x > 0 && y > 0 { plane[(y - 1) * width + (x - 1)] as i32 } else { w };

                    let pred = match mode {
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

                    let orig = plane[y * width + x] as i32;
                    let diff = (orig.wrapping_sub(pred) & 0xFF) as u8;
                    line[x] = diff;

                    let abs_diff = (diff as i32).min(256 - (diff as i32));
                    energy += abs_diff as i64;
                }

                if energy < min_energy {
                    min_energy = energy;
                    best_filter = mode;
                    best_line = line;
                }
            }

            filtered.push(best_filter);
            filtered.extend_from_slice(&best_line);
        }

        filtered
    }

    /// Pack raw indices into sub-byte bit streams for K <= 16
    pub fn pack_indices(indices: &[u8], k: usize) -> Vec<u8> {
        if k <= 2 {
            let mut packed = Vec::with_capacity((indices.len() + 7) / 8);
            for chunk in indices.chunks(8) {
                let mut b = 0u8;
                for (i, &idx) in chunk.iter().enumerate() {
                    b |= (idx & 1) << (7 - i);
                }
                packed.push(b);
            }
            packed
        } else if k <= 4 {
            let mut packed = Vec::with_capacity((indices.len() + 3) / 4);
            for chunk in indices.chunks(4) {
                let mut b = 0u8;
                for (i, &idx) in chunk.iter().enumerate() {
                    b |= (idx & 3) << (6 - 2 * i);
                }
                packed.push(b);
            }
            packed
        } else if k <= 16 {
            let mut packed = Vec::with_capacity((indices.len() + 1) / 2);
            for chunk in indices.chunks(2) {
                let p0 = chunk[0] & 0x0F;
                let p1 = if chunk.len() > 1 { chunk[1] & 0x0F } else { 0 };
                packed.push((p0 << 4) | p1);
            }
            packed
        } else {
            indices.to_vec()
        }
    }

    /// Evaluate 2D spatial prediction on interleaved multi-channel image
    pub fn filter_interleaved(channels: &[Vec<u8>], width: usize, height: usize) -> Vec<u8> {
        let ch_count = channels.len();
        let mut filtered = Vec::with_capacity(height * (width * ch_count + 1));

        for y in 0..height {
            let mut best_filter = 0u8;
            let mut best_line = vec![0u8; width * ch_count];
            let mut min_energy = i64::MAX;

            for mode in 0..6 {
                let mut line = vec![0u8; width * ch_count];
                let mut energy = 0i64;

                for x in 0..width {
                    for c in 0..ch_count {
                        let c_plane = &channels[c];
                        let w = if x > 0 { c_plane[y * width + (x - 1)] as i32 } else { 0 };
                        let n = if y > 0 { c_plane[(y - 1) * width + x] as i32 } else { w };
                        let nw = if x > 0 && y > 0 { c_plane[(y - 1) * width + (x - 1)] as i32 } else { w };

                        let pred = match mode {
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

                        let orig = c_plane[y * width + x] as i32;
                        let diff = (orig.wrapping_sub(pred) & 0xFF) as u8;
                        line[x * ch_count + c] = diff;

                        let abs_diff = (diff as i32).min(256 - (diff as i32));
                        energy += abs_diff as i64;
                    }
                }

                if energy < min_energy {
                    min_energy = energy;
                    best_filter = mode;
                    best_line = line;
                }
            }

            filtered.push(best_filter);
            filtered.extend_from_slice(&best_line);
        }

        filtered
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

    /// Extract block of size BxB from multichannel planar data
    fn extract_block(channels: &[Vec<u8>], width: usize, bx: usize, by: usize, b: usize) -> Vec<u8> {
        let ch_count = channels.len();
        let mut block = Vec::with_capacity(b * b * ch_count);
        for y in (by * b)..((by + 1) * b) {
            for x in (bx * b)..((bx + 1) * b) {
                for c in 0..ch_count {
                    block.push(channels[c][y * width + x]);
                }
            }
        }
        block
    }

    /// Compress input image buffer to binary DMC bytes using rate-distortion optimization
    pub fn encode(&self, img: ImageBuffer) -> Vec<u8> {
        let width = img.width;
        let height = img.height;
        let channels = img.channels;
        let num_pixels = width * height;

        let mut best_payload = Vec::new();
        let mut best_pipeline_mode = PipelineMode::Continuous2D;
        let mut best_submode = 0u8;
        let mut best_strategy = EntropyStrategy::Default;
        let mut min_total_size = usize::MAX;

        // -------------------------------------------------------------
        // Candidate 1: Global Multidimensional Palette Mode (if <= 256 colors)
        // -------------------------------------------------------------
        let mut color_map: BTreeMap<Vec<u8>, u8> = BTreeMap::new();
        let mut is_palette_eligible = true;
        let mut palette_colors: Vec<Vec<u8>> = Vec::new();

        for i in 0..num_pixels {
            let mut pixel = Vec::with_capacity(channels);
            for c in 0..channels {
                pixel.push(img.data[c][i] as u8);
            }

            if !color_map.contains_key(&pixel) {
                if color_map.len() >= 256 {
                    is_palette_eligible = false;
                    break;
                }
                let idx = color_map.len() as u8;
                color_map.insert(pixel.clone(), idx);
                palette_colors.push(pixel);
            }
        }

        if is_palette_eligible && !palette_colors.is_empty() {
            let k = palette_colors.len();
            let mut index_plane = vec![0u8; num_pixels];
            for i in 0..num_pixels {
                let mut pixel = Vec::with_capacity(channels);
                for c in 0..channels {
                    pixel.push(img.data[c][i] as u8);
                }
                index_plane[i] = color_map[&pixel];
            }

            // Strategy 1A & 1B: Filtered or Default 8-bit index plane
            let filtered_indices = Self::filter_2d_plane(&index_plane, width, height);
            for &strat in &[EntropyStrategy::Default, EntropyStrategy::Filtered] {
                let stream_to_comp = if strat == EntropyStrategy::Filtered {
                    &filtered_indices
                } else {
                    &index_plane
                };
                let compressed_indices = Self::compress_stream(stream_to_comp, strat);

                let mut payload = Vec::with_capacity(k * channels + compressed_indices.len());
                for col in &palette_colors {
                    payload.extend_from_slice(col);
                }
                payload.extend_from_slice(&compressed_indices);

                let total_size = HEADER_SIZE + payload.len();
                if total_size < min_total_size {
                    min_total_size = total_size;
                    best_payload = payload;
                    best_pipeline_mode = PipelineMode::Palette;
                    best_submode = if k == 256 { 0 } else { k as u8 };
                    best_strategy = strat;
                }
            }

            // Strategy 1C: Bit-Packed Raw Index Plane for K <= 16
            if k <= 16 {
                let packed_indices = Self::pack_indices(&index_plane, k);
                let compressed_indices = Self::compress_stream(&packed_indices, EntropyStrategy::BitPacked);

                let mut payload = Vec::with_capacity(k * channels + compressed_indices.len());
                for col in &palette_colors {
                    payload.extend_from_slice(col);
                }
                payload.extend_from_slice(&compressed_indices);

                let total_size = HEADER_SIZE + payload.len();
                if total_size < min_total_size {
                    min_total_size = total_size;
                    best_payload = payload;
                    best_pipeline_mode = PipelineMode::Palette;
                    best_submode = if k == 256 { 0 } else { k as u8 };
                    best_strategy = EntropyStrategy::BitPacked;
                }
            }
        }

        // -------------------------------------------------------------
        // Candidate 2: Continuous-Tone 2D Spatial-Spectral Adaptive Mode
        // -------------------------------------------------------------
        let raw_channels: Vec<Vec<u8>> = (0..channels)
            .map(|c| img.data[c].iter().map(|&v| (v & 0xFF) as u8).collect())
            .collect();

        let filtered_rgb = Self::filter_interleaved(&raw_channels, width, height);
        for &strat in &[EntropyStrategy::Default, EntropyStrategy::Filtered] {
            let comp = Self::compress_stream(&filtered_rgb, strat);
            let total_size = HEADER_SIZE + comp.len();
            if total_size < min_total_size {
                min_total_size = total_size;
                best_payload = comp;
                best_pipeline_mode = PipelineMode::Continuous2D;
                best_submode = ColorTransformMode::None as u8;
                best_strategy = strat;
            }
        }

        // Test GCS Reversible Transform in Z_256 (for 3 or 4 channels)
        let mut gcs_channels_opt = None;
        if channels >= 3 {
            let mut gcs_img = img.clone();
            forward_color_transform(&mut gcs_img, ColorTransformMode::Gcs);

            let gcs_channels: Vec<Vec<u8>> = (0..channels)
                .map(|c| (gcs_img.data[c].iter().map(|&v| (v & 0xFF) as u8)).collect())
                .collect();

            let filtered_gcs = Self::filter_interleaved(&gcs_channels, width, height);
            for &strat in &[EntropyStrategy::Default, EntropyStrategy::Filtered] {
                let comp = Self::compress_stream(&filtered_gcs, strat);
                let total_size = HEADER_SIZE + comp.len();
                if total_size < min_total_size {
                    min_total_size = total_size;
                    best_payload = comp;
                    best_pipeline_mode = PipelineMode::Continuous2D;
                    best_submode = ColorTransformMode::Gcs as u8;
                    best_strategy = strat;
                }
            }
            gcs_channels_opt = Some(gcs_channels);
        }

        // -------------------------------------------------------------
        // Candidate 2B: Planar Spectral Adaptive Mode
        // Independent optimal 2D filtering per channel plane
        // -------------------------------------------------------------
        let mut planar_candidates = vec![(raw_channels.clone(), ColorTransformMode::None)];
        if let Some(ref gcs_ch) = gcs_channels_opt {
            planar_candidates.push((gcs_ch.clone(), ColorTransformMode::Gcs));
        }

        for (chans, color_mode) in planar_candidates {
            let mut all_filtered = Vec::with_capacity(channels * height * (width + 1));
            for c in 0..channels {
                let filtered_plane = Self::filter_2d_plane(&chans[c], width, height);
                all_filtered.extend_from_slice(&filtered_plane);
            }

            for &strat in &[EntropyStrategy::Default, EntropyStrategy::Filtered] {
                let comp = Self::compress_stream(&all_filtered, strat);
                let total_size = HEADER_SIZE + comp.len();
                if total_size < min_total_size {
                    min_total_size = total_size;
                    best_payload = comp;
                    best_pipeline_mode = PipelineMode::PlanarSpectral;
                    best_submode = color_mode as u8;
                    best_strategy = strat;
                }
            }
        }

        // -------------------------------------------------------------
        // Candidate 3: Recursive Residual Adaptive Spatial Mode (RRAS)
        // Evaluates R1 (MED residual) and R2 (horizontal delta-of-residual)
        // -------------------------------------------------------------
        let mut rras_candidates = vec![(raw_channels.clone(), false)];
        if let Some(ref gcs_ch) = gcs_channels_opt {
            rras_candidates.push((gcs_ch.clone(), true));
        }

        for (chans, is_gcs) in rras_candidates {
            // 3.1 Primary Residual R1
            let mut r1_channels = vec![vec![0u8; num_pixels]; channels];
            for c in 0..channels {
                let plane = &chans[c];
                for y in 0..height {
                    for x in 0..width {
                        let w = if x > 0 { plane[y * width + (x - 1)] as i32 } else { 0 };
                        let n = if y > 0 { plane[(y - 1) * width + x] as i32 } else { w };
                        let nw = if x > 0 && y > 0 { plane[(y - 1) * width + (x - 1)] as i32 } else { w };
                        let pred = if nw >= w.max(n) {
                            w.min(n)
                        } else if nw <= w.min(n) {
                            w.max(n)
                        } else {
                            w + n - nw
                        };
                        let orig = plane[y * width + x] as i32;
                        let diff = (orig.wrapping_sub(pred) & 0xFF) as u8;
                        r1_channels[c][y * width + x] = diff;
                    }
                }
            }

            // 3.2 Secondary Residual R2 (horizontal delta of R1 in Z_256)
            let mut r2_channels = vec![vec![0u8; num_pixels]; channels];
            for c in 0..channels {
                for y in 0..height {
                    for x in 0..width {
                        let val = r1_channels[c][y * width + x] as i32;
                        let w = if x > 0 { r1_channels[c][y * width + (x - 1)] as i32 } else { 0 };
                        r2_channels[c][y * width + x] = (val.wrapping_sub(w) & 0xFF) as u8;
                    }
                }
            }

            // Interleave residuals
            let mut interleaved_r1 = vec![0u8; num_pixels * channels];
            let mut interleaved_r2 = vec![0u8; num_pixels * channels];
            for i in 0..num_pixels {
                for c in 0..channels {
                    interleaved_r1[i * channels + c] = r1_channels[c][i];
                    interleaved_r2[i * channels + c] = r2_channels[c][i];
                }
            }

            // Test R1
            for &strat in &[EntropyStrategy::Default, EntropyStrategy::Filtered] {
                let comp_r1 = Self::compress_stream(&interleaved_r1, strat);
                let sz_r1 = HEADER_SIZE + comp_r1.len();
                if sz_r1 < min_total_size {
                    min_total_size = sz_r1;
                    best_payload = comp_r1;
                    best_pipeline_mode = PipelineMode::RecursiveResidual;
                    best_submode = if is_gcs { 1 } else { 0 }; // bit 1: 0 (R1)
                    best_strategy = strat;
                }

                // Test R2
                let comp_r2 = Self::compress_stream(&interleaved_r2, strat);
                let sz_r2 = HEADER_SIZE + comp_r2.len();
                if sz_r2 < min_total_size {
                    min_total_size = sz_r2;
                    best_payload = comp_r2;
                    best_pipeline_mode = PipelineMode::RecursiveResidual;
                    best_submode = (if is_gcs { 1 } else { 0 }) | 0x02; // bit 1: 1 (R2)
                    best_strategy = strat;
                }
            }
        }

        // -------------------------------------------------------------
        // Candidate 4: Non-Local Spatial Dictionary (NLSD 32x32, 16x16, 8x8)
        // -------------------------------------------------------------
        for &block_sz in &[32usize, 16usize, 8usize] {
            if width % block_sz == 0 && height % block_sz == 0 {
                let num_bx = width / block_sz;
                let num_by = height / block_sz;

                // 4A: Compact 1-byte Block Indexing (if <= 256 unique blocks)
                {
                    let mut dict_blocks: Vec<Vec<u8>> = Vec::new();
                    let mut block_map: HashMap<Vec<u8>, u8> = HashMap::new();
                    let mut tokens = Vec::with_capacity(num_bx * num_by);
                    let mut novel_bytes = Vec::new();
                    let mut eligible = true;

                    for by in 0..num_by {
                        for bx in 0..num_bx {
                            let blk = Self::extract_block(&raw_channels, width, bx, by, block_sz);
                            if let Some(&d_id) = block_map.get(&blk) {
                                tokens.push(d_id);
                            } else {
                                if dict_blocks.len() >= 256 {
                                    eligible = false;
                                    break;
                                }
                                let d_id = dict_blocks.len() as u8;
                                block_map.insert(blk.clone(), d_id);
                                dict_blocks.push(blk.clone());
                                novel_bytes.extend_from_slice(&blk);
                                tokens.push(d_id);
                            }
                        }
                        if !eligible {
                            break;
                        }
                    }

                    if eligible && !dict_blocks.is_empty() {
                        let comp_tokens = Self::compress_stream(&tokens, EntropyStrategy::Default);
                        let comp_novel = if !novel_bytes.is_empty() {
                            Self::compress_stream(&novel_bytes, EntropyStrategy::Default)
                        } else {
                            Vec::new()
                        };

                        let mut payload = Vec::with_capacity(4 + comp_tokens.len() + comp_novel.len());
                        payload.extend_from_slice(&(comp_tokens.len() as u32).to_le_bytes());
                        payload.extend_from_slice(&comp_tokens);
                        payload.extend_from_slice(&comp_novel);

                        let total_sz = HEADER_SIZE + payload.len();
                        if total_sz < min_total_size {
                            min_total_size = total_sz;
                            best_payload = payload;
                            best_pipeline_mode = PipelineMode::NonLocalDictionary;
                            best_submode = (block_sz as u8) | 0x80; // Compact flag
                            best_strategy = EntropyStrategy::Default;
                        }
                    }
                }

                // 4B: Standard 3-byte Token NLSD with Symmetries (H-Flip / V-Flip)
                {
                    let mut dict_blocks: Vec<Vec<u8>> = Vec::new();
                    let mut block_map: HashMap<Vec<u8>, u16> = HashMap::new();
                    let mut tokens = Vec::with_capacity(num_bx * num_by * 3);
                    let mut novel_bytes = Vec::new();

                    for by in 0..num_by {
                        for bx in 0..num_bx {
                            let blk = Self::extract_block(&raw_channels, width, bx, by, block_sz);

                            if let Some(&d_id) = block_map.get(&blk) {
                                // Exact match
                                tokens.push(0u8);
                                tokens.extend_from_slice(&d_id.to_le_bytes());
                            } else {
                                let h_flip = Self::hflip_block(&blk, block_sz, channels);
                                let v_flip = Self::vflip_block(&blk, block_sz, channels);

                                if let Some(&d_id) = block_map.get(&h_flip) {
                                    // H-Flip match
                                    tokens.push(1u8);
                                    tokens.extend_from_slice(&d_id.to_le_bytes());
                                } else if let Some(&d_id) = block_map.get(&v_flip) {
                                    // V-Flip match
                                    tokens.push(2u8);
                                    tokens.extend_from_slice(&d_id.to_le_bytes());
                                } else {
                                    // Novel block
                                    let d_id = dict_blocks.len() as u16;
                                    tokens.push(3u8);
                                    tokens.extend_from_slice(&d_id.to_le_bytes());

                                    if (dict_blocks.len() as u32) < 65535 {
                                        dict_blocks.push(blk.clone());
                                        block_map.insert(blk.clone(), d_id);
                                    }
                                    novel_bytes.extend_from_slice(&blk);
                                }
                            }
                        }
                    }

                    let comp_tokens = Self::compress_stream(&tokens, EntropyStrategy::Default);
                    let comp_novel = if !novel_bytes.is_empty() {
                        Self::compress_stream(&novel_bytes, EntropyStrategy::Default)
                    } else {
                        Vec::new()
                    };

                    let mut payload = Vec::with_capacity(4 + comp_tokens.len() + comp_novel.len());
                    payload.extend_from_slice(&(comp_tokens.len() as u32).to_le_bytes());
                    payload.extend_from_slice(&comp_tokens);
                    payload.extend_from_slice(&comp_novel);

                    let total_sz = HEADER_SIZE + payload.len();
                    if total_sz < min_total_size {
                        min_total_size = total_sz;
                        best_payload = payload;
                        best_pipeline_mode = PipelineMode::NonLocalDictionary;
                        best_submode = block_sz as u8;
                        best_strategy = EntropyStrategy::Default;
                    }
                }
            }
        }

        // -------------------------------------------------------------
        // Assemble Final Binary File
        // -------------------------------------------------------------
        let header = DmcHeader::new(
            width as u32,
            height as u32,
            channels as u8,
            best_pipeline_mode,
            best_submode,
            best_strategy,
            best_payload.len() as u32,
        );

        let mut output = Vec::with_capacity(HEADER_SIZE + best_payload.len());
        output.extend_from_slice(&header.to_bytes());
        output.extend_from_slice(&best_payload);
        output
    }
}

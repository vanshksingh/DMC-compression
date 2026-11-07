//! DMC Adaptive Multidimensional Lossless Encoder.
//! Automatically explores and selects the optimal representation across:
//! 1. Global Multidimensional Palette Indexing with 2D Spatial Prediction
//! 2. Continuous-Tone 2D Spatial-Spectral Adaptive Filtering (RGB / GCS in Z_256)
//! 3. Rate-Distortion Selection across Entropy Models

use crate::format::{DmcHeader, EntropyStrategy, PipelineMode, HEADER_SIZE};
use crate::transforms::color::forward_color_transform;
use crate::types::{ColorTransformMode, ImageBuffer};
use flate2::write::DeflateEncoder;
use flate2::Compression;
use std::collections::BTreeMap;
use std::io::Write;

pub struct DmcEncoder;

impl DmcEncoder {
    pub fn new() -> Self {
        Self
    }

    /// Compress raw byte stream with Deflate using specified strategy and max compression (level 9)
    fn compress_stream(data: &[u8], _strategy: EntropyStrategy) -> Vec<u8> {
        let mut encoder = DeflateEncoder::new(Vec::with_capacity(data.len() / 2), Compression::best());
        encoder.write_all(data).unwrap();
        encoder.finish().unwrap()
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

            let filtered_indices = Self::filter_2d_plane(&index_plane, width, height);

            for &strat in &[EntropyStrategy::Default, EntropyStrategy::Filtered] {
                let compressed_indices = Self::compress_stream(&filtered_indices, strat);

                // Payload = [Palette table: K * channels] + [compressed indices]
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
        }

        // -------------------------------------------------------------
        // Candidate 2: Continuous-Tone 2D Spatial-Spectral Adaptive Mode
        // -------------------------------------------------------------
        // Test 2A: Direct RGB/Gray channels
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

        // Test 2B: GCS Reversible Transform in Z_256 (for 3 or 4 channels)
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

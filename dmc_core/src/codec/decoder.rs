//! DMC Adaptive Multidimensional Lossless Decoder.
//! Inverts all reversible transforms and predictors with deterministic exactness.

use crate::format::{DmcHeader, PipelineMode, HEADER_SIZE};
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

    /// Decompress a DMC binary stream into an exact reconstructed ImageBuffer
    pub fn decode(&self, bytes: &[u8]) -> Result<ImageBuffer, String> {
        let header = DmcHeader::from_bytes(bytes)?;
        let width = header.width as usize;
        let height = header.height as usize;
        let channels = header.channels as usize;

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
                let expected_filtered_len = height * (width + 1);
                let decompressed_filtered = Self::decompress_stream(comp_indices, expected_filtered_len)?;

                let index_plane = Self::unfilter_2d_plane(&decompressed_filtered, width, height)?;

                for i in 0..(width * height) {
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
        }

        Ok(recon)
    }
}

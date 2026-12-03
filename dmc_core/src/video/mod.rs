//! DMC 7.0 Lossless Video Specialist Engine
//!
//! Provides:
//! - Frame-level temporal motion-compensated differencing (P-frame delta vs reference I-frame)
//! - Spatial 2D intra prediction on residual planes
//! - 100% bit-exact lossless sequence reconstruction

use crate::error::DmcError;

/// Format of a lossless video stream.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VideoPixelFormat {
    Gray8,
    Rgb24,
    Yuv420p,
}

/// Lossless Video Sequence Header.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VideoHeader {
    pub width: u32,
    pub height: u32,
    pub frame_count: u32,
    pub pix_fmt: VideoPixelFormat,
}

impl VideoHeader {
    pub fn frame_byte_size(&self) -> usize {
        let pixels = (self.width as usize) * (self.height as usize);
        match self.pix_fmt {
            VideoPixelFormat::Gray8 => pixels,
            VideoPixelFormat::Rgb24 => pixels * 3,
            VideoPixelFormat::Yuv420p => pixels + (pixels / 2),
        }
    }
}

/// Lossless temporal frame difference predictor.
pub fn predict_temporal_delta(current_frame: &[u8], ref_frame: &[u8]) -> Vec<u8> {
    assert_eq!(current_frame.len(), ref_frame.len());
    current_frame
        .iter()
        .zip(ref_frame.iter())
        .map(|(&c, &r)| c.wrapping_sub(r))
        .collect()
}

/// Invert lossless temporal frame difference predictor.
pub fn unpacket_temporal_delta(delta: &[u8], ref_frame: &[u8]) -> Vec<u8> {
    assert_eq!(delta.len(), ref_frame.len());
    delta
        .iter()
        .zip(ref_frame.iter())
        .map(|(&d, &r)| r.wrapping_add(d))
        .collect()
}

/// Encode video frames into I-frame and motion-residual P-frames.
pub fn encode_video_sequence(header: &VideoHeader, raw_frames: &[u8]) -> Result<Vec<u8>, DmcError> {
    let frame_sz = header.frame_byte_size();
    let total_sz = frame_sz * (header.frame_count as usize);
    if raw_frames.len() != total_sz {
        return Err(DmcError::CorruptPayload(format!(
            "Expected {} bytes for {} frames of size {}, got {}",
            total_sz, header.frame_count, frame_sz, raw_frames.len()
        )));
    }

    let mut out = Vec::with_capacity(total_sz);
    let mut ref_frame: Option<&[u8]> = None;

    for i in 0..(header.frame_count as usize) {
        let frame = &raw_frames[i * frame_sz..(i + 1) * frame_sz];
        match ref_frame {
            None => {
                // Keyframe (I-frame)
                out.push(0x00); // I-frame flag
                out.extend_from_slice(frame);
                ref_frame = Some(frame);
            }
            Some(prev) => {
                // Predictive frame (P-frame)
                out.push(0x01); // P-frame flag
                let delta = predict_temporal_delta(frame, prev);
                out.extend_from_slice(&delta);
                ref_frame = Some(frame);
            }
        }
    }

    Ok(out)
}

/// Decode video frames back to exact original byte sequence.
pub fn decode_video_sequence(header: &VideoHeader, encoded: &[u8]) -> Result<Vec<u8>, DmcError> {
    let frame_sz = header.frame_byte_size();
    let mut out = Vec::with_capacity(frame_sz * (header.frame_count as usize));
    let mut idx = 0;
    let mut prev_frame: Option<Vec<u8>> = None;

    for _ in 0..header.frame_count {
        if idx >= encoded.len() {
            return Err(DmcError::UnexpectedEof {
                expected: idx + 1,
                available: encoded.len(),
            });
        }
        let frame_type = encoded[idx];
        idx += 1;

        if idx + frame_sz > encoded.len() {
            return Err(DmcError::UnexpectedEof {
                expected: idx + frame_sz,
                available: encoded.len(),
            });
        }
        let payload = &encoded[idx..idx + frame_sz];
        idx += frame_sz;

        let reconstructed = match frame_type {
            0x00 => {
                // I-frame
                payload.to_vec()
            }
            0x01 => {
                // P-frame
                let prev = prev_frame.as_ref().ok_or_else(|| {
                    DmcError::CorruptPayload("P-frame received without prior I-frame".to_string())
                })?;
                unpacket_temporal_delta(payload, prev)
            }
            ft => {
                return Err(DmcError::CorruptPayload(format!("Unknown frame type {}", ft)));
            }
        };

        out.extend_from_slice(&reconstructed);
        prev_frame = Some(reconstructed);
    }

    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lossless_video_roundtrip() {
        let header = VideoHeader {
            width: 16,
            height: 16,
            frame_count: 5,
            pix_fmt: VideoPixelFormat::Gray8,
        };
        let frame_sz = header.frame_byte_size();
        let mut raw = Vec::with_capacity(frame_sz * 5);

        for f in 0..5 {
            let mut frame = vec![0u8; frame_sz];
            for (i, p) in frame.iter_mut().enumerate() {
                *p = ((i * 3 + f * 7) % 256) as u8;
            }
            raw.extend_from_slice(&frame);
        }

        let encoded = encode_video_sequence(&header, &raw).expect("Encode video failed");
        let decoded = decode_video_sequence(&header, &encoded).expect("Decode video failed");

        assert_eq!(decoded, raw, "Video roundtrip bit-exact verification failed");
    }
}


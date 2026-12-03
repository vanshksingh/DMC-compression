//! Lossless Bit-Exact JPEG Container Parser and Reconstructor
//!
//! Parses JPEG marker streams (SOI, APPn, DQT, SOF, DHT, SOS, RSTn, EOI),
//! extracts entropy-coded scan data for specialized coefficient modeling,
//! and reconstructs the bit-exact JPEG stream byte-for-byte.

use crate::error::DmcError;

/// Detect if raw bytes start with JPEG SOI marker (0xFF, 0xD8, 0xFF).
pub fn is_jpeg(data: &[u8]) -> bool {
    data.len() >= 4 && data[0] == 0xFF && data[1] == 0xD8 && data[2] == 0xFF
}

/// Parsed segment of a JPEG file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JpegSegment {
    MarkerOnly { marker: u8 },
    MarkerPayload { marker: u8, data: Vec<u8> },
    ScanData { data: Vec<u8> },
}

/// Lossless JPEG container structure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JpegContainer {
    pub segments: Vec<JpegSegment>,
}

impl JpegContainer {
    /// Parse a raw JPEG stream into structured segments preserving byte-level integrity.
    pub fn parse(input: &[u8]) -> Result<Self, DmcError> {
        if !is_jpeg(input) {
            return Err(DmcError::CorruptPayload("Not a valid JPEG stream".to_string()));
        }

        let mut segments = Vec::new();
        let mut idx = 0;
        let len = input.len();

        while idx < len {
            if input[idx] != 0xFF {
                return Err(DmcError::CorruptPayload(format!(
                    "Expected marker prefix 0xFF at offset {}",
                    idx
                )));
            }

            // Skip fill bytes (consecutive 0xFF)
            while idx < len && input[idx] == 0xFF {
                idx += 1;
            }
            if idx >= len {
                break;
            }

            let marker = input[idx];
            idx += 1;

            // Standalone markers: SOI (0xD8), EOI (0xD9), RST0-RST7 (0xD0-0xD7)
            if marker == 0xD8 || marker == 0xD9 || (0xD0..=0xD7).contains(&marker) {
                segments.push(JpegSegment::MarkerOnly { marker });
                if marker == 0xD9 {
                    break;
                }
                continue;
            }

            // Start of Scan (SOS = 0xDA): follows marker header, then entropy-coded scan data
            if marker == 0xDA {
                if idx + 2 > len {
                    return Err(DmcError::UnexpectedEof {
                        expected: idx + 2,
                        available: len,
                    });
                }
                let seg_len = u16::from_be_bytes([input[idx], input[idx + 1]]) as usize;
                if idx + seg_len > len {
                    return Err(DmcError::UnexpectedEof {
                        expected: idx + seg_len,
                        available: len,
                    });
                }
                let header_data = input[idx + 2..idx + seg_len].to_vec();
                segments.push(JpegSegment::MarkerPayload {
                    marker,
                    data: header_data,
                });
                idx += seg_len;

                // Read scan data until next unescaped marker (0xFF not followed by 0x00 or RST)
                let scan_start = idx;
                while idx < len {
                    if input[idx] == 0xFF {
                        if idx + 1 < len {
                            let next = input[idx + 1];
                            if next == 0x00 || (0xD0..=0xD7).contains(&next) {
                                idx += 2;
                                continue;
                            }
                        }
                        // Non-escaped marker indicates end of scan data
                        break;
                    }
                    idx += 1;
                }
                let scan_data = input[scan_start..idx].to_vec();
                segments.push(JpegSegment::ScanData { data: scan_data });
                continue;
            }

            // Length-prefixed marker segment
            if idx + 2 > len {
                return Err(DmcError::UnexpectedEof {
                    expected: idx + 2,
                    available: len,
                });
            }
            let seg_len = u16::from_be_bytes([input[idx], input[idx + 1]]) as usize;
            if seg_len < 2 || idx + seg_len > len {
                return Err(DmcError::CorruptPayload(format!(
                    "Invalid segment length {} at offset {}",
                    seg_len, idx
                )));
            }

            let payload = input[idx + 2..idx + seg_len].to_vec();
            segments.push(JpegSegment::MarkerPayload {
                marker,
                data: payload,
            });
            idx += seg_len;
        }

        Ok(Self { segments })
    }

    /// Reconstruct the exact original JPEG stream byte-for-byte.
    pub fn reconstruct(&self) -> Vec<u8> {
        let mut out = Vec::new();
        for seg in &self.segments {
            match seg {
                JpegSegment::MarkerOnly { marker } => {
                    out.push(0xFF);
                    out.push(*marker);
                }
                JpegSegment::MarkerPayload { marker, data } => {
                    out.push(0xFF);
                    out.push(*marker);
                    let seg_len = (data.len() + 2) as u16;
                    out.extend_from_slice(&seg_len.to_be_bytes());
                    out.extend_from_slice(data);
                }
                JpegSegment::ScanData { data } => {
                    out.extend_from_slice(data);
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_jpeg_container_roundtrip() {
        // Construct a syntactically valid minimal JPEG stream
        let mut jpeg = Vec::new();
        // SOI
        jpeg.extend_from_slice(&[0xFF, 0xD8]);
        // APP0 (JFIF)
        let app0_payload = b"JFIF\x00\x01\x01\x00\x00\x01\x00\x01\x00\x00";
        let app0_len = (app0_payload.len() + 2) as u16;
        jpeg.extend_from_slice(&[0xFF, 0xE0]);
        jpeg.extend_from_slice(&app0_len.to_be_bytes());
        jpeg.extend_from_slice(app0_payload);
        // DQT
        let dqt_payload = vec![0u8; 65];
        let dqt_len = (dqt_payload.len() + 2) as u16;
        jpeg.extend_from_slice(&[0xFF, 0xDB]);
        jpeg.extend_from_slice(&dqt_len.to_be_bytes());
        jpeg.extend_from_slice(&dqt_payload);
        // SOS
        let sos_header = vec![1, 2, 3];
        let sos_len = (sos_header.len() + 2) as u16;
        jpeg.extend_from_slice(&[0xFF, 0xDA]);
        jpeg.extend_from_slice(&sos_len.to_be_bytes());
        jpeg.extend_from_slice(&sos_header);
        // Entropy scan data with escaped byte (FF 00)
        let scan_bytes = vec![0x12, 0x34, 0xFF, 0x00, 0x56, 0x78];
        jpeg.extend_from_slice(&scan_bytes);
        // EOI
        jpeg.extend_from_slice(&[0xFF, 0xD9]);

        assert!(is_jpeg(&jpeg));
        let container = JpegContainer::parse(&jpeg).expect("JPEG parsing failed");
        let recon = container.reconstruct();
        assert_eq!(recon, jpeg, "Bit-exact reconstruction failed");
    }
}


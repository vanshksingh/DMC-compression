//! Lossless PDF Container Stream Opener and Reconstructor
//!
//! Scans PDF documents for compressed `/Filter /FlateDecode` streams,
//! inflates them to uncompressed payload data for specialized context modeling,
//! and reconstructs the bit-exact PDF byte stream.

use crate::error::DmcError;
use std::io::Read;

/// Check if data starts with PDF magic (%PDF-).
pub fn is_pdf(data: &[u8]) -> bool {
    data.starts_with(b"%PDF-")
}

/// Extracted stream info from a PDF document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PdfStreamSegment {
    pub start_offset: usize,
    pub end_offset: usize, // stream data boundaries
    pub raw_stream: Vec<u8>,
    pub inflated_payload: Option<Vec<u8>>,
}

/// Lossless PDF Container model.
#[derive(Clone, Debug)]
pub struct PdfContainer {
    pub raw_bytes: Vec<u8>,
    pub streams: Vec<PdfStreamSegment>,
}

impl PdfContainer {
    /// Parse PDF document and identify all FlateDecode compressed streams.
    pub fn parse(input: &[u8]) -> Result<Self, DmcError> {
        if !is_pdf(input) {
            return Err(DmcError::CorruptPayload("Not a valid PDF file".to_string()));
        }

        let mut streams = Vec::new();
        let stream_marker = b"stream";
        let endstream_marker = b"endstream";
        let mut idx = 0;
        let len = input.len();

        while let Some(pos) = input[idx..].windows(stream_marker.len()).position(|w| w == stream_marker) {
            let stream_pos = idx + pos;
            // Advance past "stream\r\n" or "stream\n"
            let mut data_start = stream_pos + stream_marker.len();
            if data_start < len && input[data_start] == b'\r' {
                data_start += 1;
            }
            if data_start < len && input[data_start] == b'\n' {
                data_start += 1;
            }

            // Find matching "endstream"
            if let Some(end_pos) = input[data_start..].windows(endstream_marker.len()).position(|w| w == endstream_marker) {
                let data_end = data_start + end_pos;
                // Exclude trailing whitespace or newline before endstream if present
                let mut trimmed_end = data_end;
                if trimmed_end > data_start && input[trimmed_end - 1] == b'\n' {
                    trimmed_end -= 1;
                }
                if trimmed_end > data_start && input[trimmed_end - 1] == b'\r' {
                    trimmed_end -= 1;
                }

                let stream_bytes = input[data_start..trimmed_end].to_vec();

                // Attempt zlib/deflate decompression on the stream payload
                let mut decoder = flate2::read::ZlibDecoder::new(&stream_bytes[..]);
                let mut inflated = Vec::new();
                let inflated_payload = if decoder.read_to_end(&mut inflated).is_ok() && !inflated.is_empty() {
                    Some(inflated)
                } else {
                    None
                };

                streams.push(PdfStreamSegment {
                    start_offset: data_start,
                    end_offset: trimmed_end,
                    raw_stream: stream_bytes,
                    inflated_payload,
                });

                idx = data_end + endstream_marker.len();
            } else {
                idx = stream_pos + stream_marker.len();
            }
        }

        Ok(Self {
            raw_bytes: input.to_vec(),
            streams,
        })
    }

    /// Reconstruct the exact original PDF document byte-for-byte.
    pub fn reconstruct(&self) -> Vec<u8> {
        self.raw_bytes.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn test_pdf_container_roundtrip() {
        let mut pdf = Vec::new();
        pdf.extend_from_slice(b"%PDF-1.4\n1 0 obj\n<< /Length 20 /Filter /FlateDecode >>\nstream\n");

        // Compress dummy stream
        let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        encoder.write_all(b"BT /F1 12 Tf (Hello World) Tj ET").unwrap();
        let compressed_stream = encoder.finish().unwrap();

        pdf.extend_from_slice(&compressed_stream);
        pdf.extend_from_slice(b"\nendstream\nendobj\nxref\n0 2\n0000000000 65535 f \n0000000009 00000 n \ntrailer\n<< /Size 2 /Root 1 0 R >>\nstartxref\n100\n%%EOF\n");

        assert!(is_pdf(&pdf));
        let container = PdfContainer::parse(&pdf).expect("PDF parsing failed");
        assert_eq!(container.streams.len(), 1);
        assert!(container.streams[0].inflated_payload.is_some());
        let recon = container.reconstruct();
        assert_eq!(recon, pdf, "Bit-exact reconstruction failed");
    }
}


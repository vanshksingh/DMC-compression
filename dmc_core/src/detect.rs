//! DMC 5.0 Universal Content Sniffer and Specialist Dispatcher.
//! Inspects byte patterns and structural magic without relying on file extensions.

use crate::audio::{audio_compress, audio_decompress, is_wav};
use crate::error::DmcError;
use crate::format::{
    CODEC_AUDIO_SPEC, CODEC_FALLBACK_ZSTD, CODEC_GCODE_SPEC, CODEC_MESH_SPEC, CODEC_NUMERIC_SPEC,
    CODEC_POINTCLOUD_SPEC, CODEC_STORED, CODEC_TABULAR_SPEC, CODEC_TEXT_SPEC,
};
use crate::gcode::{gcode_compress, gcode_decompress, is_gcode};
use crate::mesh::{detect_mesh_format, mesh_compress, mesh_decompress};
use crate::numeric::{is_numeric_float32, numeric_compress, numeric_decompress};
use crate::pointcloud::{detect_pointcloud, pointcloud_compress, pointcloud_decompress};
use crate::tabular::{is_tabular, tabular_compress, tabular_decompress};
use crate::text::{is_text, text_compress, text_decompress};

/// Sniff raw data and attempt domain-specific specialist compression.
/// Returns Some((codec_id, compressed_payload)) if a specialist successfully compressed it,
/// or None if no specialist applies or if compression did not reduce size.
pub fn specialist_compress(data: &[u8]) -> Option<(u8, Vec<u8>)> {
    if data.is_empty() {
        return None;
    }

    // 1. Audio WAV PCM
    if is_wav(data) {
        if let Ok(comp) = audio_compress(data) {
            if comp.len() < data.len() {
                return Some((CODEC_AUDIO_SPEC, comp));
            }
        }
    }

    // 2. 3D Meshes (STL, PLY, OBJ)
    if detect_mesh_format(data).is_some() {
        if let Ok(comp) = mesh_compress(data) {
            if comp.len() < data.len() {
                return Some((CODEC_MESH_SPEC, comp));
            }
        }
    }

    // 3. G-code Machine Toolpaths
    if is_gcode(data) {
        if let Ok(comp) = gcode_compress(data) {
            if comp.len() < data.len() {
                return Some((CODEC_GCODE_SPEC, comp));
            }
        }
    }

    // 4. Tabular Data (CSV, TSV)
    if is_tabular(data) {
        if let Ok(comp) = tabular_compress(data) {
            if comp.len() < data.len() {
                return Some((CODEC_TABULAR_SPEC, comp));
            }
        }
    }

    // 5. Numeric Tensor (IEEE-754 Floats)
    if is_numeric_float32(data) {
        if let Ok(comp) = numeric_compress(data) {
            if comp.len() < data.len() {
                return Some((CODEC_NUMERIC_SPEC, comp));
            }
        }
    }

    // 6. Point Clouds (ASCII XYZ, Binary Points)
    if detect_pointcloud(data).is_some() {
        if let Ok(comp) = pointcloud_compress(data) {
            if comp.len() < data.len() {
                return Some((CODEC_POINTCLOUD_SPEC, comp));
            }
        }
    }

    // 7. Structured Text & Logs
    if is_text(data) {
        if let Ok(comp) = text_compress(data) {
            if comp.len() < data.len() {
                return Some((CODEC_TEXT_SPEC, comp));
            }
        }
    }

    None
}

/// Decompress specialist payload given its codec_id.
pub fn specialist_decompress(codec_id: u8, payload: &[u8], orig_len: usize) -> Result<Vec<u8>, DmcError> {
    match codec_id {
        CODEC_STORED => Ok(payload.to_vec()),
        CODEC_FALLBACK_ZSTD => {
            zstd::bulk::decompress(payload, orig_len)
                .map_err(|e| DmcError::CorruptPayload(e.to_string()))
        }
        CODEC_AUDIO_SPEC => audio_decompress(payload),
        CODEC_MESH_SPEC => mesh_decompress(payload, orig_len),
        CODEC_GCODE_SPEC => gcode_decompress(payload, orig_len),
        CODEC_TABULAR_SPEC => tabular_decompress(payload, orig_len),
        CODEC_NUMERIC_SPEC => numeric_decompress(payload, orig_len),
        CODEC_POINTCLOUD_SPEC => pointcloud_decompress(payload, orig_len),
        CODEC_TEXT_SPEC => text_decompress(payload, orig_len),
        _ => Err(DmcError::InvalidCodec(codec_id)),
    }
}


//! DMC 5.0 Universal Content Sniffer and Specialist Dispatcher.
//! Inspects byte patterns and structural magic without relying on file extensions.

use crate::audio::{audio_compress, audio_decompress, is_wav};
use crate::error::DmcError;
use crate::format::{
    CODEC_AUDIO_SPEC, CODEC_DMC6_PAQ, CODEC_FALLBACK_ZSTD, CODEC_GCODE_SPEC, CODEC_MESH_SPEC,
    CODEC_NUMERIC_SPEC, CODEC_POINTCLOUD_SPEC, CODEC_STORED, CODEC_TABULAR_SPEC, CODEC_TEXT_SPEC,
};
use crate::gcode::{gcode_compress, gcode_decompress, is_gcode, GcodeCodec};
use crate::mesh::ply::PlyCodec;
use crate::mesh::stl::StlCodec;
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

    // DMC 6.0 Adaptive Multi-Strategy Engine
    let stream = match specialist_transform_stream(data) {
        Some((codec_id, payload)) => {
            let mut out = Vec::with_capacity(1 + payload.len());
            out.push(codec_id);
            out.extend_from_slice(&payload);
            out
        }
        None => {
            let mut out = Vec::with_capacity(1 + data.len());
            out.push(0xFFu8);
            out.extend_from_slice(data);
            out
        }
    };

    let comp = crate::entropy::paq_cm::paq_cm_compress_best(&stream);
    if comp.len() < data.len() {
        return Some((CODEC_DMC6_PAQ, comp));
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

    // 3. Tabular Data (CSV, TSV)
    if is_tabular(data) {
        if let Ok(comp) = tabular_compress(data) {
            if comp.len() < data.len() {
                return Some((CODEC_TABULAR_SPEC, comp));
            }
        }
    }

    // 4. G-code Machine Toolpaths
    if is_gcode(data) {
        if let Ok(comp) = gcode_compress(data) {
            if comp.len() < data.len() {
                return Some((CODEC_GCODE_SPEC, comp));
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
        CODEC_DMC6_PAQ => {
            let stream = crate::entropy::paq_cm::paq_cm_decompress(payload, orig_len * 4 + 65536)?;
            if stream.is_empty() {
                Ok(Vec::new())
            } else if stream[0] == 0xFF {
                Ok(stream[1..].to_vec())
            } else {
                specialist_untransform_stream(stream[0], &stream[1..])
            }
        }
        CODEC_FALLBACK_ZSTD => {
            zstd::bulk::decompress(payload, orig_len)
                .map_err(|e| DmcError::CorruptPayload(e.to_string()))
        }
        crate::format::CODEC_FALLBACK_BZIP2 => {
            crate::container::bzip2_decompress_fallback(payload, orig_len)
        }
        crate::format::CODEC_FALLBACK_BROTLI => {
            crate::container::brotli_decompress_fallback(payload, orig_len)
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

/// Transform raw data using format-specific pure structural transforms without backend compression.
pub fn specialist_transform_stream(data: &[u8]) -> Option<(u8, Vec<u8>)> {
    if data.is_empty() {
        return None;
    }

    if is_wav(data) {
        if let Ok(stream) = crate::audio::transform_audio_stream(data) {
            return Some((CODEC_AUDIO_SPEC, stream));
        }
    }

    if let Some(mesh_type) = detect_mesh_format(data) {
        match mesh_type {
            crate::mesh::MeshType::StlBinary => {
                if let Ok(stream) = StlCodec::transform_binary_stl_stream(data) {
                    let mut out = vec![0u8];
                    out.extend_from_slice(&stream);
                    return Some((CODEC_MESH_SPEC, out));
                }
            }
            crate::mesh::MeshType::Ply => {
                if let Ok(stream) = PlyCodec::transform_ply_stream(data) {
                    let mut out = vec![1u8];
                    out.extend_from_slice(&stream);
                    return Some((CODEC_MESH_SPEC, out));
                }
            }
            crate::mesh::MeshType::Obj => {
                if let Ok(stream) = crate::mesh::obj::transform_obj_stream(data) {
                    let mut out = vec![2u8];
                    out.extend_from_slice(&stream);
                    return Some((CODEC_MESH_SPEC, out));
                }
            }
        }
    }

    if is_tabular(data) {
        if let Ok(stream) = crate::tabular::transform_tabular_stream(data) {
            return Some((CODEC_TABULAR_SPEC, stream));
        }
    }

    if is_gcode(data) {
        if let Ok(stream) = GcodeCodec::transform_gcode_stream(data) {
            return Some((CODEC_GCODE_SPEC, stream));
        }
    }

    if is_numeric_float32(data) {
        if let Ok(stream) = crate::numeric::transform_numeric_stream(data) {
            return Some((CODEC_NUMERIC_SPEC, stream));
        }
    }

    if data.starts_with(b"PK\x03\x04") || data.starts_with(b"\x1F\x8B\x08") {
        if let Some(opened) = crate::archive::container_opener::open_container_if_applicable(data) {
            let mut out = Vec::new();
            let recipe = opened.serialize_recipe();
            out.extend_from_slice(&(recipe.len() as u32).to_le_bytes());
            out.extend_from_slice(&recipe);
            out.extend_from_slice(&(opened.uncompressed_streams.len() as u32).to_le_bytes());
            for s in &opened.uncompressed_streams {
                out.extend_from_slice(&(s.len() as u32).to_le_bytes());
                out.extend_from_slice(s);
            }
            return Some((crate::format::CODEC_CONTAINER_SPEC, out));
        }
    }

    None
}

/// Untransform pure structural stream back into exact original raw bytes.
pub fn specialist_untransform_stream(codec_id: u8, stream: &[u8]) -> Result<Vec<u8>, DmcError> {
    match codec_id {
        CODEC_STORED => Ok(stream.to_vec()),
        CODEC_AUDIO_SPEC => crate::audio::untransform_audio_stream(stream),
        CODEC_MESH_SPEC => {
            if stream.is_empty() {
                return Err(DmcError::UnexpectedEof { expected: 1, available: 0 });
            }
            match stream[0] {
                0 => StlCodec::untransform_binary_stl_stream(&stream[1..]).map_err(DmcError::CorruptPayload),
                1 => PlyCodec::untransform_ply_stream(&stream[1..]).map_err(DmcError::CorruptPayload),
                2 => crate::mesh::obj::untransform_obj_stream(&stream[1..]),
                _ => Err(DmcError::CorruptPayload(format!("Unknown mesh sub-type {}", stream[0]))),
            }
        }
        CODEC_GCODE_SPEC => GcodeCodec::untransform_gcode_stream(stream).map_err(DmcError::CorruptPayload),
        CODEC_TABULAR_SPEC => crate::tabular::untransform_tabular_stream(stream),
        CODEC_NUMERIC_SPEC => crate::numeric::untransform_numeric_stream(stream),
        crate::format::CODEC_CONTAINER_SPEC => {
            if stream.len() < 4 {
                return Err(DmcError::CorruptPayload("Truncated container stream".to_string()));
            }
            let recipe_len = u32::from_le_bytes([stream[0], stream[1], stream[2], stream[3]]) as usize;
            let mut offset = 4;
            if stream.len() < offset + recipe_len + 4 {
                return Err(DmcError::CorruptPayload("Truncated recipe payload".to_string()));
            }
            let (mut recipe, _) = crate::archive::container_opener::ContainerOpenResult::deserialize_recipe(&stream[offset..offset + recipe_len])?;
            offset += recipe_len;
            let num_streams = u32::from_le_bytes([stream[offset], stream[offset+1], stream[offset+2], stream[offset+3]]) as usize;
            offset += 4;
            recipe.uncompressed_streams.clear();
            for _ in 0..num_streams {
                if stream.len() < offset + 4 {
                    return Err(DmcError::CorruptPayload("Truncated uncompressed stream length".to_string()));
                }
                let slen = u32::from_le_bytes([stream[offset], stream[offset+1], stream[offset+2], stream[offset+3]]) as usize;
                offset += 4;
                if stream.len() < offset + slen {
                    return Err(DmcError::CorruptPayload("Truncated uncompressed stream payload".to_string()));
                }
                recipe.uncompressed_streams.push(stream[offset..offset + slen].to_vec());
                offset += slen;
            }
            crate::archive::container_opener::reconstruct_container(&recipe)
        }
        _ => Err(DmcError::InvalidCodec(codec_id)),
    }
}


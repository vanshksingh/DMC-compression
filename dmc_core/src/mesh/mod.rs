//! DMC 5.0 Lossless 3D Mesh Specialist Codec Suite (STL, PLY, OBJ).
//! Provides intelligent format sniffing, vertex deduplication, normal prediction,
//! IEEE-754 bit-plane shuffling, and stream separation.

pub mod obj;
pub mod ply;
pub mod stl;

use crate::error::DmcError;
use obj::{is_obj, obj_compress, obj_decompress};
use ply::PlyCodec;
use stl::StlCodec;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MeshType {
    StlBinary,
    Ply,
    Obj,
}

/// Detect if raw bytes represent a supported 3D mesh format.
pub fn detect_mesh_format(data: &[u8]) -> Option<MeshType> {
    if data.starts_with(b"ply\n") || data.starts_with(b"ply\r\n") {
        return Some(MeshType::Ply);
    }

    if data.len() >= 84 {
        let num_triangles = u32::from_le_bytes([data[80], data[81], data[82], data[83]]) as usize;
        if data.len() == 84 + num_triangles * 50 {
            return Some(MeshType::StlBinary);
        }
    }

    if is_obj(data) {
        return Some(MeshType::Obj);
    }

    None
}

/// Compress 3D mesh data using format-specific specialist transforms.
pub fn mesh_compress(data: &[u8]) -> Result<Vec<u8>, DmcError> {
    let mesh_type = detect_mesh_format(data)
        .ok_or_else(|| DmcError::CorruptPayload("Unknown or unsupported mesh format".to_string()))?;

    let mut out = Vec::new();
    match mesh_type {
        MeshType::StlBinary => {
            out.push(0u8); // Sub-codec: STL
            let (comp, w, h) = StlCodec::compress_binary_stl(data)
                .map_err(|e| DmcError::CorruptPayload(e))?;
            out.extend_from_slice(&w.to_le_bytes());
            out.extend_from_slice(&h.to_le_bytes());
            out.extend_from_slice(&comp);
        }
        MeshType::Ply => {
            out.push(1u8); // Sub-codec: PLY
            let (comp, w, h) = PlyCodec::compress_ply(data)
                .map_err(|e| DmcError::CorruptPayload(e))?;
            out.extend_from_slice(&w.to_le_bytes());
            out.extend_from_slice(&h.to_le_bytes());
            out.extend_from_slice(&comp);
        }
        MeshType::Obj => {
            out.push(2u8); // Sub-codec: OBJ
            let comp = obj_compress(data)?;
            out.extend_from_slice(&comp);
        }
    }

    Ok(out)
}

/// Decompress 3D mesh data back to exact original bytes.
pub fn mesh_decompress(data: &[u8], orig_len: usize) -> Result<Vec<u8>, DmcError> {
    if data.is_empty() {
        return Err(DmcError::UnexpectedEof { expected: 1, available: 0 });
    }

    let sub_codec = data[0];
    let payload = &data[1..];

    match sub_codec {
        0 => {
            if payload.len() < 8 {
                return Err(DmcError::UnexpectedEof { expected: 8, available: payload.len() });
            }
            let w = u32::from_le_bytes([payload[0], payload[1], payload[2], payload[3]]) as usize;
            let h = u32::from_le_bytes([payload[4], payload[5], payload[6], payload[7]]) as usize;
            StlCodec::decompress_binary_stl(&payload[8..], w, h).map_err(|e| DmcError::CorruptPayload(e))
        }
        1 => {
            if payload.len() < 8 {
                return Err(DmcError::UnexpectedEof { expected: 8, available: payload.len() });
            }
            let w = u32::from_le_bytes([payload[0], payload[1], payload[2], payload[3]]) as usize;
            let h = u32::from_le_bytes([payload[4], payload[5], payload[6], payload[7]]) as usize;
            PlyCodec::decompress_ply(&payload[8..], w, h).map_err(|e| DmcError::CorruptPayload(e))
        }
        2 => obj_decompress(payload, orig_len),
        _ => Err(DmcError::InvalidCodec(sub_codec)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mesh_dev_files() {
        let dev_manifest_path = "../manifests/manifest_dev.json";
        if !std::path::Path::new(dev_manifest_path).exists() {
            return;
        }

        let content = std::fs::read_to_string(dev_manifest_path).unwrap();
        let mut total_raw = 0usize;
        let mut total_comp = 0usize;

        for line in content.lines() {
            if line.contains("\"rel_path\":") && line.contains("real_datasets/meshes/") {
                let parts: Vec<&str> = line.split('"').collect();
                if parts.len() >= 4 {
                    let rel_path = parts[3];
                    let full_path = format!("../{}", rel_path);
                    if let Ok(raw) = std::fs::read(&full_path) {
                        if detect_mesh_format(&raw).is_some() {
                            let comp = mesh_compress(&raw).expect("Mesh compress failed on DEV file");
                            let decomp = mesh_decompress(&comp, raw.len()).expect("Mesh decompress failed on DEV file");
                            assert_eq!(decomp, raw, "Exact roundtrip failed on {}", rel_path);
                            total_raw += raw.len();
                            total_comp += comp.len();
                            println!(
                                "  [DEV Mesh] {}: raw={} -> comp={} (ratio={:.2}x)",
                                rel_path,
                                raw.len(),
                                comp.len(),
                                raw.len() as f64 / comp.len() as f64
                            );
                        }
                    }
                }
            }
        }

        if total_raw > 0 {
            println!(
                "TOTAL DEV Mesh: raw={} -> dmc_mesh={} (overall ratio={:.2}x)",
                total_raw,
                total_comp,
                total_raw as f64 / total_comp as f64
            );
        }
    }
}

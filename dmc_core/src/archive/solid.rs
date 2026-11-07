//! DMC 7.0 Solid Multi-File Archive Engine.
//! Implements multi-file solid streaming, container opening, similarity clustering,
//! deduplication, and 100% bit-exact reconstruction.

use crate::archive::container_opener::{
    open_container_if_applicable, reconstruct_container, ContainerOpenResult,
};
use crate::checksum::crc32c;
use crate::error::DmcError;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

pub const DMC7_ARCHIVE_MAGIC: &[u8; 8] = b"DMC7ARC\x01";

#[derive(Clone, Debug)]
pub struct ArchiveFileEntry {
    pub rel_path: String,
    pub original_size: u64,
    pub original_crc32c: u32,
    pub mode: u32,
    pub is_container: bool,
    pub container_recipe: Option<ContainerOpenResult>,
    pub solid_stream_offsets: Vec<(usize, usize)>, // (solid_offset, len) for each stream
}

#[derive(Clone, Debug)]
pub struct SolidChunk {
    pub codec_id: u8,
    pub uncompressed_size: u32,
    pub compressed_data: Vec<u8>,
}

#[derive(Clone, Debug)]
pub struct ArchivePackage {
    pub files: Vec<ArchiveFileEntry>,
    pub solid_chunks: Vec<SolidChunk>,
}

/// Categorizes a stream/filename for optimal solid clustering.
pub fn file_category_priority(filename: &str) -> u8 {
    let lower = filename.to_lowercase();
    if lower.ends_with(".xml") || lower.ends_with(".html") || lower.ends_with(".htm")
        || lower.ends_with(".json") || lower.ends_with(".yaml") || lower.ends_with(".yml")
        || lower.ends_with(".txt") || lower.ends_with(".md") || lower.ends_with(".rst") {
        0 // Group 0: Markup & Prose
    } else if lower.ends_with(".rs") || lower.ends_with(".c") || lower.ends_with(".cpp")
        || lower.ends_with(".h") || lower.ends_with(".hpp") || lower.ends_with(".py")
        || lower.ends_with(".js") || lower.ends_with(".ts") || lower.ends_with(".go")
        || lower.ends_with(".java") || lower.ends_with(".sh") {
        1 // Group 1: Source code
    } else if lower.ends_with(".csv") || lower.ends_with(".tsv") {
        2 // Group 2: Tabular
    } else {
        3 // Group 3: Binary & other
    }
}

pub struct SolidArchiveBuilder {
    pub chunk_size: usize,
}

impl Default for SolidArchiveBuilder {
    fn default() -> Self {
        Self {
            chunk_size: 16 * 1024 * 1024, // 16 MiB default solid chunk
        }
    }
}

impl SolidArchiveBuilder {
    pub fn new(chunk_size: usize) -> Self {
        Self { chunk_size: chunk_size.max(1024 * 1024) }
    }

    /// Pack a list of files or directory into an in-memory ArchivePackage.
    pub fn build_archive_from_directory<P: AsRef<Path>>(&self, root_dir: P) -> Result<ArchivePackage, DmcError> {
        let root = root_dir.as_ref();
        let mut file_paths = Vec::new();
        Self::collect_files_recursive(root, root, &mut file_paths)?;

        let mut file_entries = Vec::new();
        // Intermediate stream items: (priority, path_key, stream_bytes, file_idx, sub_idx)
        let mut intermediate_streams: Vec<(u8, String, Vec<u8>, usize, usize)> = Vec::new();

        for (idx, (full_path, rel_path)) in file_paths.iter().enumerate() {
            let raw_bytes = fs::read(full_path).map_err(|e| DmcError::CorruptPayload(e.to_string()))?;
            let orig_len = raw_bytes.len() as u64;
            let orig_crc = crc32c(&raw_bytes);
            let mode = 0o644u32; // Standard file mode

            if let Some(container_res) = open_container_if_applicable(&raw_bytes) {
                let mut offsets_placeholder = Vec::new();
                for (sub_idx, uncomp) in container_res.uncompressed_streams.iter().enumerate() {
                    let sub_name = format!("{}_part{}", rel_path, sub_idx);
                    let priority = file_category_priority(&sub_name);
                    intermediate_streams.push((priority, sub_name, uncomp.clone(), idx, sub_idx));
                    offsets_placeholder.push((0, uncomp.len()));
                }

                file_entries.push(ArchiveFileEntry {
                    rel_path: rel_path.clone(),
                    original_size: orig_len,
                    original_crc32c: orig_crc,
                    mode,
                    is_container: true,
                    container_recipe: Some(container_res),
                    solid_stream_offsets: offsets_placeholder,
                });
            } else {
                let priority = file_category_priority(rel_path);
                intermediate_streams.push((priority, rel_path.clone(), raw_bytes.clone(), idx, 0));

                file_entries.push(ArchiveFileEntry {
                    rel_path: rel_path.clone(),
                    original_size: orig_len,
                    original_crc32c: orig_crc,
                    mode,
                    is_container: false,
                    container_recipe: None,
                    solid_stream_offsets: vec![(0, raw_bytes.len())],
                });
            }
        }

        // Sort intermediate streams by priority, then path_key for maximum solid similarity
        intermediate_streams.sort_by(|a, b| {
            a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1))
        });

        // Assemble solid buffer with cross-file deduplication
        let mut solid_buffer = Vec::new();
        let mut block_dedup: HashMap<u64, (usize, usize)> = HashMap::new(); // hash -> (solid_offset, len)

        for (_prio, _name, stream_bytes, file_idx, sub_idx) in intermediate_streams {
            let stream_crc = (crc32c(&stream_bytes) as u64) | ((stream_bytes.len() as u64) << 32);
            let (assigned_offset, assigned_len) = if stream_bytes.len() >= 4096 && block_dedup.contains_key(&stream_crc) {
                let &(prev_off, prev_len) = block_dedup.get(&stream_crc).unwrap();
                if &solid_buffer[prev_off..prev_off + prev_len] == &stream_bytes[..] {
                    (prev_off, prev_len)
                } else {
                    let off = solid_buffer.len();
                    solid_buffer.extend_from_slice(&stream_bytes);
                    block_dedup.insert(stream_crc, (off, stream_bytes.len()));
                    (off, stream_bytes.len())
                }
            } else {
                let off = solid_buffer.len();
                solid_buffer.extend_from_slice(&stream_bytes);
                if stream_bytes.len() >= 4096 {
                    block_dedup.insert(stream_crc, (off, stream_bytes.len()));
                }
                (off, stream_bytes.len())
            };

            file_entries[file_idx].solid_stream_offsets[sub_idx] = (assigned_offset, assigned_len);
        }

        // Compress solid buffer into solid chunks
        let mut solid_chunks = Vec::new();
        if solid_buffer.is_empty() {
            return Ok(ArchivePackage { files: file_entries, solid_chunks });
        }

        for chunk_slice in solid_buffer.chunks(self.chunk_size) {
            let uncompressed_size = chunk_slice.len() as u32;
            // Compress with Tuned LZMA2 / Zstd
            let compressed_data = Self::compress_solid_chunk(chunk_slice)?;
            solid_chunks.push(SolidChunk {
                codec_id: 1, // LZMA2/Zstd hybrid solid codec
                uncompressed_size,
                compressed_data,
            });
        }

        Ok(ArchivePackage { files: file_entries, solid_chunks })
    }

    /// Compress a single solid chunk using tuned LZMA2 or Zstd-22.
    pub fn compress_solid_chunk(data: &[u8]) -> Result<Vec<u8>, DmcError> {
        // 1. Try tuned LZMA2
        let lzma_res = crate::entropy::paq_cm::lzma_compress_tuned(data, 2, 0, 0);
        // 2. Try Zstd-22
        let zstd_res = zstd::bulk::compress(data, 22);

        match (lzma_res, zstd_res) {
            (Ok(lz), Ok(zs)) => {
                if lz.len() <= zs.len() {
                    let mut out = Vec::with_capacity(1 + lz.len());
                    out.push(1u8); // LZMA2
                    out.extend_from_slice(&lz);
                    Ok(out)
                } else {
                    let mut out = Vec::with_capacity(1 + zs.len());
                    out.push(2u8); // Zstd-22
                    out.extend_from_slice(&zs);
                    Ok(out)
                }
            }
            (Ok(lz), Err(_)) => {
                let mut out = Vec::with_capacity(1 + lz.len());
                out.push(1u8);
                out.extend_from_slice(&lz);
                Ok(out)
            }
            (Err(_), Ok(zs)) => {
                let mut out = Vec::with_capacity(1 + zs.len());
                out.push(2u8);
                out.extend_from_slice(&zs);
                Ok(out)
            }
            (Err(e), Err(_)) => Err(e),
        }
    }

    /// Decompress a single solid chunk.
    pub fn decompress_solid_chunk(chunk: &SolidChunk) -> Result<Vec<u8>, DmcError> {
        if chunk.compressed_data.is_empty() {
            return Ok(Vec::new());
        }
        let tag = chunk.compressed_data[0];
        let payload = &chunk.compressed_data[1..];
        let uncomp_len = chunk.uncompressed_size as usize;

        match tag {
            1 => crate::entropy::paq_cm::lzma_decompress(payload),
            2 => zstd::bulk::decompress(payload, uncomp_len)
                .map_err(|e| DmcError::CorruptPayload(e.to_string())),
            _ => Err(DmcError::InvalidCodec(tag)),
        }
    }

    /// Serializes entire ArchivePackage into a single standalone `.dmc` archive binary stream.
    pub fn serialize_archive(pkg: &ArchivePackage) -> Vec<u8> {
        let mut out = Vec::new();

        // 1. Serialize manifest table (files, container recipes, stream offsets)
        let mut manifest_bytes = Vec::new();
        manifest_bytes.extend_from_slice(&(pkg.files.len() as u32).to_le_bytes());
        for f in &pkg.files {
            let path_bytes = f.rel_path.as_bytes();
            manifest_bytes.extend_from_slice(&(path_bytes.len() as u16).to_le_bytes());
            manifest_bytes.extend_from_slice(path_bytes);
            manifest_bytes.extend_from_slice(&f.original_size.to_le_bytes());
            manifest_bytes.extend_from_slice(&f.original_crc32c.to_le_bytes());
            manifest_bytes.extend_from_slice(&f.mode.to_le_bytes());
            manifest_bytes.push(if f.is_container { 1 } else { 0 });

            if let Some(recipe) = &f.container_recipe {
                let recipe_bytes = recipe.serialize_recipe();
                manifest_bytes.extend_from_slice(&(recipe_bytes.len() as u32).to_le_bytes());
                manifest_bytes.extend_from_slice(&recipe_bytes);
            } else {
                manifest_bytes.extend_from_slice(&0u32.to_le_bytes());
            }

            manifest_bytes.extend_from_slice(&(f.solid_stream_offsets.len() as u16).to_le_bytes());
            for &(off, len) in &f.solid_stream_offsets {
                manifest_bytes.extend_from_slice(&(off as u64).to_le_bytes());
                manifest_bytes.extend_from_slice(&(len as u64).to_le_bytes());
            }
        }

        let comp_manifest = crate::entropy::paq_cm::lzma_compress_tuned(&manifest_bytes, 2, 0, 0)
            .unwrap_or_else(|_| manifest_bytes.clone());

        out.extend_from_slice(DMC7_ARCHIVE_MAGIC);
        out.extend_from_slice(&(pkg.solid_chunks.len() as u32).to_le_bytes());
        out.extend_from_slice(&(manifest_bytes.len() as u32).to_le_bytes());
        out.extend_from_slice(&(comp_manifest.len() as u32).to_le_bytes());
        out.extend_from_slice(&comp_manifest);

        // 2. Solid chunks
        for chunk in &pkg.solid_chunks {
            out.push(chunk.codec_id);
            out.extend_from_slice(&chunk.uncompressed_size.to_le_bytes());
            out.extend_from_slice(&(chunk.compressed_data.len() as u32).to_le_bytes());
            out.extend_from_slice(&chunk.compressed_data);
        }

        out
    }

    /// Deserializes entire ArchivePackage from binary stream.
    pub fn deserialize_archive(data: &[u8]) -> Result<ArchivePackage, DmcError> {
        if data.len() < 20 || &data[0..8] != DMC7_ARCHIVE_MAGIC {
            return Err(DmcError::CorruptPayload("Not a valid DMC 7.0 archive".to_string()));
        }

        let num_chunks = u32::from_le_bytes([data[8], data[9], data[10], data[11]]) as usize;
        let _manifest_uncomp_len = u32::from_le_bytes([data[12], data[13], data[14], data[15]]) as usize;
        let manifest_comp_len = u32::from_le_bytes([data[16], data[17], data[18], data[19]]) as usize;
        let mut offset = 20;

        if data.len() < offset + manifest_comp_len {
            return Err(DmcError::CorruptPayload("Truncated compressed manifest".to_string()));
        }

        let comp_manifest = &data[offset..offset + manifest_comp_len];
        offset += manifest_comp_len;

        let manifest_bytes = crate::entropy::paq_cm::lzma_decompress(comp_manifest)?;
        if manifest_bytes.len() < 4 {
            return Err(DmcError::CorruptPayload("Truncated uncompressed manifest".to_string()));
        }

        let num_files = u32::from_le_bytes([
            manifest_bytes[0], manifest_bytes[1], manifest_bytes[2], manifest_bytes[3]
        ]) as usize;
        let mut m_off = 4;

        let mut files = Vec::with_capacity(num_files);
        for _ in 0..num_files {
            if manifest_bytes.len() < m_off + 2 {
                return Err(DmcError::CorruptPayload("Truncated file table".to_string()));
            }
            let fn_len = u16::from_le_bytes([manifest_bytes[m_off], manifest_bytes[m_off+1]]) as usize;
            m_off += 2;

            if manifest_bytes.len() < m_off + fn_len + 8 + 4 + 4 + 1 + 4 {
                return Err(DmcError::CorruptPayload("Truncated file entry".to_string()));
            }
            let rel_path = String::from_utf8_lossy(&manifest_bytes[m_off..m_off + fn_len]).to_string();
            m_off += fn_len;

            let original_size = u64::from_le_bytes([
                manifest_bytes[m_off], manifest_bytes[m_off+1], manifest_bytes[m_off+2], manifest_bytes[m_off+3],
                manifest_bytes[m_off+4], manifest_bytes[m_off+5], manifest_bytes[m_off+6], manifest_bytes[m_off+7]
            ]);
            m_off += 8;

            let original_crc32c = u32::from_le_bytes([
                manifest_bytes[m_off], manifest_bytes[m_off+1], manifest_bytes[m_off+2], manifest_bytes[m_off+3]
            ]);
            m_off += 4;

            let mode = u32::from_le_bytes([
                manifest_bytes[m_off], manifest_bytes[m_off+1], manifest_bytes[m_off+2], manifest_bytes[m_off+3]
            ]);
            m_off += 4;

            let is_container = manifest_bytes[m_off] != 0;
            m_off += 1;

            let recipe_len = u32::from_le_bytes([
                manifest_bytes[m_off], manifest_bytes[m_off+1], manifest_bytes[m_off+2], manifest_bytes[m_off+3]
            ]) as usize;
            m_off += 4;

            let container_recipe = if recipe_len > 0 {
                if manifest_bytes.len() < m_off + recipe_len {
                    return Err(DmcError::CorruptPayload("Truncated recipe".to_string()));
                }
                let (r, _) = ContainerOpenResult::deserialize_recipe(&manifest_bytes[m_off..m_off + recipe_len])?;
                m_off += recipe_len;
                Some(r)
            } else {
                None
            };

            if manifest_bytes.len() < m_off + 2 {
                return Err(DmcError::CorruptPayload("Truncated solid stream count".to_string()));
            }
            let stream_count = u16::from_le_bytes([manifest_bytes[m_off], manifest_bytes[m_off+1]]) as usize;
            m_off += 2;

            let mut solid_stream_offsets = Vec::with_capacity(stream_count);
            for _ in 0..stream_count {
                if manifest_bytes.len() < m_off + 16 {
                    return Err(DmcError::CorruptPayload("Truncated stream offset".to_string()));
                }
                let off = u64::from_le_bytes([
                    manifest_bytes[m_off], manifest_bytes[m_off+1], manifest_bytes[m_off+2], manifest_bytes[m_off+3],
                    manifest_bytes[m_off+4], manifest_bytes[m_off+5], manifest_bytes[m_off+6], manifest_bytes[m_off+7]
                ]) as usize;
                m_off += 8;
                let len = u64::from_le_bytes([
                    manifest_bytes[m_off], manifest_bytes[m_off+1], manifest_bytes[m_off+2], manifest_bytes[m_off+3],
                    manifest_bytes[m_off+4], manifest_bytes[m_off+5], manifest_bytes[m_off+6], manifest_bytes[m_off+7]
                ]) as usize;
                m_off += 8;
                solid_stream_offsets.push((off, len));
            }

            files.push(ArchiveFileEntry {
                rel_path,
                original_size,
                original_crc32c,
                mode,
                is_container,
                container_recipe,
                solid_stream_offsets,
            });
        }

        let mut solid_chunks = Vec::with_capacity(num_chunks);
        for _ in 0..num_chunks {
            if data.len() < offset + 1 + 4 + 4 {
                return Err(DmcError::CorruptPayload("Truncated solid chunk header".to_string()));
            }
            let codec_id = data[offset];
            let uncompressed_size = u32::from_le_bytes([data[offset+1], data[offset+2], data[offset+3], data[offset+4]]);
            let comp_len = u32::from_le_bytes([data[offset+5], data[offset+6], data[offset+7], data[offset+8]]) as usize;
            offset += 9;

            if data.len() < offset + comp_len {
                return Err(DmcError::CorruptPayload("Truncated solid chunk payload".to_string()));
            }
            let compressed_data = data[offset..offset + comp_len].to_vec();
            offset += comp_len;

            solid_chunks.push(SolidChunk {
                codec_id,
                uncompressed_size,
                compressed_data,
            });
        }

        Ok(ArchivePackage { files, solid_chunks })
    }

    /// Extract all files from ArchivePackage into target directory, verifying 100% bit-exact checksums.
    pub fn extract_archive<P: AsRef<Path>>(pkg: &ArchivePackage, out_dir: P) -> Result<(), DmcError> {
        let out_root = out_dir.as_ref();
        fs::create_dir_all(out_root).map_err(|e| DmcError::CorruptPayload(e.to_string()))?;

        // 1. Decompress solid chunks into solid stream
        let mut solid_buffer = Vec::new();
        for chunk in &pkg.solid_chunks {
            let decompressed = Self::decompress_solid_chunk(chunk)?;
            solid_buffer.extend_from_slice(&decompressed);
        }

        // 2. Reconstruct each file
        for f in &pkg.files {
            let target_path = out_root.join(&f.rel_path);
            if let Some(parent) = target_path.parent() {
                fs::create_dir_all(parent).map_err(|e| DmcError::CorruptPayload(e.to_string()))?;
            }

            let file_bytes = if f.is_container {
                let mut recipe = f.container_recipe.clone().ok_or_else(|| {
                    DmcError::CorruptPayload("Missing container recipe".to_string())
                })?;

                recipe.uncompressed_streams.clear();
                for &(off, len) in &f.solid_stream_offsets {
                    if off + len > solid_buffer.len() {
                        return Err(DmcError::CorruptPayload("Solid buffer read out of bounds".to_string()));
                    }
                    recipe.uncompressed_streams.push(solid_buffer[off..off + len].to_vec());
                }

                reconstruct_container(&recipe)?
            } else {
                if f.solid_stream_offsets.is_empty() {
                    Vec::new()
                } else {
                    let (off, len) = f.solid_stream_offsets[0];
                    if off + len > solid_buffer.len() {
                        return Err(DmcError::CorruptPayload("Solid buffer read out of bounds".to_string()));
                    }
                    solid_buffer[off..off + len].to_vec()
                }
            };

            // Verify bit-exact CRC32C
            let actual_crc = crc32c(&file_bytes);
            if actual_crc != f.original_crc32c || (file_bytes.len() as u64) != f.original_size {
                return Err(DmcError::ChunkChecksumMismatch {
                    chunk_index: 0,
                    expected: f.original_crc32c,
                    found: actual_crc,
                });
            }

            fs::write(&target_path, &file_bytes).map_err(|e| DmcError::CorruptPayload(e.to_string()))?;
        }

        Ok(())
    }

    fn collect_files_recursive(root: &Path, current: &Path, out: &mut Vec<(PathBuf, String)>) -> Result<(), DmcError> {
        if current.is_file() {
            let rel = current.strip_prefix(root).unwrap_or(current).to_string_lossy().to_string();
            out.push((current.to_path_buf(), rel));
            return Ok(());
        }

        let entries = fs::read_dir(current).map_err(|e| DmcError::CorruptPayload(e.to_string()))?;
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                Self::collect_files_recursive(root, &path, out)?;
            } else if path.is_file() {
                let rel = path.strip_prefix(root).unwrap_or(&path).to_string_lossy().to_string();
                out.push((path, rel));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_solid_archive_roundtrip() {
        let temp_dir = std::env::temp_dir().join("dmc7_solid_test_in");
        let _ = fs::remove_dir_all(&temp_dir);
        fs::create_dir_all(&temp_dir).unwrap();

        let f1_content = b"File 1 content with repeating text patterns in XML <w:p>Heading</w:p>";
        let f2_content = b"File 2 content with source code: fn main() { println!(\"DMC 7.0\"); }";
        fs::write(temp_dir.join("doc.xml"), f1_content).unwrap();
        fs::write(temp_dir.join("main.rs"), f2_content).unwrap();

        let builder = SolidArchiveBuilder::default();
        let pkg = builder.build_archive_from_directory(&temp_dir).expect("build archive failed");
        assert_eq!(pkg.files.len(), 2);

        let serialized = SolidArchiveBuilder::serialize_archive(&pkg);
        assert!(!serialized.is_empty());

        let deserialized = SolidArchiveBuilder::deserialize_archive(&serialized).expect("deserialize failed");
        assert_eq!(deserialized.files.len(), 2);

        let out_dir = std::env::temp_dir().join("dmc7_solid_test_out");
        let _ = fs::remove_dir_all(&out_dir);
        SolidArchiveBuilder::extract_archive(&deserialized, &out_dir).expect("extract failed");

        let r1 = fs::read(out_dir.join("doc.xml")).unwrap();
        let r2 = fs::read(out_dir.join("main.rs")).unwrap();
        assert_eq!(&r1[..], &f1_content[..]);
        assert_eq!(&r2[..], &f2_content[..]);

        let _ = fs::remove_dir_all(&temp_dir);
        let _ = fs::remove_dir_all(&out_dir);
    }

    #[test]
    fn test_solid_archive_with_containers() {
        use crate::archive::container_opener::deflate_raw;

        let temp_dir = std::env::temp_dir().join("dmc7_solid_container_test_in");
        let _ = fs::remove_dir_all(&temp_dir);
        fs::create_dir_all(&temp_dir).unwrap();

        // 1. Regular file
        let txt_content = b"Regular plain text file with instructions.";
        fs::write(temp_dir.join("readme.txt"), txt_content).unwrap();

        // 2. Mock Gzip file (container)
        let gz_payload = b"Gzip inner uncompressed payload repeating XML data <item>value</item>";
        let comp = deflate_raw(gz_payload, 6, 8, 0).unwrap();
        let mut gz = Vec::new();
        gz.extend_from_slice(&[0x1F, 0x8B, 0x08, 0x00, 0, 0, 0, 0, 2, 3]);
        gz.extend_from_slice(&comp);
        let crc = crc32c(gz_payload);
        gz.extend_from_slice(&crc.to_le_bytes());
        gz.extend_from_slice(&(gz_payload.len() as u32).to_le_bytes());
        fs::write(temp_dir.join("data.xml.gz"), &gz).unwrap();

        let builder = SolidArchiveBuilder::default();
        let pkg = builder.build_archive_from_directory(&temp_dir).expect("build archive failed");
        assert_eq!(pkg.files.len(), 2);
        assert!(pkg.files.iter().any(|f| f.is_container));

        let serialized = SolidArchiveBuilder::serialize_archive(&pkg);
        let deserialized = SolidArchiveBuilder::deserialize_archive(&serialized).expect("deserialize failed");

        let out_dir = std::env::temp_dir().join("dmc7_solid_container_test_out");
        let _ = fs::remove_dir_all(&out_dir);
        SolidArchiveBuilder::extract_archive(&deserialized, &out_dir).expect("extract failed");

        let r_txt = fs::read(out_dir.join("readme.txt")).unwrap();
        let r_gz = fs::read(out_dir.join("data.xml.gz")).unwrap();
        assert_eq!(&r_txt[..], &txt_content[..]);
        assert_eq!(&r_gz[..], &gz[..], "Container exact byte reconstruction failed!");

        let _ = fs::remove_dir_all(&temp_dir);
        let _ = fs::remove_dir_all(&out_dir);
    }
}

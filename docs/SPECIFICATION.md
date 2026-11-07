# DMC 7.0 Container & Chunk Specification

**Author / Lead Researcher:** vanshksingh  
**Project:** DMC 7.0 (Dynamic Multidimensional Compression)  
**Standard Extensions:** `.dmc` (single-file / stream), `.dmca` (solid multi-file archive)  
**Byte Order:** Little-Endian for all multi-byte integers unless explicitly noted  
**Status:** Frozen Production Specification (`dmc-v7-research` branch)  

---

## 1. Universal Container Layouts

To eliminate framing overhead across all data scales while preserving 100% bit-exact losslessness, DMC 7.0 specifies three tiered container layouts based on input size:

```
Tier 1: Sub-1 KB Micro Container (2-Byte Header + Static Shipped Prior)
+---------------+---------------+---------------------------------------+
| Byte 0 (Flag) | Byte 1 (Size) | Compressed Payload (using 2KB Prior)  |
| 1 Byte        | 1 Byte        | Variable Length                       |
+---------------+---------------+---------------------------------------+

Tier 2: Single-Chunk Container (5-Byte Compact Header for 1 KB to 64 MB)
+---------------+---------------+-----------------------+---------------+
| Magic (0x5C)  | Codec ID      | Uncompressed Len (LE) | Payload       |
| 1 Byte        | 1 Byte        | 32-bit Integer        | Variable Len  |
+---------------+---------------+-----------------------+---------------+

Tier 3: Multi-Chunk Universal Container (18-Byte Header for Multi-Chunk Streams)
+-------------------------------+-----------------------+---------------+
| Dmc5Header (18 Bytes)         | Chunk 0 Header (13 B) | Chunk 0 Data  | ...
+-------------------------------+-----------------------+---------------+
```

---

## 2. Header Specifications

### 2.1 Tier 1: Sub-1 KB Compact Header (2 Bytes)
Used when input length $< 1,024$ bytes and compact mode is enabled:
- **Byte 0:** `(0x80) | ((codec_tag & 0x07) << 4) | (((uncompressed_len >> 8) & 0x03))`
  - Bit 7: `1` (indicates compact 2-byte header).
  - Bits 6..4: Codec tag:
    - `0 = STORED`
    - `1 = ZSTD_WITH_PRIOR` (compressed against static 2,048-byte dictionary)
    - `2 = BROTLI`
    - `3 = ZSTD_RAW`
    - `4 = BZIP2`
    - `5 = SPECIALIST`
  - Bits 1..0: Most significant 2 bits of 10-bit uncompressed length (0..1023).
- **Byte 1:** Least significant 8 bits of uncompressed length.
- **Shipped Prior:** Employs canonical 2,048-byte static dictionary table defined in `dmc_core/src/prior_dict.rs`.

### 2.2 Tier 2: Single-Chunk Header (5 Bytes)
Used for single-chunk payloads (1 KB to 64 MB):
- **Byte 0:** Magic identifier `0x5C` (`DMC_COMPACT_5BYTE_MAGIC`).
- **Byte 1:** `codec_id` (u8) identifying encoding strategy.
- **Bytes 2..5:** 32-bit unsigned integer (Little-Endian) specifying exact original uncompressed length.
- **Followed by:** Compressed chunk payload.

### 2.3 Tier 3: Universal Multi-Chunk Header (18 Bytes)
Used when payload spans multiple chunks:
| Offset | Field Name | Data Type | Description |
|---|---|---|---|
| `0x00 .. 0x03` | `magic` | `[u8; 4]` | ASCII `DMC5` (`0x44, 0x4D, 0x43, 0x35`). |
| `0x04` | `version` | `u8` | Container version (`0x05`). |
| `0x05` | `flags` | `u8` | Bit flags: bit 0 = checksummed, bit 1 = solid. |
| `0x06 .. 0x0D` | `original_len` | `u64` (LE) | 64-bit uncompressed file length. |
| `0x0E .. 0x0F` | `chunk_count` | `u16` (LE) | Number of chunks in container (1..65535). |
| `0x10 .. 0x11` | `header_crc16` | `u16` (LE) | CRC-16-CCITT checksum over bytes `0x00..0x0F`. |

### 2.4 Multi-Chunk Header Framing (13 Bytes per Chunk)
Each chunk within a multi-chunk container is preceded by a 13-byte chunk descriptor:
| Offset | Field Name | Data Type | Description |
|---|---|---|---|
| `0x00` | `codec_id` | `u8` | Strategy identifier for this chunk. |
| `0x01 .. 0x04` | `uncompressed_len` | `u32` (LE) | Original byte count of chunk payload. |
| `0x05 .. 0x08` | `compressed_len` | `u32` (LE) | Byte length of compressed chunk payload. |
| `0x09 .. 0x0C` | `chunk_crc32c` | `u32` (LE) | CRC32C (Castagnoli) checksum of uncompressed chunk data. |

---

## 3. Codec Identifiers

| Codec ID | Constant Name | Strategy Description |
|---|---|---|
| `0x00` | `CODEC_STORED` | Uncompressed passthrough (guarantees bounded expansion on noise). |
| `0x01` | `CODEC_FALLBACK_ZSTD` | Zstandard level 22 with ultra/long window. |
| `0x02` | `CODEC_IMAGE_SPEC` | 2D Spatial MED / YCoCg-R / Palette / Wavelet Image Specialist. |
| `0x03` | `CODEC_MESH_SPEC` | 3D Mesh Topological Deduplication & Normal XOR Synthesis. |
| `0x04` | `CODEC_TABULAR_SPEC` | Columnar transposition and delta-varint encoding. |
| `0x05` | `CODEC_GCODE_SPEC` | Kinematic multi-axis trajectory 2nd-order delta modeling. |
| `0x06` | `CODEC_AUDIO_SPEC` | 16-bit PCM Linear Predictive Coding (LPC) & stereo decorrelation. |
| `0x07` | `CODEC_NUMERIC_SPEC` | IEEE-754 floating point bit-shuffling and delta planes. |
| `0x08` | `CODEC_POINTCLOUD_SPEC`| Stride-XOR spatial quantization and morton ordering. |
| `0x09` | `CODEC_TEXT_SPEC` | Word-level predictive dictionary & BWT/MTF clustering. |
| `0x0C` | `CODEC_DMC6_PAQ` | DMC 6.0/7.0 PAQ Context Mixer with APM maps. |
| `0x10` | `CODEC_FALLBACK_BZIP2`| Bzip2 block-sorting fallback (level 9). |
| `0x20` | `CODEC_FALLBACK_BROTLI`| Brotli high-quality LZ77+Huffman fallback (level 9/11). |

---

## 4. Solid Multi-File Archive Format (`.dmca`)

Solid archives bundle multi-file folder hierarchies into contiguous streams with similarity clustering:

### 4.1 Delta Varint File Table Skeleton
To prevent metadata explosion on small folder structures, DMC 7.0 delta-encodes paths:
1. `file_count`: LEB128 varint.
2. For each file entry:
   - `shared_prefix_len`: LEB128 varint (bytes shared with previous file's path).
   - `suffix_len`: LEB128 varint.
   - `suffix_bytes`: UTF-8 path remainder.
   - `file_size`: LEB128 varint.
   - `file_crc32c`: 4-byte CRC32C.
3. Skeleton metadata on small directory skeletons is compressed to **$\le 40$ bytes** (37 bytes measured).

### 4.2 Solid Similarity Clustering
Files are sorted before solid packing:
1. Exact file extension / MIME type clustering.
2. Jaccard similarity ordering over 4-gram structural min-hashes.
3. Continuous solid payload stream passed to container compressor.

---

## 5. Reversible Container Openers

DMC 7.0 includes container opening engines that un-deflate encapsulated streams, compress raw payloads with domain specialists, and reconstruct original container files byte-for-byte:

1. **ZIP / DOCX / XLSX / PPTX / JAR / APK:**
   - Parses local file headers and central directory entries.
   - Deflate stream recovery: performs brute-force parameter estimation (`window_bits`, `mem_level`, `strategy`) or computes XOR bitstream patch to ensure 100% bit-exact reconstruction.
2. **PNG Container Opener (`container_opener.rs`):**
   - Extracts all contiguous `IDAT` chunks into a unified RFC 1950 zlib stream.
   - Reconstructs exact chunk boundaries, chunk CRCs, and ancillary chunks (`IHDR`, `PLTE`, `tEXt`, `IEND`).
3. **JPEG Container Opener (`images/jpeg.rs`):**
   - Parses SOI, APPn, DQT, SOF, DHT, SOS, and EOI markers.
   - Separates marker structural syntax from entropy scan data.
4. **PDF Container Opener (`archive/pdf.rs`):**
   - Identifies `/Filter /FlateDecode` streams in PDF objects.
   - Inflates inner payloads for text/image context modeling while maintaining original xref offsets.

---

## 6. Video Specialist Frame Differencing (`video/mod.rs`)

Lossless frame sequence encoding:
- **Keyframes (I-frames, flag `0x00`):** Raw spatial pixel planes.
- **Predictive Frames (P-frames, flag `0x01`):** Temporal delta differencing:
  $$\Delta_t(x, y) = F_t(x, y) \ominus F_{t-1}(x, y) \pmod{256}$$
- Reversibility: Decoded via exact modular addition $F_t = F_{t-1} \oplus \Delta_t \pmod{256}$.

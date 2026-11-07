# DMC 7.0 Architectural Limitations & Engineering Trade-Offs

**Author / Lead Researcher:** vanshksingh  
**Project:** DMC 7.0 (Dynamic Multidimensional Compression)  
**Status:** Frozen Production Benchmark (`dmc-v7-research` branch)  
**Date:** November 2026  
**Compliance:** Rule 4 & Rule 6 of the DMC Rules of Evidence (Mandatory honest reporting of losses and structural boundaries)  

---

## 1. Executive Overview

Every compression algorithm represents an explicit set of engineering trade-offs. The design of DMC 7.0 prioritizes:
1. **Mathematical Losslessness & Integrity:** 100% byte-for-byte exact equality across all container formats and domain transformations (`original_bytes == decoded_bytes`).
2. **Reversible Container Opening:** Decomposing encapsulated deflate streams (DOCX, XLSX, ZIP, PNG, PDF) to apply structural prediction to internal payloads while guaranteeing bit-exact container recovery.
3. **Chunked Streaming & Fault Isolation:** Limiting maximum chunk sizes to 64 MB to cap decompressor memory footprint.

In exchange for these capabilities, DMC 7.0 exhibits specific structural and ratio limitations when benchmarked against modern domain-specialized encoders or monolithic single-stream compressors.

---

## 2. Raster Imagery Deficit Against Modern Codecs (JPEG XL / WebP)

### Empirical Finding
On authentic real PNG images (Arena B, 200 files, 88.49 MB raw), DMC 7.0 recorded an aggregate **-53.18% deficit** against modern dedicated image baselines (`imagecodecs.jpegxl_encode` / `cjxl -d 0 -e 9`):
- Best Baseline (`cjxl -e 9`): 56,129,722 bytes (53.53 MB)
- DMC 7.0 Total Volume: 85,980,534 bytes (82.00 MB)
- Win Rate: 0.0% (0/200 files won)

### Information-Theoretic Cause
DMC 7.0's image strategy operates via PNG container opening and lossless deflate recompression (saving 3% to 8% relative to standard libpng). However:
1. **Modular Adaptive Trees:** Modern JPEG XL (Modular mode) uses meta-adaptive (MA) decision trees that dynamically split pixels into context clusters based on gradient direction, local activity, and channel cross-correlations.
2. **Transform Decorrelation:** JPEG XL applies reversible color transforms (RCT) across higher bit-depths and uses palette clustering with arbitrary channel permutations.
3. **Entropy Engine:** JPEG XL couples its MA trees with ANS entropy coding, capturing sub-bit statistical fractions that byte-oriented compressors cannot reach.
Container un-deflating an existing PNG cannot overcome the information-theoretic gap between standard 1D/2D PNG filters and modern modular prediction trees.

---

## 3. Chunk Boundary Restart Penalty on Massive Multi-Megabyte Archives

### Empirical Finding
On large real directories (Arena A, 40 folders, 2.02 GB raw, averaging 50 MB per folder):
- Best Baseline (`tar+xz -9e` / `7z -mx9`): 451,781,772 bytes (430.85 MB)
- DMC 7.0 Total Volume: 469,806,645 bytes (448.04 MB)
- Deficit: **-3.99%** [95% CI: -4.01%, -3.97%]
- Win Rate: 0.0% (0/40 folders won)

### Mathematical Cause
1. **Continuous Solid Dictionary:** `tar+xz -9e` compresses the entire directory structure into a single monolithic tar stream using an unbroken 64 MB LZMA2 sliding dictionary. Matches and repeat offsets span seamlessly across file and folder boundaries.
2. **Chunk Partitioning:** DMC 7.0 segments solid streams into independent 64 MB chunks to enable random-access seekability and memory capping. Every chunk boundary flushes the dictionary and restarts entropy models, incurring an unavoidable ~4% boundary restart penalty on continuous homogeneous datasets.

---

## 4. Header Diet & Residual Framing Overhead

In early DMC iterations, an 18-byte file header + 13-byte chunk header imposed a 31-byte framing overhead that heavily penalized small files. In DMC 7.0:
- Single-chunk payloads utilize a **5-byte compact header** (`0x5C` magic + varint length), reducing framing by 83.8%.
- Sub-1 KB files utilize a **2-byte compact header** with a static 2,048-byte prior table.
- Empty directory skeletons utilize delta-varint path encoding, reducing skeleton metadata to **37 bytes** ($\le 40$ B limit).

However, on single-file code snippets under 200 bytes, any framing overhead relative to raw uncontained streams creates a minor per-file disadvantage against raw headerless baselines.

---

## 5. Decompression Throughput Trade-offs

1. **PAQ Context Mixing CPU Cost:**  
   The 11-model PAQ context mixer operates at bit-level granularity. While highly effective at modeling text and symbol contexts, pure-software prediction and bit-by-bit range decoding achieves ~1.0 to 2.5 MB/s per core, making it unsuitable for high-throughput wire protocols.
2. **Fallback Fast Path:**  
   When high throughput is required, DMC 7.0 routes through Zstandard level 22 or Brotli, which achieve decompress speeds exceeding 120 MB/s (measured at 128.93 MB/s on solid archives and 223.9 MB/s on large text).

---

## 6. Memory Safety Surface Area

The DMC codebase links 5 external C libraries and contains 36 `unsafe` blocks across FFI wrappers, raw pointer allocations, and IEEE-754 bit-casts. While fully bounded by unit tests and fuzzing targets, memory safety is governed by C ABI boundaries rather than pure Rust compiler guarantees.

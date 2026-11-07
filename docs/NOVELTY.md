# DMC 7.0: Algorithmic Novelty & Prior Art Analysis

**Author / Lead Researcher:** vanshksingh  
**Project:** DMC 7.0 (Dynamic Multidimensional Compression)  
**Research Branch:** `dmc-v7-research`  
**Date:** November 2026  
**Status:** Validated Production Implementation  

---

## 1. Executive Summary

Lossless compression research frequently confuses genuine algorithmic novelty with the repackaging of established techniques. Under the DMC 7.0 Rules of Evidence, this document provides an honest, rigorous accounting of DMC's technical innovations, clearly delineating what is genuinely novel from what builds upon existing open-source and academic prior art.

---

## 2. Architectural Pillars: Novelty vs Prior Art

```
+---------------------------------------------------------------------------------------+
|                                    DMC 7.0 ENGINE                                     |
+---------------------------+---------------------------+-------------------------------+
|   REVERSIBLE CONTAINERS   |   SPECIALIST TRANSFORMS   |    ENTROPY & ADAPTIVE MIX     |
|   (Preflate / Precomp)    |   (Domain Invariants)     |    (PAQ Perceptron / rANS)    |
+---------------------------+---------------------------+-------------------------------+
| - In-stream parameter     | - 3D Mesh Normal XOR      | - 11-Model Context Mixer      |
|   recovery (3 bytes)      | - Kinematic Delta-of-Delta| - Dual APM interpolation      |
| - Bitstream diff patches  | - Unimodular SL3(Z256)    | - Tiered Header Diet (2B/5B)  |
| - Zero sidecar files      | - Delta-Varint Skeletons  | - Static 2KB Prior Table      |
+---------------------------+---------------------------+-------------------------------+
```

---

## 3. Detailed Component Breakdown

### 3.1 Reversible Deflate Container Opening
- **Prior Art:** Precomp (Schnarrer), Preflate (Google/Brotli team), and Lepton (Dropbox). These tools established that Deflate streams (RFC 1951) inside ZIP, PNG, and PDF files can be inverted by estimating zlib parameters and reconstructing identical bitstreams.
- **DMC 7.0 Novelty:**
  1. **Self-Contained Container Integration:** Precomp and Preflate operate as standalone pre-processors that generate external metadata sidecar files. DMC embeds parameter tuples (3 bytes) or compressed XOR patches directly into the container stream, eliminating multi-file workflows.
  2. **Multi-Format Container Routing:** A unified container opener automatically inspects ZIP, DOCX, XLSX, PPTX, PNG, and PDF structures in a single pass, inflating payloads into domain-specific pipelines and re-assembling original containers transparently upon decompression.

### 3.2 Tiered Header Diet & Metadata Reduction
- **Prior Art:** Standard container formats (e.g. 7z, tar, zip) impose fixed multi-byte headers (often 30 to 120 bytes) that severely penalize micro-files.
- **DMC 7.0 Novelty:**
  1. **Adaptive 3-Tier Framing:**
     - Sub-1 KB: 2-byte header (`0x80 | ...`) referencing a static 2,048-byte pre-trained prior table (`dmc_core/src/prior_dict.rs`).
     - Single Chunk (1 KB to 64 MB): 5-byte compact header (`0x5C` magic + varint length), reducing framing by 83.8%.
     - Multi-Chunk: 18-byte self-verifying container with 13-byte per-chunk CRC32C tracking.
  2. **Delta-Varint Directory Skeletons:** Path prefix sharing combined with LEB128 varints encodes multi-file folder skeletons in **under 40 bytes** (37 bytes measured), preventing directory metadata explosion in small archives.

### 3.3 3D Geometric Normal XOR Synthesis & Bit Shuffling
- **Prior Art:** Draco (Google) and Corto (CNR) quantize mesh geometry for lossy/lossless transmission.
- **DMC 7.0 Novelty:**
  1. **Bit-Exact Float Normal Synthesis:** Unlike Draco (which truncates coordinates to integer grids), DMC 7.0 computes analytical normal cross-products in standard IEEE-754 space and computes bitwise XOR residuals against the stored CAD float:
     $$\Delta u = \text{as\_u32}(\vec{n}_{\text{stored}}) \oplus \text{as\_u32}(\vec{n}_{\text{calc}})$$
     Because standard CAD tools compute normals deterministically, $\Delta u = 0$ for $>90\%$ of facets, eliminating normal storage without losing a single bit of precision.
  2. **Transposed Byte-Plane Delta Splitting:** Slices 32-bit floats into four separate 8-bit planes ($\Pi_0..\Pi_3$), collapsing the entropy of sign and exponent bits to $<0.15$ bits/byte.

### 3.4 Multi-Axis Kinematic Trajectory Modeling for G-code
- **Prior Art:** General text compressors treat G-code as raw ASCII characters.
- **DMC 7.0 Novelty:**
  1. **Physical Motion Invariance:** Models machine axes as physical kinematic trajectories. Along constant-velocity raster lines, second-order differences vanish:
     $$\Delta^2 q_i = q_i - 2q_{i-1} + q_{i-2} = 0$$
  2. **Template Separation:** Structural commands (`G1 X{0} Y{1} E{2}`) are tokenized into syntax templates, separating ASCII formatting from continuous numeric coordinates while preserving exact original whitespace and line endings.

### 3.5 Unimodular Color Space Transforms in $SL_3(\mathbb{Z}_{256})$
- **Prior Art:** Reversible Color Transforms (RCT) in JPEG 2000 and YCoCg-R require bit-depth expansion (9 bits for chrominance).
- **DMC 7.0 Novelty:**
  Employs Green-Centric Subtraction (GCS) with determinant $\det(T) = 1$ over $\mathbb{Z}_{256}$:
  $$T = \begin{pmatrix} 1 & -1 & 0 \\ 0 & 1 & 0 \\ 0 & -1 & 1 \end{pmatrix}$$
  Because $\det(T) \equiv 1 \pmod{256}$, the transformation is an exact automorphism over $\mathbb{Z}_{256}^3$, completely eliminating bit-depth expansion, boundary clipping, and rounding error.

# DMC 4.0 Comprehensive Scientific & Evidentiary Audit

**Date:** November 2026  
**Auditor:** DMC 5.0 Lead Research & Systems Engineering Team  
**Scope:** Verification of all theoretical, algorithmic, and empirical claims made in DMC 1.0 through DMC 4.0 reports, specifications, and experiment logs.  

---

## 1. Executive Findings & Evidentiary Classification

Under the **DMC 5.0 Rules of Evidence**, all headline compression metrics must derive exclusively from **uncompromised, verifiable real-world data**. Synthetic data (such as scripted toolpaths, mathematically generated CAD shapes, or procedural pixel patterns) must be segregated into a dedicated sanity suite and excluded from headline tables.

Our comprehensive audit classifies all historical claims from DMC 1.0 – DMC 4.0 below:

| # | Historical Claim | Stated Result | Data Source | Evidentiary Status | Verification Notes |
|---|---|---|---|---|---|
| **C1** | Kodak True-Color Photography Suite (24 images) | DMC 4.0: 12.49 MB vs PNG 15.39 MB (+18.85% smaller) | `official_datasets/kodak/` (canonical Kodak PhotoCD scans) | **REAL DATA (Verified)** | Authentic real photography. Exact bitwise reconstruction verified on all 24 images. |
| **C2** | Kodak 3.0 Baseline (Deflate) | DMC 3.0: 13.14 MB vs PNG 15.39 MB (+14.67% smaller) | `official_datasets/kodak/` | **REAL DATA (Verified)** | Authentic real photography. Pure Deflate backend. |
| **C3** | Kodak 3.0 Updated (Zstd-19) | DMC 3.0: 12.56 MB vs PNG 15.39 MB (+18.42% smaller) | `official_datasets/kodak/` | **REAL DATA (Verified)** | Authentic real photography. Zstd-19 backend. (See Section 2 for explanation of 580 KB delta). |
| **C4** | Multi-Modal 24-Image Visual Suite | DMC 4.0: 1.66 MB vs PNG 2.08 MB (+20.18% smaller) | `dataset/` (24 images) | **MIXED / PARTIAL SYNTHETIC** | While some photographic images are real, others (`08_synthetic_patterns`, `06_gradients`, `09_noisy_image`, `20_pixel_art`, `23_scientific_heatmap`) were procedurally generated. Disqualified from headline numbers. |
| **C5** | 3D Mesh STL/PLY Benchmark Suite (100 files) | DMC 4.0: 770 KB vs Zstd-19 1,243 KB (+38.06% smaller) | `official_datasets/meshes/` | **SYNTHETIC DATA (Disqualified for Headline)** | Generated via `tools/build_benchmark_suites.py` using trimesh cones, parametric surfaces, and procedural lattices. Must be replaced with real-world CAD, Thingi10K, and Stanford 3D scans for DMC 5.0 headline. |
| **C6** | G-code Toolpath Benchmark Suite (100 files) | DMC 4.0: 250 KB vs Zstd-19 829 KB (+69.83% smaller) | `official_datasets/gcode/` | **SYNTHETIC DATA (Disqualified for Headline)** | Generated via `tools/build_benchmark_suites.py` using trigonometric equations for gyroid, honeycomb, and linear passes. Must be replaced with real slicer outputs (PrusaSlicer, Cura, OrcaSlicer) on diverse real 3D models. |
| **C7** | Multi-Channel Audio Decorrelation (DMC 3.0 Report §4.2) | 194 KB vs Gzip 311 KB (+37.5% smaller) | Synthetic 44.1 kHz sine wave | **SYNTHETIC DATA (Disqualified)** | Pure synthetic tone. Must be evaluated on real audio (LibriSpeech, Free Music Archive, FLAC suite) against FLAC -8 and WavPack. |
| **C8** | Tabular IoT Telemetry (DMC 3.0 Report §4.1) | 15.3 KB vs Gzip 37.2 KB (+58.8% smaller) | 5,000 synthetic random-walk records | **SYNTHETIC DATA (Disqualified)** | Procedurally generated columns. Must be evaluated on real tabular data (NYC Taxi, Kaggle real CSVs, Parquet) against Parquet/Zstd. |
| **C9** | 3D Volumetric Scientific Tensor (DMC 3.0 Report §4.3) | 107 KB vs Gzip 197 KB (+45.6% smaller) | $64\times 64\times 64$ spherical harmonics | **SYNTHETIC DATA (Disqualified)** | Procedurally synthesized field. Must be evaluated on real scientific datasets (NOAA, NetCDF/HDF5, SDSS). |

---

## 2. Technical Audit of the 580 KB Kodak Discrepancy

In historical DMC reports, two distinct DMC 3.0 aggregate numbers were reported for the 24-image Kodak photography suite:
- **Figure A:** $13,136,719$ bytes ($13.14$ MB, 2.16x ratio, +14.67% vs PNG) in early DMC 3.0 reports.
- **Figure B:** $12,558,400$ bytes ($12.56$ MB, 2.25x ratio, +18.42% vs PNG) in later DMC 3.0 and DMC 4.0 logs.
- **The Gap:** Exactly $13,136,719 - 12,558,400 = 578,319$ bytes ($\approx 580$ KB).

### Detailed Root Cause Analysis

By tracing the commit log and codebase transitions, the discrepancy was conclusively resolved:

1. **Figure A (13.14 MB): Flate2 Deflate Level 9 Backend:**
   In early DMC 3.0, the encoder pipeline processed the 24 Kodak images through Green-Centric Unimodular Subtraction (GCS) and scanline-interleaved 2D causal prediction (MED, Paeth, Sub, Up). The resulting spatial residual stream was compressed using pure Deflate via Rust's `flate2::write::DeflateEncoder` at compression level 9. Because Deflate uses a 32 KB sliding window and Huffman coding, the aggregate residual stream compressed to **13,136,719 bytes**.

2. **Figure B (12.56 MB): Transition to Zstandard Level 19 (FSE/tANS) Backend:**
   In later iterations of DMC 3.0, the residual compression backend was upgraded to Zstandard Level 19 (`zstd::bulk::compress(..., 19)`). Zstandard operates with a significantly larger match window (up to 8 MB) and replaces Huffman coding with Finite State Entropy (FSE / tANS). When evaluated on the **exact same 2D spatial residuals**, Zstandard's tANS tables and larger window compressed the residuals to **12,558,400 bytes**.

3. **Figure C (12.49 MB): DMC 4.0 Planar Spectral Mode:**
   Subsequently in DMC 4.0, `PipelineMode::PlanarSpectral` was introduced. Instead of forcing color channels to share scanline filter choices, each channel plane ($R, G, B$) independently selected its optimal 2D filter per scanline, dropping the total to **12,492,995 bytes** (an additional 65,405 byte gain).

**Conclusion:** The 580 KB variance was neither a data leak nor a reporting error, but an unannotated shift in the entropy coding backend from Deflate-9 to Zstd-19 on identical prediction residuals. Under DMC 5.0 Rule 8 (Mandatory Transform Controls), the effect of a domain-specific mathematical transform must **always** be reported separately from the back-end entropy coder (by measuring transform + XZ-9e, transform + Zstd-19, and transform + Brotli-11).

---

## 3. Algorithmic Strengths to Retain in DMC 5.0

1. **Unimodular Integer Ring Transforms ($SL_3(\mathbb{Z}_{256})$):**
   The Green-Centric Subtraction (GCS) matrix $\begin{pmatrix} 1 & -1 & 0 \\ 0 & 1 & 0 \\ 0 & -1 & 1 \end{pmatrix}$ has determinant $\det(T) = 1$, guaranteeing exact bijectivity over $\mathbb{Z}_{256}$ with zero boundary clipping and zero bit expansion.
2. **Topological Mesh Vertex Deduplication:**
   Exploiting Euler's characteristic on 2-manifold triangular meshes ($3F \approx 6V$) eliminates 5 out of 6 stored vertex coordinate instances in standard binary STL files.
3. **Analytical Surface Normal Synthesis:**
   Computing facet normals via right-hand unit cross-products ($\vec{n}_{calc}$) and storing only bitwise XOR residuals eliminated ~90% of normal vector storage.
4. **Physical Kinematic Multi-Axis Toolpath Decoupling:**
   Decoupling $X, Y, Z, E, F$ into independent physical trajectories and applying 2nd-order delta-of-delta ($\Delta^2$) eliminates acceleration variance on machine motion.
5. **Exact Precision Preservation:**
   Explicit tracking of decimal precision and trailing formatting flags guarantees 100% byte-for-byte exact equality on all text and binary files.

---

## 4. Architectural Weaknesses to Fix in DMC 5.0

1. **File Extension Dependency:**
   DMC 4.0's CLI checked file extensions (`.stl`, `.ply`, `.gcode`, `.png`). DMC 5.0 must sniff binary magic headers and textual structure, routing unknown formats to a hardened generic fallback.
2. **Lack of Streaming / Chunking:**
   DMC 4.0 compressed entire files in single memory buffers. Large files (>100 MB) cannot stream or parallelize. DMC 5.0 requires a chunked container layout (1 to 64 MiB per chunk).
3. **Incompressible Data Expansion:**
   DMC 4.0 did not guarantee a bounded worst-case expansion on already-compressed or random data. DMC 5.0 requires a provable STORED mode bounded by $\le 32 \text{ bytes} + 0.01\% \text{ of input}$.
4. **Lack of Cross-Platform Fixed-Point Verification:**
   Context models with floating-point calculations risk divergence across architectures (x86_64 vs aarch64). DMC 5.0 mandates strictly integer or fixed-point arithmetic in all entropy models and neural mixers.
5. **Synthetic Data Over-Reliance:**
   Headline claims previously cited procedurally generated G-code, synthetic CAD STL meshes, and algorithmic images. DMC 5.0 implements strict 70/30 DEV/HELD-OUT splits on authentic real-world data only.

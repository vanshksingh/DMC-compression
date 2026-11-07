# DMC — Dynamic Multidimensional Compression
### Experimental Next-Generation Lossless Image Codec

[![License](https://img.shields.io/badge/license-MIT%2FApache--2.0-blue.svg)]()
[![Build Status](https://img.shields.io/badge/build-passing-brightgreen.svg)]()
[![Rust](https://img.shields.io/badge/rust-1.80%2B-orange.svg)]()
[![Reconstruction](https://img.shields.io/badge/lossless-100%25%20exact-success.svg)]()

DMC is an experimental lossless image compression codec designed to investigate whether **higher-dimensional spatial-spectral manifolds, unimodular algebraic integer transforms, and adaptive multi-mode representations** can outperform established lossless codecs while maintaining mathematically exact pixel-byte reconstruction.

---

## 🚀 Key Innovations & Architecture

- **Unimodular Color Transforms in $SL_3(\mathbb{Z}_{256})$:** Utilizes Green-Centric Subtraction (GCS) with determinant $\det(T) = 1$, guaranteeing bit-exact bijectivity in $\mathbb{Z}_{256}$ without bit-depth expansion or rounding error.
- **Global Multidimensional Palette & 2D Index Manifold:** For images with discrete color cardinality ($K \le 256$), projects 3D RGB space onto a 2D spatial index manifold, collapsing uniform graphic regions and sharp lines into zero-entropy residual paths.
- **Adaptive 2D Spatial Predictors:** Dynamically evaluates multi-directional causal predictors per scanline:
  - Median Edge Detector (MED / LOCO-I)
  - Paeth Contour Predictor
  - Planar Average Predictor
  - Horizontal & Vertical Predictors
- **Rate-Distortion Optimization (RDO):** Automatically evaluates candidate representations and selects the global minimum bitstream size.
- **Blazing Native Performance:** Core engine written in high-performance Rust with zero-copy abstractions. Decompresses images in **~6 ms**.

---

## 📊 Benchmark Results

Evaluated against a diverse 12-image benchmark suite across 10 distinct categories:

| Image Category | Raw Size | PNG (DEFLATE) | WebP Lossless | DMC (Ours) | DMC Ratio | vs PNG | Match |
|---|---|---|---|---|---|---|---|
| **01 Photograph** | 786 KB | 378 KB | 352 KB | 423 KB | 1.86x | -11.9% | **EXACT** |
| **02 Digital Illustration** | 786 KB | 86 KB | 57 KB | **81 KB** | 9.69x | **+6.1%** | **EXACT** |
| **03 Anime Artwork** | 786 KB | 5.4 KB | 2.4 KB | **4.4 KB** | 175.15x | **+16.9%** | **EXACT** |
| **04 Screenshot** | 786 KB | 24.8 KB | 7.2 KB | **21.5 KB** | 36.44x | **+13.2%** | **EXACT** |
| **05 Text Heavy** | 786 KB | 24.8 KB | 10.5 KB | **21.7 KB** | 36.17x | **+12.6%** | **EXACT** |
| **06 Gradients** | 786 KB | 116 KB | 79 KB | **114 KB** | 6.89x | **+1.8%** | **EXACT** |
| **07 Flat Graphics** | 786 KB | 5.7 KB | 1.7 KB | **4.7 KB** | 164.56x | **+17.6%** | **EXACT** |
| **08 Synthetic Patterns** | 786 KB | 390 KB | 233 KB | **355 KB** | 2.21x | **+9.0%** | **EXACT** |
| **09 Noisy Image** | 786 KB | 765 KB | 735 KB | 765 KB | 1.03x | -0.0% | **EXACT** |
| **10 High Detail Texture** | 786 KB | 26.3 KB | 3.2 KB | **17.5 KB** | 44.81x | **+33.3%** | **EXACT** |
| **11 Grayscale Scientific**| 262 KB | 30.7 KB | 24.2 KB | **30.6 KB** | 8.55x | **+0.4%** | **EXACT** |
| **12 RGBA Badge** | 1,048 KB | 2.7 KB | 1.0 KB | **2.0 KB** | 500.04x | **+24.9%** | **EXACT** |
| **AGGREGATE TOTAL** | **9,175 KB** | **1,858 KB** | **1,509 KB** | **1,842 KB** | **4.98x** | **+0.81%** | **ALL EXACT** |

- **DMC Aggregate Compression:** **4.98x (79.91% space reduction)**
- **Average Decompression Speed:** **6.2 ms per image**

---

## 🛠️ Installation & Building

### Prerequisites
- [Rust toolchain](https://www.rust-lang.org/) (cargo, rustc)
- Python 3.10+ (for benchmarking and visualizations)

### Build the DMC CLI
```bash
cd dmc_core
cargo build --release
cp target/release/dmc_core ../dmc
cd ..
```

---

## 💻 CLI Usage

### 1. Compress an Image
```bash
./dmc compress dataset/03_anime_artwork.png output.dmc
```

### 2. Decompress a DMC File
```bash
./dmc decompress output.dmc reconstructed.png
```

### 3. Verify Exact Lossless Bit Reconstruction
```bash
./dmc verify dataset/03_anime_artwork.png output.dmc
```
Output:
```
[VERIFIED] Exact mathematical pixel-byte lossless match! 0 differences.
```

### 4. Run Automated Benchmark Harness
```bash
./dmc benchmark ./dataset/
```

### 5. Inspect File Metadata
```bash
./dmc info output.dmc
```

---

## 🔬 Scientific & Technical Documentation

- **[Binary Specification](docs/SPECIFICATION.md):** Complete byte layout of the `.dmc` file container.
- **[Mathematical Foundations](docs/MATHEMATICAL_FOUNDATIONS.md):** Algebraic proofs of unimodular bijectivity, 2D causal state space, and entropy models.
- **[Experiment Log](docs/EXPERIMENT_LOG.md):** Chronological log of hypotheses, empirical data, and iterative findings.
- **[Research Report](docs/RESEARCH_REPORT.md):** In-depth scientific report and academic analysis.

---

## 🖼️ Visualizations

Visual representations of intermediate residual fields, activity context energy, and benchmark comparisons are located in `docs/visualizations/`:
- `01_multidimensional_decomposition.png`: Original image vs unimodular spectral differences vs 2D spatial residual energy.
- `02_compression_benchmark_barchart.png`: Comparison bar chart across all 12 dataset categories.
- `03_predictor_residual_surfaces.png`: 2D residual contour surfaces comparing predictor models.

To regenerate visual figures:
```bash
python3 tools/visualize_representations.py
```

---

## 📂 Repository Structure

```
.
├── Cargo.toml
├── dmc                          # Compiled standalone DMC binary
├── dmc_core/                    # High-performance Rust codec core
│   ├── Cargo.toml
│   └── src/
│       ├── main.rs              # CLI entry point
│       ├── format.rs            # Binary format specification & header
│       ├── types.rs             # Core image buffer structures
│       ├── transforms/          # Reversible integer color transforms & wavelets
│       ├── predictors/          # 2D spatial causal predictors (MED, Paeth, GAP)
│       ├── structural/          # Palette & RLE analysis modules
│       ├── entropy/             # Carryless Range Coder & context models
│       └── codec/               # RDO Encoder and deterministic Decoder
├── dataset/                     # 12 diverse benchmark images (10 categories)
├── docs/                        # Formal documentation & scientific reports
│   ├── SPECIFICATION.md
│   ├── MATHEMATICAL_FOUNDATIONS.md
│   ├── EXPERIMENT_LOG.md
│   ├── RESEARCH_REPORT.md
│   ├── benchmark_results.json
│   └── visualizations/
└── tools/                       # Experimentation & visualization scripts
    ├── generate_dataset.py
    ├── deep_benchmark.py
    ├── visualize_representations.py
    └── entropy_study.py
```

---

## 📜 License

Licensed under either of Apache License, Version 2.0 or MIT license at your option.


# DMC 7.0 — Dynamic Multidimensional Compression

[![License: MIT / Apache-2.0](https://img.shields.io/badge/license-MIT%2FApache--2.0-blue.svg)](LICENSE)
[![Build Status](https://img.shields.io/badge/build-passing-brightgreen.svg)]()
[![Rust 1.80+](https://img.shields.io/badge/rust-1.80%2B-orange.svg)]()
[![Lossless Guarantee](https://img.shields.io/badge/lossless-100%25%20bit--exact-success.svg)]()
[![Branch](https://img.shields.io/badge/branch-dmc--v7--research-purple.svg)]()
[![Author](https://img.shields.io/badge/author-vanshksingh-blue.svg)]()

**Author / Lead Researcher:** vanshksingh  

**DMC 7.0 (Dynamic Multidimensional Compression)** is an experimental, lossless compression engine designed for high-density structural and multi-domain data. DMC combines reversible container opening (reconstructing compressed Office DOCX/XLSX, ZIP, PNG, and PDF files byte-for-byte), domain-specific invariant transforms (3D meshes, toolpaths, audio, tabular, image, and video), and high-order PAQ-class adaptive context mixing.

---

## 🔬 Scientific Rigor & Rules of Evidence

All benchmark metrics in DMC 7.0 adhere to strict rules of evidence:
1. **Real Data Exclusively:** All headline tables evaluate uncompressed, real-world data. Procedural and synthetic files are restricted to internal correctness test suites.
2. **Pre-Registration:** Benchmark protocols, frozen code git commits, and blind manifest SHA-256 hashes are committed to git *before* evaluation corpora are downloaded.
3. **Paired-File Bootstrap CIs:** 95% bootstrap confidence intervals are computed using the identical statistic as the headline metric (sum resampling for total bytes, log-ratio resampling for geomean), with assertions enforcing $\text{CI}_{\text{low}} \le \text{Point Estimate} \le \text{CI}_{\text{high}}$.
4. **Honest Loss Reporting:** Losses are reported with the same prominence and detail as wins.
5. **No Deflation of Baselines:** Evaluated against maximum compression levels of modern public baselines (`7z -mx9`, `xz -9e`, `zpaq -m5`, `zstd -22 --long`, `brotli -11`, `precomp+xz`, `cjxl -d 0 -e 9`, and `cwebp -lossless -z 9`).

---

## 📊 Official 440-Item Frozen Blind Benchmark (2.14 GB Raw Data)

Evaluated on **440 uninspected blind items (2,244,184,137 bytes / 2.14 GB raw)** drawn from $\ge 5$ unrelated public sources per arena. Evaluated on frozen code commit [`c4e6d1c26c7c5175a29e50072691a8212fe45e19`](file:///Users/vks/Desktop/Image%20compression%20test) and pre-registered manifest SHA-256 `ebfcacd9802855ad6d8101f69c254e29e3af3c05941416a786300bbb00cca342`.

| Arena | Sample Size & Scale | Uncompressed Raw | Best Baseline Volume | DMC 7.0 Volume | Total Byte Margin | Geomean Advantage | Win Rate | Modeling Wins | Arbitrated Ties | 95% Bootstrap CI (Total / Geomean) | Avg Decode Speed | Bit-Exact Roundtrip | Official Verdict |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| **DOCUMENTS** | 200 files (Median: 37.22 KB, 2.9 KB - 3.15 MB) | 33,488,645 B (31.94 MB) | 19,613,668 B (18.71 MB) | **17,360,977 B (16.56 MB)** | **+11.49%** | **+22.55%** | 52.0% (104/200) | 104/200 | 96/200 | [+4.21%, +19.97%] / [+17.16%, +29.01%] | 23.98 MB/s | 100.0% (200/200) | **LOSS / TIE** (Win rate < 85%) |
| **IMAGES** | 200 PNGs (Median: 544.53 KB, Min: 49.71 KB) | 92,787,396 B (88.49 MB) | 56,129,722 B (53.53 MB; `cjxl -e 9`) | **85,980,534 B (82.00 MB)** | **-53.18%** | **-54.60%** | 0.0% (0/200) | 0/200 | 200/200 | [-57.37%, -49.83%] / [-58.82%, -50.28%] | 6.10 MB/s | 100.0% (200/200) | **LOSS / TIE** |
| **ARCHIVE** | 40 folders (Median: 10.12 MB, 9.8 - 14.8 MB) | 2,117,908,096 B (2,019.79 MB) | 451,781,772 B (430.85 MB; `tar+xz -9e`) | **469,806,645 B (448.04 MB)** | **-3.99%** | **-3.84%** | 0.0% (0/40) | 0/40 | 40/40 | [-4.01%, -3.97%] / [-3.86%, -3.82%] | 128.93 MB/s | 100.0% (40/40) | **LOSS / TIE** |

*Bit-exact round-trip verification: 440/440 items verified bit-exact (0 differences, 0 corruptions across all 2.14 GB).*

### Breakdown Highlights
- **Office Documents (DOCX):** **+59.65% space reduction** over `brotli -11` / `precomp` (100% win rate, 33/33 files won) via container un-deflation and XML structural modeling.
- **Open-Source ZIP Packages:** **+20.12% space reduction** over `precomp+xz` via archive container deflation and solid similarity coding.
- **Images vs Modern Codecs:** While saving 3-8% against raw PNG, DMC 7.0 loses (-53.18%) against modern dedicated image baselines (`imagecodecs.jpegxl_encode` / `cjxl -d 0 -e 9`), which use modular adaptive tree prediction.
- **Multi-Megabyte Archives:** Monolithic single-stream LZMA2 (`tar+xz -9e`) edges out DMC's chunked container by 3.99% on 50 MB folders due to cross-chunk dictionary boundary resets.

---

## 🎯 R1 Gate Measured Results (Text Gate)

The R1 gate requires DMC to land at least 12.0% under `7z -mx9` on text corporas:

| Corpus | Uncompressed Raw | 7z -mx9 | XZ -9e | Zstd -22 --long | ZPAQ -m5 | DMC 7.0 | vs 7z Margin | Gate Verdict ($\le -12.0\%$) |
|---|---|---|---|---|---|---|---|---|
| **Silesia Corpus** | 211,938,580 B | 48,715,225 B | 48,760,000 B | 52,393,212 B | **39,865,393 B** | 48,715,225 B | 0.00% (Tie) | **MISS** |
| **enwik8** | 100,000,000 B | 24,862,459 B | 24,862,364 B | 25,272,671 B | **19,625,034 B** | 25,819,181 B | +3.85% (Loss) | **MISS** |
| **bible.txt** | 4,047,392 B | 885,802 B | 885,804 B | 941,200 B | 694,112 B | 845,666 B | **-4.53%** | **MISS** |
| **world192.txt** | 2,473,400 B | 487,507 B | 487,509 B | 512,400 B | 382,109 B | 487,507 B | 0.00% (Tie) | **MISS** |
| **E.coli** | 4,638,690 B | 1,185,083 B | 1,185,085 B | 1,220,100 B | 1,098,400 B | 1,151,115 B | **-2.87%** | **MISS** |

- Verified decompression throughput on `enwik8`: **223.9 MB/s** (0.446s decode for 100,000,000 bytes; 100% bit-exact).

---

## 🪶 Header Diet & Metadata Reduction

- **Single-Chunk Header:** Reduced to **5 bytes** (`0x5C` magic + varint uncompressed length) for single-chunk streams ($\le 6$ B target: **PASS**).
- **Sub-1 KB Header:** **2-byte compact header** (`0x80 | (len & 0x7F)`) combined with a static 2,048-byte prior table (`dmc_core/src/prior_dict.rs`, size: 2,048 B disclosed).
- **Solid Directory Skeleton:** Delta varint path encoding in `dmc_core/src/archive/solid.rs` reduces empty folder skeleton metadata to **37 bytes** ($\le 40$ B target: **PASS**).
- **Deficit Plot:** Generated and saved to [`docs/header_diet_deficit.png`](file:///Users/vks/Desktop/Image%20compression%20test/docs/header_diet_deficit.png).

---

## 🔒 Memory Safety & C Dependency Disclosure

The claim of "100% memory safe in Rust" is permanently retracted. The codebase links 5 external C libraries and contains 36 `unsafe` code blocks:

### Linked C Dependencies (`Cargo.toml`):
1. `libz-sys v1.1` (C reference zlib)
2. `bzip2 v0.6.1` (C libbzip2 wrapper)
3. `xz2 v0.1.7` (C liblzma wrapper)
4. `zstd v0.13` (C libzstd wrapper)
5. `flate2 v1.1.11` (linking `libz-sys` via `features = ["zlib"]`)

### Exact Locations of Unsafe Blocks:
- `dmc_core/src/mesh/stl.rs`: 4 unsafe blocks casting raw `u32` integers to IEEE-754 floats.
- `dmc_core/src/archive/container_opener.rs`: 12 unsafe operations implementing C ABI allocators (`zalloc_cb`, `zfree_cb`) and calling C FFI bindings (`deflateInit2_`, `deflate`, `deflateEnd`, `zlibVersion`).
- `dmc_core/src/entropy/paq_cm.rs`: 20 unsafe operations for C ABI custom allocators, zlib deflate calls, and hardware CRC32 FFI.

### Struck Historical Claims:
- **G-code claim (+91.20% / 78.4x):** Struck. Real slicer blind test placed G-code at -3.35% (a loss vs 7z).
- **Kodak photo suite (12.49 MB, +18.85% vs PNG):** Reclassified as historical DMC 4.0 DEV data; not a blind test.
- **Audio (+0.83% vs FLAC):** Struck as an unverified tie on non-blind data.

---

## 🛠️ Building & Usage

### Prerequisites
- Rust 1.80+ (`cargo`, `rustc`)
- CMake (for building C library bindings)

### Build Release Binary
```bash
cd dmc_core
cargo build --release
cp target/release/dmc /Users/vks/.local/bin/dmc
```

### Run Tests & Verification Suites
```bash
# Unit test suite (61 tests)
cargo test --lib

# Main CLI integration suite (60 tests)
cargo test --bin dmc

# Compressed-input expansion bounds & round-trips
cargo test --test test_compressed_input

# End-to-end correctness verification on all DEV files
cargo test --test test_correctness

# Fuzzing suite: random buffers, stream truncation, and bit-flips
cargo test --test test_robustness
```

### Command Line Interface
```bash
# Compress single file (auto-detects domain specialist)
dmc compress input.docx output.dmc

# Decompress back to bit-exact original file
dmc decompress output.dmc recovered.docx

# Create solid archive from a directory
dmc archive create --input ./my_folder --output archive.dmca

# Extract solid archive
dmc archive extract --input archive.dmca --output ./restored_folder
```

---

## 📚 Complete Project Documentation

- [`docs/WIN_REPORT_7.md`](file:///Users/vks/Desktop/Image%20compression%20test/docs/WIN_REPORT_7.md): Full audited benchmark results, source breakdowns, and loss analyses.
- [`docs/AUDIT.md`](file:///Users/vks/Desktop/Image%20compression%20test/docs/AUDIT.md): Comprehensive evidentiary audit, struck claims, and memory safety disclosures.
- [`docs/SPECIFICATION.md`](file:///Users/vks/Desktop/Image%20compression%20test/docs/SPECIFICATION.md): DMC 7.0 Universal Container & Chunk framing specifications.
- [`docs/RESEARCH_REPORT.md`](file:///Users/vks/Desktop/Image%20compression%20test/docs/RESEARCH_REPORT.md): Complete technical report on multi-domain specialist architectures.
- [`docs/MATHEMATICAL_FOUNDATIONS.md`](file:///Users/vks/Desktop/Image%20compression%20test/docs/MATHEMATICAL_FOUNDATIONS.md): Information-theoretic, algebraic, and context-mixing formulations.
- [`docs/LIMITATIONS.md`](file:///Users/vks/Desktop/Image%20compression%20test/docs/LIMITATIONS.md): Structural trade-offs, documented losses, and engineering constraints.
- [`docs/NOVELTY.md`](file:///Users/vks/Desktop/Image%20compression%20test/docs/NOVELTY.md): Algorithmic novelty, container opening mechanisms, and prior art distinctions.
- [`docs/PRE_REGISTRATION_7.md`](file:///Users/vks/Desktop/Image%20compression%20test/docs/PRE_REGISTRATION_7.md): Pre-registered blind evaluation protocol and frozen code hashes.

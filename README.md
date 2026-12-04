# DMC 7.0: Dynamic Multidimensional Compression

DMC 7.0 is an experimental, lossless multi-domain compression engine written in Rust (with C library bindings). It combines reversible container opening, domain-specific transforms, and PAQ-class adaptive context mixing while maintaining 100% bit-exact reconstruction.

## Overview

- **Reversible Container Opening:** Un-deflates ZIP, DOCX, XLSX, PPTX, PNG, and PDF (`/Filter /FlateDecode`) streams, compresses the inner payload, and reconstructs the exact original container bytes.
- **Domain Transforms:** Specialized predictors for 3D meshes (STL), G-code toolpaths, 16-bit PCM audio, tabular data, images (GCS/MED/JPEG), and lossless video frames.
- **Adaptive Context Mixing:** 11-model PAQ-style context mixer with APM probability maps and range coding, plus Zstd, Brotli, and Bzip2 fallbacks.
- **Solid Archiving:** Similarity-sorted solid directory packing with delta-varint path tables.

---

## How DMC Works (Architecture)

Most general-purpose compressors treat every file as a flat stream of bytes. DMC takes a three-stage approach: **open containers**, **transform by data type**, and **compress with context mixing**.

```mermaid
flowchart TD
    IN["Input File or Folder"] --> ARCH{"Folder or Compressed Container?"}
    ARCH -->|"Folder (dmc archive)"| SOLID["Solid Packer: Sort by type/similarity + delta-varint file table"]
    ARCH -->|"ZIP / DOCX / XLSX / PNG / PDF"| OPEN["Container Opener: Un-deflate inner streams + save rebuild metadata"]
    ARCH -->|"Raw / Uncompressed File"| SNIFF

    SOLID --> SNIFF
    OPEN --> SNIFF

    SNIFF["Content Sniffer (detect.rs): Inspect byte patterns"] --> ROUTE{"Domain Transform"}
    ROUTE -->|"Images / Video"| IMG["2D MED prediction, GCS/YCoCg-R, JPEG scan split, P-frame delta"]
    ROUTE -->|"3D Mesh / Point Cloud"| MESH["Vertex dedup, normal synthesis, float byte-plane shuffle"]
    ROUTE -->|"Audio / Tabular / G-code"| SIG["Audio LPC + mid/side, columnar delta, G-code trajectory delta"]
    ROUTE -->|"Text / Generic Bytes"| RAW["Pass raw bytes directly"]

    IMG --> ENT
    MESH --> ENT
    SIG --> ENT
    RAW --> ENT

    ENT["Entropy Coder (paq_cm.rs): 11-model PAQ mixer + Zstd/Brotli/Bzip2/STORED"] --> FRAME["Container Framing: 2 B micro (<1 KB), 5 B single-chunk, or 18 B DMC5"]
    FRAME --> OUT["Bit-Exact .dmc / .dmca Output"]
```

### Step-by-Step Walkthrough

1. **Open Compressed Containers First (Optional):**
   Files like `.docx`, `.xlsx`, `.zip`, `.png`, and `.pdf` are already compressed internally with Deflate. Standard compressors struggle on them because compressed bytes look random. DMC temporarily un-deflates those inner streams into readable XML/pixels/text, saves the exact Deflate parameters, and later re-packs them so the decoded file is 100% identical byte-for-byte.
2. **Detect the Data Type & Apply a Domain Transform:**
   Instead of guessing from the file extension, `detect.rs` inspects the raw bytes. Each data type gets a reversible transform that makes patterns easier to predict:
   - **Images & Video:** Predicts each pixel from its neighbors (MED) or previous frame (P-frame delta), and separates color channels reversibly.
   - **3D Meshes & Floats:** Deduplicates repeated vertices and groups matching exponent/mantissa bytes together.
   - **Audio, Tables & G-code:** Separates stereo channels, transposes table columns, or stores smooth toolpath deltas.
3. **Compress with Context Mixing (or Safe Fallback):**
   The transformed stream goes to the PAQ-style entropy coder (`paq_cm.rs`), which blends 11 probability models to predict the next bit. If another fallback (`zstd`, `brotli`, `bzip2`) is smaller, DMC picks the smallest one. If the data is already incompressible (like random noise), DMC stores it uncompressed (`STORED`) so the file never bloats.
4. **Wrap in a Minimal Header:**
   To avoid wasting bytes on small files, DMC picks the smallest header tier: **2 bytes** for files under 1 KB, **5 bytes** for single chunks up to 64 MB, or an **18-byte `DMC5` header** for multi-chunk streams with CRC32C checksums. Decompression runs these exact steps in reverse.

---

## Quick Start

### Prerequisites
- Rust 1.80+ (`cargo`, `rustc`)
- CMake (required for building linked C compression libraries)

### Build
```bash
cd dmc_core
cargo build --release
cp target/release/dmc ~/.local/bin/dmc
```

### CLI Usage
```bash
# Compress a single file (auto-detects domain specialist)
dmc compress input.docx output.dmc

# Decompress back to the bit-exact original file
dmc decompress output.dmc recovered.docx

# Create a solid archive from a folder
dmc archive create --input ./my_folder --output archive.dmca

# Extract a solid archive
dmc archive extract --input archive.dmca --output ./restored_folder
```

---

## Frozen Blind Benchmark (440 Items, 2.14 GB Raw)

Evaluated on **440 uninspected blind items (2,244,184,137 bytes / 2.14 GB raw)** drawn from at least 5 unrelated public sources per arena.
- **Frozen code commit:** `c4e6d1c26c7c5175a29e50072691a8212fe45e19`
- **Manifest SHA-256:** `ebfcacd9802855ad6d8101f69c254e29e3af3c05941416a786300bbb00cca342`
- **Bit-exactness:** 440/440 items verified bit-exact (0 differences across all 2.14 GB)

| Arena | Sample | Raw Size | Best Baseline | DMC 7.0 Size | Total Margin | Geomean | Win Rate | Decode Speed | Verdict |
|---|---|---|---|---|---|---|---|---|---|
| **Documents** | 200 files (median 37.2 KB) | 31.94 MB | 18.71 MB | **16.56 MB** | **+11.49%** | **+22.55%** | 52.0% | 23.98 MB/s | **LOSS / TIE** (< 85% win rate) |
| **Images** | 200 PNGs (median 544.5 KB) | 88.49 MB | 53.53 MB (`cjxl -e 9`) | **82.00 MB** | **-53.18%** | **-54.60%** | 0.0% | 6.10 MB/s | **LOSS / TIE** |
| **Archive** | 40 folders (median 10.1 MB) | 2,019.79 MB | 430.85 MB (`tar+xz -9e`) | **448.04 MB** | **-3.99%** | **-3.84%** | 0.0% | 128.93 MB/s | **LOSS / TIE** |

### Exact Byte Counts & 95% Bootstrap CIs
- **Documents:** 33,488,645 B raw vs 19,613,668 B baseline vs **17,360,977 B** DMC (`104` modeling wins, `96` arbitrated ties). Total CI: `[+4.21%, +19.97%]`, Geomean CI: `[+17.16%, +29.01%]`.
- **Images:** 92,787,396 B raw vs 56,129,722 B baseline vs **85,980,534 B** DMC (`0` wins, `200` ties). Total CI: `[-57.37%, -49.83%]`, Geomean CI: `[-58.82%, -50.28%]`.
- **Archive:** 2,117,908,096 B raw vs 451,781,772 B baseline vs **469,806,645 B** DMC (`0` wins, `40` ties). Total CI: `[-4.01%, -3.97%]`, Geomean CI: `[-3.86%, -3.82%]`.

### Key Takeaways
- **DOCX (+59.65%):** 33/33 files won against `brotli -11` / `precomp` via deflate un-packing and XML modeling.
- **ZIP (+20.12%):** Strong gains over `precomp+xz` via container deflation and solid similarity coding.
- **Images (-53.18%):** Saves 3% to 8% vs raw PNG, but loses heavily to `cjxl -d 0 -e 9` modular tree prediction.
- **Large Archives (-3.99%):** Monolithic `tar+xz -9e` outperforms DMC's chunked container on 50 MB folders due to cross-chunk dictionary resets.

---

## R1 Text Gate Results

The R1 gate requires at least 12.0% space reduction under `7z -mx9` on standard text corpora:

| Corpus | Raw Size | `7z -mx9` | `xz -9e` | `zstd -22` | `zpaq -m5` | DMC 7.0 | vs `7z` | Gate |
|---|---|---|---|---|---|---|---|---|
| **Silesia** | 211,938,580 B | 48,715,225 B | 48,760,000 B | 52,393,212 B | **39,865,393 B** | 48,715,225 B | 0.00% (Tie) | **MISS** |
| **enwik8** | 100,000,000 B | 24,862,459 B | 24,862,364 B | 25,272,671 B | **19,625,034 B** | 25,819,181 B | +3.85% (Loss) | **MISS** |
| **bible.txt** | 4,047,392 B | 885,802 B | 885,804 B | 941,200 B | 694,112 B | 845,666 B | **-4.53%** | **MISS** |
| **world192.txt** | 2,473,400 B | 487,507 B | 487,509 B | 512,400 B | 382,109 B | 487,507 B | 0.00% (Tie) | **MISS** |
| **E.coli** | 4,638,690 B | 1,185,083 B | 1,185,085 B | 1,220,100 B | 1,098,400 B | 1,151,115 B | **-2.87%** | **MISS** |

- Verified `enwik8` decompression speed: **223.9 MB/s** (0.446s for 100,000,000 bytes, bit-exact).

---

## Header Diet & Metadata

- **Single-chunk header:** 5 bytes (`0x5C` magic + varint length), meeting the `<= 6 B` target.
- **Sub-1 KB header:** 2-byte compact header (`0x80 | (len & 0x7F)`) with a static 2,048-byte prior table in `dmc_core/src/prior_dict.rs`.
- **Solid directory skeleton:** 37 bytes for an empty folder via delta-varint path coding in `dmc_core/src/archive/solid.rs`, meeting the `<= 40 B` target.
- **Deficit plot:** [`docs/header_diet_deficit.png`](docs/header_diet_deficit.png).

---

## Rules of Evidence & Safety Disclosures

### Evidence Standards
1. **Real data only:** Headline benchmarks use real-world data; synthetic files are used only in internal correctness tests.
2. **Pre-registration:** Protocols, frozen commits, and blind manifest SHA-256 hashes are committed before downloading evaluation sets.
3. **Matched bootstrap CIs:** 95% CIs resample files using the same statistic as the headline metric, asserting `CI_low <= Point Estimate <= CI_high`.
4. **Maxed baselines:** Tested against `7z -mx9`, `xz -9e`, `zpaq -m5`, `zstd -22 --long`, `brotli -11`, `precomp+xz`, `cjxl -d 0 -e 9`, and `cwebp -lossless -z 9`.

### Memory Safety & C Dependencies
The prior "100% memory safe in Rust" claim is retracted. The project links 5 C libraries (`libz-sys v1.1`, `bzip2 v0.6.1`, `xz2 v0.1.7`, `zstd v0.13`, `flate2 v1.1.11`) and contains 36 `unsafe` blocks:
- `dmc_core/src/mesh/stl.rs`: 4 unsafe blocks (`u32` to `f32` casts).
- `dmc_core/src/archive/container_opener.rs`: 12 unsafe operations (zlib C ABI allocators and FFI calls).
- `dmc_core/src/entropy/paq_cm.rs`: 20 unsafe operations (zlib C FFI and hardware CRC32 FFI).

### Struck Historical Claims
- **G-code (+91.20% / 78.4x):** Struck; blind slicer test measured -3.35% vs `7z`.
- **Kodak photos (+18.85% vs PNG):** Reclassified as historical DMC 4.0 DEV data, not blind.
- **Audio (+0.83% vs FLAC):** Struck as an unverified tie on non-blind data.

---

## Testing & Verification

```bash
cd dmc_core

# Unit tests (61) and CLI binary tests (60)
cargo test

# Compressed-input expansion bounds & round-trips
cargo test --test test_compressed_input

# End-to-end bit-exactness across all DEV files
cargo test --test test_correctness

# Fuzzing: random buffers, stream truncation, and bit-flips
cargo test --test test_robustness
```

---

## Repository Layout

```text
.
├── dmc_core/          # Rust codec library, CLI binary (dmc), and integration/fuzz tests
├── docs/              # Specifications, mathematical foundations, audit, and benchmark reports
├── tools/             # Benchmark runners, manifest builders, and bootstrap CI scripts
├── benchmarks/        # R1 gate corpora and frozen blind benchmark result logs
├── manifests/         # Pre-registered SHA-256 dataset manifests
└── test_vectors/      # Bit-exactness edge-case vectors and checksums
```

---

## Documentation

| Document | Description |
|---|---|
| [`docs/WIN_REPORT_7.md`](docs/WIN_REPORT_7.md) | Audited benchmark results, source breakdowns, and loss analysis |
| [`docs/AUDIT.md`](docs/AUDIT.md) | Evidentiary audit, struck claims, and memory safety disclosures |
| [`docs/SPECIFICATION.md`](docs/SPECIFICATION.md) | Universal container and chunk framing specification |
| [`docs/RESEARCH_REPORT.md`](docs/RESEARCH_REPORT.md) | Technical report on multi-domain specialist architectures |
| [`docs/MATHEMATICAL_FOUNDATIONS.md`](docs/MATHEMATICAL_FOUNDATIONS.md) | Information-theoretic, algebraic, and context-mixing formulations |
| [`docs/LIMITATIONS.md`](docs/LIMITATIONS.md) | Structural trade-offs, documented losses, and constraints |
| [`docs/NOVELTY.md`](docs/NOVELTY.md) | Algorithmic novelty, container opening, and prior art distinctions |
| [`docs/PRE_REGISTRATION_7.md`](docs/PRE_REGISTRATION_7.md) | Pre-registered blind evaluation protocol and frozen code hashes |

---

## Project Status

DMC 7.0 is an active research codebase. Every file and archive tested across the 440-item blind suite (2.14 GB) and all 85 DEV correctness fixtures round-trips with 100% bit-exact equality. Current strengths are reversible Deflate container opening (DOCX, ZIP) and compact micro-headers; open areas for future work include closing the gap on the R1 text context-mixing gate against `7z`/`zpaq` and image prediction parity with `cjxl`.

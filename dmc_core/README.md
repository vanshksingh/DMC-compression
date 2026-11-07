# `dmc_core` — Dynamic Multidimensional Compression Engine

**Author / Lead Researcher:** vanshksingh  

`dmc_core` is the core library implementation of DMC 7.0, an experimental multi-domain lossless compression system implemented in Rust.

---

## Architecture & Module Organization

- **`container`**: Multi-tiered container framing:
  - Sub-1 KB micro-container (2-byte header with static 2,048-byte prior table).
  - Single-chunk container (5-byte compact header `0x5C` for streams 1 KB to 64 MB).
  - Multi-chunk universal container (18-byte header `DMC5` + 13-byte per-chunk descriptors).
  - Guaranteed STORED mode expansion bound ($\le 32\text{ bytes} + 0.01\%$).
- **`archive`**:
  - `container_opener.rs`: Reversible Deflate container un-deflating and bit-exact reconstruction for ZIP, DOCX, XLSX, PPTX, and PNG.
  - `pdf.rs`: PDF `/Filter /FlateDecode` object stream container opener.
  - `solid.rs`: Multi-file solid similarity packing with delta-varint directory skeletons ($\le 40$ B).
- **`images`**:
  - 2D MED (Median Edge Detector) spatial prediction.
  - Reversible Unimodular Green-Centric Subtraction (GCS) in $SL_3(\mathbb{Z}_{256})$ and YCoCg-R.
  - `jpeg.rs`: Bit-exact JPEG marker parsing, coefficient scan separation, and reconstruction.
- **`video`**:
  - `video/mod.rs`: Lossless video frame temporal motion differencing (P-frame delta vs I-frame reference).
- **`mesh`**:
  - Topological vertex deduplication on 2-manifold triangular meshes ($3F \approx 6V$).
  - Analytical facet normal synthesis via normalized cross-products with bitwise XOR residuals.
  - IEEE-754 transposed byte-plane bit-shuffling.
- **`gcode`**:
  - Command template parsing (`G1 X{0} Y{1} E{2}`).
  - Decoupled multi-axis continuous trajectories ($X, Y, Z, E$).
  - Second-order kinematic acceleration delta-of-delta ($\Delta^2 q = 0$).
- **`audio`**:
  - 16-bit PCM Linear Predictive Coding (LPC).
  - Mid/side reversible stereo decorrelation.
- **`tabular`**:
  - Columnar record transposition and delta-varint encoding.
- **`numeric`**:
  - IEEE-754 single-precision float bit-shuffling into 4 transposed byte-planes.
- **`entropy`**:
  - `paq_cm.rs`: 11-model PAQ context mixer, APM probability maps, and range coder.
  - Fallback engines: Zstandard (level 22), Brotli (level 9/11), Bzip2 (level 9).

---

## Building and Verification

```bash
# Build optimized release binary
cargo build --release

# Run full unit test suite (61 unit tests)
cargo test --lib

# Run binary integration tests (60 tests)
cargo test --bin dmc

# Run compressed-input stress test
cargo test --test test_compressed_input

# Run end-to-end correctness verification on all DEV files
cargo test --test test_correctness

# Run fuzzing suite: truncation, bit-corruption, and random buffers
cargo test --test test_robustness
```

---

## CLI Usage

```bash
# Single-file compression
dmc compress input.txt output.dmc

# Decompression
dmc decompress output.dmc restored.txt

# Create solid archive
dmc archive create --input ./my_directory --output archive.dmca

# Extract solid archive
dmc archive extract --input archive.dmca --output ./extracted
```


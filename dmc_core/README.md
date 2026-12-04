# `dmc_core`: Dynamic Multidimensional Compression Engine

`dmc_core` is the Rust core library and CLI for DMC 7.0, an experimental multi-domain lossless compression system.

---

## Module Architecture

| Module | Purpose | Key Techniques |
|---|---|---|
| `container` | Multi-tiered framing | 2 B sub-1 KB header (with 2,048 B static prior), 5 B single-chunk (`0x5C`), 18 B multi-chunk (`DMC5`), STORED bound (`<= 32 B + 0.01%`) |
| `archive` | Container opening & solid packing | Deflate un-packing/reconstruction (`ZIP`, `DOCX`, `XLSX`, `PPTX`, `PNG`), PDF `/FlateDecode` opener, delta-varint directory skeletons (`<= 40 B`) |
| `images` | Image transforms & prediction | 2D MED spatial prediction, reversible GCS / YCoCg-R color transforms, bit-exact JPEG marker & coefficient scan separation (`jpeg.rs`) |
| `video` | Lossless video frames | Temporal P-frame motion differencing against I-frame reference (`video/mod.rs`) |
| `mesh` | 3D triangular meshes | Topological vertex deduplication (`3F ~ 6V`), analytical facet normal synthesis + XOR residuals, IEEE-754 byte-plane shuffling |
| `gcode` | 3D printer toolpaths | Command template parsing (`G1 X{0} Y{1} E{2}`), decoupled axis trajectories, 2nd-order acceleration delta-of-delta |
| `audio` | 16-bit PCM audio | Linear Predictive Coding (LPC) and reversible mid/side stereo decorrelation |
| `tabular` | Structured records | Columnar transposition and delta-varint encoding |
| `numeric` | Floating-point arrays | IEEE-754 `f32` bit-shuffling into 4 transposed byte-planes |
| `entropy` | Entropy coding | 11-model PAQ context mixer (`paq_cm.rs`), APM probability maps, range coder, plus Zstd (22), Brotli (9/11), and Bzip2 (9) fallbacks |

---

## Building & Testing

```bash
# Build optimized release binary
cargo build --release

# Unit tests (61) and CLI binary tests (60)
cargo test

# Compressed-input stress test
cargo test --test test_compressed_input

# End-to-end correctness across all DEV files
cargo test --test test_correctness

# Fuzzing: truncation, bit-corruption, and random buffers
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

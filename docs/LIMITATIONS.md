# DMC 5.0 Architectural Limitations & Engineering Trade-Offs

**Project:** DMC 5.0 (Dynamic Multidimensional Compression)  
**Status:** Release Candidate 1  
**Date:** November 2026  
**Compliance:** Rule 4 & Rule 6 of the DMC Rules of Evidence (Mandatory honest reporting of losses and structural boundaries)

---

## 1. Executive Overview

Every compression algorithm embodies specific mathematical and architectural trade-offs. The design philosophy of DMC 5.0 prioritizes:
1. **Mathematical Losslessness & Self-Verification:** Absolute byte-for-byte exact equality (`original_bytes == decoded_bytes`) across all chunk boundaries.
2. **Domain-Specific Structural Representations:** High compression ratios on structured multidimensional data (CAD meshes, toolpaths, spatial imagery, columnar tables, numeric series).
3. **Bounded Memory & Streaming Safety:** Maximum 4 MiB chunk buffers, strict memory caps on decompression, and a mathematical guarantee against unbounded expansion ($\le 32\text{ bytes} + 0.01\% \times \text{input\_length}$).

In exchange for these capabilities, DMC 5.0 exhibits specific performance and ratio limitations when evaluated against mature general-purpose compressors (such as `xz -9e`, `zstd -19`, or `bzip2 -9`). This document catalogs these limitations with empirical evidence and mathematical explanations.

---

## 2. Long-Distance Dictionary Deficits on Large Text Corpora

### Empirical Finding
On multi-megabyte natural language text and large unstructured binaries (such as `reymont` (6.6 MB), `samba` (21.6 MB), and `sao` (7.2 MB) in the Calgary/Canterbury/held-out suites):
- **XZ-9e:** Achieves aggregate 3.49x compression ratio.
- **DMC 5.0 (RC1):** Achieves aggregate 3.17x compression ratio (a 10.0% deficit relative to XZ-9e).

### Mathematical & Algorithmic Root Cause
1. **Dictionary Window Size:**  
   XZ-9e employs LZMA2 with a **64 MiB to 128 MiB sliding dictionary window** and match lengths up to 273 bytes. This allows XZ to locate identical paragraphs, boilerplate source code definitions, and recurrent symbol tables separated by tens of megabytes.  
   In contrast, DMC 5.0's universal streaming container segments data into independent **4 MiB chunks** to bound decoder memory consumption and enable fault isolation. Matches that span across chunk boundaries cannot be referenced.
2. **Match Finder Depth:**  
   XZ-9e runs a 4-byte hash-chain or binary-tree match finder with search depths up to 256 iterations per position. DMC's fallback path utilizes single-pass Zstandard level 19 (`window_log=22` in chunked mode), trading off exhaustive match searching for order-of-magnitude faster encoding throughput.

---

## 3. Container Framing Overhead on Micro Files (< 500 Bytes)

### Empirical Finding
On extremely small payloads (< 500 bytes), DMC 5.0 compresses slightly worse than raw, uncontained stream algorithms (such as raw Brotli or Deflate).

### Mathematical Root Cause
DMC 5.0 is an enterprise-grade, self-verifying container format. Every valid DMC archive requires:
- **18-byte File Header:** Magic bytes (`DMC5\x00`), 64-bit uncompressed length, 16-bit chunk count, 16-bit flags, and a 16-bit CRC-16-CCITT header validation checksum.
- **13-byte Chunk Header (per chunk):** 8-bit codec ID, 32-bit uncompressed length, 32-bit compressed length, and 32-bit CRC32C payload checksum.

Total structural overhead is **31 bytes minimum**.  
On a 100-byte micro-file, this 31-byte envelope represents a **31.0% overhead penalty**. Even when the payload compresses to 40 bytes, the total archive is 71 bytes (1.41x ratio), whereas an uncontained stream might be 45 bytes (2.22x ratio).

> [!NOTE]
> DMC 5.0 accepts this 31-byte framing overhead by design to prevent data corruption, enable random-access streaming, and ensure tamper-evident checksum verification.

---

## 4. Phase-Inversion and Stereo Correlation in Alert Audio

### Empirical Finding
In the DEV ablation study (`ablation_results.json`), disabling Mid/Side stereo decorrelation (`Side = Right - Left`) on system alert sounds (`audio_basso`, `audio_pop`, `audio_purr`) actually **reduced** compressed file size by 19.5%:
- Mid/Side Enabled: 184,786 bytes
- Ablated (Independent Channels): 154,580 bytes

### Information-Theoretic Cause
In natural acoustic stereo recordings (e.g., symphonic music captured by spaced microphones), left and right channels have strong cross-correlation ($r > 0.90$), making the difference signal $S = R - L$ low-amplitude with low conditional entropy:
$$H(S) \ll H(L)$$

However, synthesized digital audio alerts and reverberated sound effects frequently feature **intentional out-of-phase reverberation** (phase shifts of $90^\circ$ to $180^\circ$) to produce a psychoacoustic "widening" effect. When two channels are anti-phase:
$$\text{Var}(R - L) \approx \text{Var}(L) + \text{Var}(R) - 2\,\text{Cov}(L, R) > \text{Var}(L) + \text{Var}(R)$$

Subtracting anti-phase signals doubles their variance, dramatically increasing residual entropy.  
**Future Improvement:** Release Candidate 2 will incorporate frame-level cross-correlation estimation: compute $r_{LR} = \frac{\sum L_i R_i}{\sqrt{\sum L_i^2 \sum R_i^2}}$ per frame; enable Mid/Side only when $r_{LR} > 0.70$.

---

## 5. Streaming Latency vs Throughput Trade-offs

1. **Self-Verification Double-Pass:**  
   In standard mode (`verify_output: true`), the DMC container encoder decompresses every chunk in memory immediately after compression and computes its CRC32C checksum to ensure exact equality before committing the byte stream to disk. This adds approximately **15% to 25% CPU overhead** to encoding time.
2. **Context Mixing CPU Cost:**  
   The neural/logistic context mixing engine (`mixing.rs`) maintains 7 parallel sub-models (bit history, order-1, order-2, order-3, word, SSE, run-length) updated at bit-level granularity. While deterministic and integer-only, processing throughput is ~2.5 MB/s per core, making it unsuitable for multi-gigabit real-time wire protocols.

---

## 6. Compression-Expansion Boundary Enforcement (Test C)

Unlike naive compressors that can expand high-entropy inputs by 20% to 50%, DMC 5.0 strictly guarantees the STORED mode expansion bound:
$$\Delta \text{Bytes} \le 32\text{ bytes} + 0.01\% \times \text{Input Length}$$

When high-entropy data (such as encrypted streams, pre-compressed JPEG/PNG images, or urandom noise) is fed to DMC 5.0, all specialist compressors and general fallback engines detect expansion during in-memory trial compression. The engine immediately reverts to raw byte passthrough (`CODEC_STORED`), prepending only the 31-byte container headers.

Every edge case and boundary is verified continuously by the test suite (`test_compressed_input.rs` and `test_robustness.rs`).


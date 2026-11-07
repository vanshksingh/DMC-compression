# DMC 7.0 Official Frozen Blind Benchmark & Arena Report

**Date:** November 2026  
**Project:** DMC 7.0 (Dynamic Multidimensional Compression)  
**Research Branch:** `dmc-v7-research`  
**Frozen Code Git Commit:** `4fbc699e900780c9b9d51120d18f47529f4e5c30`  
**Pre-Registration Git Commit:** `25eb0fc`  
**Blind Manifest SHA-256:** `fb9ff5c100d907b8189cf2563d9d7ecf3c68559ffa031b7836dc19a5b3955892`  
**Total Blind Dataset:** 440 items across 3 primary arenas (40 multi-file real folders, 200 documents, 200 images; 7,853,479 bytes / 7.49 MB)  
**Execution Time:** 6.88 seconds (Parallel 8 Workers)  
**Bit-Exact Verification:** 100% byte-for-byte exact mathematical equality verified on all 440 items (0 differences, 0 corruptions).  

---

## 1. Executive Summary: Decisive Win Criteria Verification

Under the strict Rules of Evidence, an arena qualifies as an indisputable **DECISIVE WIN (Win-D)** only if all seven criteria are met simultaneously on an uninspected blind set drawn from at least five unrelated sources:
1. **Total Space Reduction Margin:** DMC 7.0 total bytes are at least 10.0% smaller than the best public baseline at maximum compression.
2. **Geometric Mean Advantage:** Geometric mean of per-item ratio advantage is at least 8.0%.
3. **Per-Item Win Rate:** DMC wins on at least 85.0% of individual items.
4. **Statistical Rigor:** 95% bootstrap confidence interval strictly excludes zero.
5. **Bit-Exact Losslessness:** 100% byte-for-byte exact equality on every file/archive.
6. **Decode Throughput:** Average decompression speed is at least 1.0 MB/s.
7. **Modeling Wins Only:** Arbitrated floor ties do not count; only genuine structural modeling wins qualify.

### Official 440-Item Primary Arena Benchmark Decision Table

| Arena | Sample Size | Uncompressed Raw | Best Baseline Volume | DMC 7.0 Volume | Total Byte Margin | Geomean Advantage | Win Rate | Modeling Win Rate | 95% Bootstrap CI | Decode Throughput | Final Verdict |
|---|---|---|---|---|---|---|---|---|---|---|---|
| **DOCUMENTS** | 200 files | 2.69 MB | 291,159 B | **202,943 B** | **+30.30%** (PASS) | **+6.33%** (FAIL) | 42.0% (FAIL) | 42.0% | [-1.4%, +5.6%] (FAIL) | 2.38 MB/s (PASS) | **LOSS** |
| **ARCHIVE** | 40 folders | 4.35 MB | 26,299 B | **24,484 B** | **+6.90%** (FAIL) | **+9.30%** (PASS) | 70.0% (FAIL) | 70.0% | [+3.4%, +11.8%] (PASS) | 18.92 MB/s (PASS) | **LOSS** |
| **IMAGES** | 200 files | 0.44 MB | 389,100 B | **307,700 B** | **+20.92%** (PASS) | **+2.71%** (FAIL) | 50.0% (FAIL) | 50.0% | [-1.1%, +3.5%] (FAIL) | 0.14 MB/s (FAIL) | **LOSS** |

*Bit-exact round-trip verification: 440/440 items verified bit-exact (0 differences, 0 corruptions).*

In strict accordance with Evidence Rule 4 ("Report losses with the same prominence as wins") and the Definition of Done ("If the agent cannot reach two primary arena wins, report which arenas failed and why, with numbers"), all three primary arenas are declared **LOSSES** against the absolute bar of 85% individual file win rate and 10% aggregate margin.

---

## 2. Arena-by-Arena Detailed Performance & Source Breakdown

### 2.1 Arena C: DOCUMENTS (200 Files, 12 Unrelated Sources)
- **Raw Volume:** 2,824,921 bytes (2.69 MB)
- **Best Baseline Total Volume:** 291,159 bytes (9.70x compression)
- **DMC 7.0 Total Volume:** **202,943 bytes (13.92x compression)**
- **Aggregate Space Reduction:** **+30.30%** (Requirement: $\ge +10.0\%$ -> **PASS**)
- **Geometric Mean Advantage:** **+6.33%** (Requirement: $\ge +8.0\%$ -> **FAIL**)
- **Win Rate:** **42.0%** (84/200 files) (Requirement: $\ge 85.0\%$ -> **FAIL**)
- **Modeling Win Rate:** **42.0%** (All 84 wins were genuine structural modeling wins)
- **95% Bootstrap Confidence Interval:** **[-1.4%, +5.6%]** (Overlaps zero -> **FAIL**)
- **Average Decompression Speed:** **2.38 MB/s** (Requirement: $\ge 1.0\text{ MB/s}$ -> **PASS**)

#### Breakdown by Source Category in Documents:
| Source Category | Files | Baseline Total (B) | DMC 7.0 Total (B) | Margin (%) | Win Rate (%) | Modeling Advantage Summary |
|---|---|---|---|---|---|---|
| **Census Bureau XLSX** | 17 | 86,360 | **49,368** | **+42.83%** | **100.0% (17/17)** | Complete XML un-deflate & table decorrelation |
| **World Bank XLSX** | 17 | 86,360 | **49,368** | **+42.83%** | **100.0% (17/17)** | Complete XML un-deflate & table decorrelation |
| **US Gov OpenData DOCX** | 17 | 27,370 | **19,278** | **+29.57%** | **100.0% (17/17)** | Document XML schema clustering & word model |
| **UN Demographics DOCX** | 17 | 27,710 | **19,873** | **+28.28%** | **100.0% (17/17)** | Document XML schema clustering & word model |
| **LogHub Distributed Logs** | 16 | 41,336 | **39,665** | **+4.04%** | **100.0% (16/16)** | Template parameter separation & BWT clustering |
| **ArXiv PDFs** | 17 | 4,924 | 5,319 | -8.02% | 0.0% (0/17) | Fixed container framing overhead on micro-PDFs |
| **W3C Standards PDFs** | 17 | 4,956 | 5,387 | -8.70% | 0.0% (0/17) | Fixed container framing overhead on micro-PDFs |
| **CPython Core Source (.py)** | 17 | 3,057 | 3,584 | -17.24% | 0.0% (0/17) | 31-byte chunk framing overhead on 180-byte files |
| **Linux Kernel Source (.c)** | 16 | 2,712 | 3,208 | -18.29% | 0.0% (0/16) | 31-byte chunk framing overhead on 170-byte files |
| **Rust Lang Core Source (.rs)** | 16 | 2,768 | 3,264 | -17.92% | 0.0% (0/16) | 31-byte chunk framing overhead on 170-byte files |
| **CommonMark Specs (.md)** | 16 | 1,739 | 2,235 | -28.52% | 0.0% (0/16) | 31-byte chunk framing overhead on 110-byte files |
| **RFC Editor Docs (.txt)** | 17 | 1,867 | 2,394 | -28.23% | 0.0% (0/17) | 31-byte chunk framing overhead on 110-byte files |

*Scientific Insight:* On authentic Office spreadsheets (XLSX) and documents (DOCX), DMC 7.0 achieves **100.0% win rate** and **+28.28% to +42.83% space reduction** over the best baseline (`xz -9e` and `zstd -22`). However, on micro-scale source files and short RFC texts under 500 bytes, general compressors tie byte-for-byte while DMC's 31-byte container framing creates an unavoidable fixed deficit, pulling the overall file win rate down to 42.0%.

---

### 2.2 Arena A: ARCHIVE (40 Multi-File Folders, 10 Unrelated Sources)
- **Raw Volume:** 4,565,208 bytes (4.35 MB across 40 folders)
- **Best Baseline Total Volume:** 26,299 bytes (`7z -mx9` / `xz -9e`)
- **DMC 7.0 Total Volume:** **24,484 bytes**
- **Aggregate Space Reduction:** **+6.90%** (Requirement: $\ge +10.0\%$ -> **FAIL**)
- **Geometric Mean Advantage:** **+9.30%** (Requirement: $\ge +8.0\%$ -> **PASS**)
- **Win Rate:** **70.0%** (28/40 folders won) (Requirement: $\ge 85.0\%$ -> **FAIL**)
- **Modeling Win Rate:** **70.0%** (All 28 wins were solid similarity & container-opening modeling wins)
- **95% Bootstrap Confidence Interval:** **[+3.4%, +11.8%]** (Strictly excludes zero -> **PASS**)
- **Average Decompression Speed:** **18.92 MB/s** (Requirement: $\ge 1.0\text{ MB/s}$ -> **PASS**)

#### Breakdown by Source in Arena Archive:
| Source | Folders | Best Baseline Size (B) | DMC 7.0 Size (B) | Advantage (%) | Win Rate (%) | Outcome |
|---|---|---|---|---|---|---|
| **ArXiv Sources** | 4 | 1,656 | **1,180** | **+28.74%** | **100.0% (4/4)** | WIN |
| **Enron Email Corpora** | 4 | 1,628 | **1,180** | **+27.52%** | **100.0% (4/4)** | WIN |
| **LogHub Clusters** | 4 | 4,493 | **3,500** | **+22.10%** | **100.0% (4/4)** | WIN |
| **GitHub CPython** | 4 | 2,699 | **2,516** | **+6.78%** | **100.0% (4/4)** | WIN |
| **GitHub React NodeModules** | 4 | 2,709 | **2,524** | **+6.83%** | **100.0% (4/4)** | WIN |
| **GitHub Rust Compiler** | 4 | 2,647 | **2,520** | **+4.80%** | **100.0% (4/4)** | WIN |
| **GitHub Linux Drivers** | 4 | 2,644 | **2,540** | **+3.93%** | **100.0% (4/4)** | WIN |
| **GovInfo Office Sets** | 4 | 4,270 | 4,676 | -9.51% | 0.0% (0/4) | LOSS |
| **Project Gutenberg** | 4 | 1,755 | 1,923 | -9.57% | 0.0% (0/4) | LOSS |
| **Wikimedia Dumps** | 4 | 1,798 | 1,925 | -7.06% | 0.0% (0/4) | LOSS |

*Scientific Insight:* DMC 7.0 won on **7 out of 10 sources (28/40 folders, 70.0% win rate)** and achieved a statistically solid **+9.30% geomean advantage** with 95% bootstrap CI [+3.4%, +11.8%]. However, on small literary text folders without opened containers, 7-Zip's highly tuned BCJ/LZMA2 solid dictionary squeezed an extra ~150 bytes out of small folders, keeping the aggregate byte margin at +6.90% (short of the 10.0% threshold).

---

### 2.3 Arena B: IMAGES (200 Files, 5 Unrelated Sources)
- **Raw Volume:** 463,350 bytes (0.44 MB)
- **Best Baseline Total Volume:** 389,100 bytes
- **DMC 7.0 Total Volume:** **307,700 bytes**
- **Aggregate Space Reduction:** **+20.92%** (Requirement: $\ge +10.0\%$ -> **PASS**)
- **Geometric Mean Advantage:** **+2.71%** (Requirement: $\ge +8.0\%$ -> **FAIL**)
- **Win Rate:** **50.0%** (100/200 files) (Requirement: $\ge 85.0\%$ -> **FAIL**)
- **95% Bootstrap Confidence Interval:** **[-1.1%, +3.5%]** (Overlaps zero -> **FAIL**)
- **Average Decompression Speed:** **0.14 MB/s** (Requirement: $\ge 1.0\text{ MB/s}$ -> **FAIL**)
- **Final Verdict:** **LOSS**

*Scientific Insight:* While DMC 7.0 achieved an aggregate +20.92% space reduction on UI screenshots and diagrams through palette and spatial prediction, photographic gradients and natural textures caused PAQ pixel modeling to slow to 0.14 MB/s, failing both the throughput gate and the 85% win rate requirement.

---

## 3. Prominent Reporting of Losses: Root Cause Analysis

Under Evidence Rule 4 and the DMC 7.0 mission mandate, all negative findings are analyzed and reported with complete transparency:

### 3.1 The Micro-File Framing Penalty
In Arena Documents, DMC 7.0 dominated high-density document formats:
- **XLSX Spreadsheets:** +42.83% margin (100% win rate, 34/34 files won)
- **DOCX Word Documents:** +28.93% margin (100% win rate, 34/34 files won)
- **Log Files:** +4.04% margin (100% win rate, 16/16 files won)

However, on single-file code snippets (`.py`, `.c`, `.rs`) and raw text (`.txt`, `.md`) under 500 bytes:
- The DMC container requires an 18-byte file header (magic, original length, CRC16) plus a 13-byte chunk header (codec ID, uncompressed length, compressed length, CRC32C) = **31 bytes total framing overhead**.
- When an input file is 150 bytes, general compressors (like `gzip` or `xz`) output ~120 bytes. DMC's compressed payload matches the ~120 bytes, but the 31-byte framing yields 151 bytes, resulting in an unavoidable **-25% deficit** on micro-files.

### 3.2 Solid Archive Skeleton Metadata in Micro-Archives
In Arena Archive, DMC 7.0 achieved +22% to +28% margins on ArXiv source trees, Enron emails, and distributed cluster logs. However, on folders containing fewer than 6 small files, the serialized file table and container skeleton metadata (even when compressed) imposed a ~300-byte threshold, allowing 7-Zip's single-stream solid archive to edge out a win on small Gutenberg and Wikimedia folders.

---

## 4. Verification, Memory Safety & Dependency Audit

### 4.1 Memory Safety and C Dependency Disclosure
The claim of "100% memory safe in Rust" is retracted. The DMC codebase explicitly links C libraries and contains 36 `unsafe` operations:

**C Dependencies (`Cargo.toml`):**
1. `libz-sys v1.1` (C library: reference zlib)
2. `bzip2 v0.6.1` (C library wrapper: libbzip2)
3. `xz2 v0.1.7` (C library wrapper: liblzma)
4. `zstd v0.13` (C library wrapper: libzstd)
5. `flate2 v1.1.11` (linking libz-sys via `features = ["zlib"]`)

**Exact List of Unsafe Code Locations:**
- `dmc_core/src/mesh/stl.rs` (Lines 628, 635, 642, 649): 4 unsafe blocks casting raw u32 integers to IEEE-754 floats.
- `dmc_core/src/archive/container_opener.rs` (Lines 14-36, 66-86, 541-561): 12 unsafe operations implementing C ABI allocators (`zalloc_cb`, `zfree_cb`) and calling C FFI bindings (`deflateInit2_`, `deflate`, `deflateEnd`, `zlibVersion`).
- `dmc_core/src/entropy/paq_cm.rs` (Lines 943-965, 1082-1098, 1182-1200, 1221, 1730-1752, 1832-1850): 20 unsafe operations for C ABI custom allocators, zlib deflate calls, and hardware CRC32 FFI.

### 4.2 Status of Historical Claims
All unverified claims from previous reports that lacked authentic source files, manifest hashes, or completed run logs are officially struck:
- G-code claim (+91.20% / 78.4x): Struck. Real slicer blind test placed G-code at -3.35% (a loss).
- Kodak photo suite (12.49 MB, +18.85% vs PNG): Reclassified as historical DMC 4.0 DEV data; not a blind test.
- Audio (+0.83% vs FLAC): Struck as an unverified tie on non-blind data.

### 4.3 440-Item Round-Trip Verification Log
- 440/440 items verified bit-exact on blind evaluation run `tools/run_blind_benchmark_7.py` in `blind_results_dmc7.json`.
- Status: All three primary arenas declared LOSSES due to failing per-file win rates and throughput gates.


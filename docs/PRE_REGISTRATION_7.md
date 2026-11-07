# DMC 7.0 Official Pre-Registration Commitment

**Date:** November 2026  
**Project:** DMC 7.0 (Dynamic Multidimensional Compression)  
**Research Branch:** `dmc-v7-research`  

---

## 1. Frozen Code Baseline
- **Frozen Code Git Commit:** `4fbc699e900780c9b9d51120d18f47529f4e5c30`
- **Shipped Binary Build:** DMC 7.0.0 (`./dmc`) compiled with Rust 2024 (stable-aarch64-apple-darwin) in release profile (`-O3`, LTO, strip).
- **Binary Status:** Code is frozen. No modifications to compression logic or parameters are permitted after this pre-registration commit.

---

## 2. Blind Manifest Pre-Registration Hash
- **Blind Manifest File:** `manifests/manifest_blind_dmc7.json`
- **Manifest Item Count:** 440 blind evaluation items
  - Arena A (Archive): 40 multi-file real folders
  - Arena C (Documents): 200 real document files (PDF, DOCX, XLSX, Code, Logs)
  - Arena B (Images): 200 real images (PNG, Screenshots, Rasters)
- **Pre-Committed SHA-256:**
  ```
  fb9ff5c100d907b8189cf2563d9d7ecf3c68559ffa031b7836dc19a5b3955892
  ```

---

## 3. Strict Arena Win Criteria (Win-D / Decisive Victory)

For an arena to be declared a **DECISIVE WIN (Win-D)** under the Rules of Evidence, all of the following seven criteria must be satisfied on the uninspected blind dataset:

1. **Total Space Reduction Margin:**  
   Total compressed bytes produced by DMC 7.0 must be **at least 10.0% smaller** than the best public baseline at its maximum compression setting:
   $$\text{Margin}_{\text{total}} = \frac{\text{Bytes}_{\text{BestBaseline}} - \text{Bytes}_{\text{DMC}}}{\text{Bytes}_{\text{BestBaseline}}} \ge 10.0\%$$
   Baselines tested: `7z -mx9` (LZMA2), `xz -9e`, `zstd --ultra -22`, `brotli -11`, `zip -9`, `bzip2 -9`, `gzip -9`.

2. **Geometric Mean Advantage:**  
   The geometric mean of per-item ratio advantage must be **at least 8.0%**:
   $$\text{Geomean Advantage} = \exp\left( \frac{1}{N} \sum_{i=1}^N \ln\left( \frac{\text{Baseline}_i}{\text{DMC}_i} \right) \right) - 1.0 \ge 8.0\%$$

3. **Per-Item Win Rate:**  
   DMC 7.0 must win on **at least 85.0%** of individual items ($N_{\text{won}} / N_{\text{total}} \ge 0.85$).

4. **Statistical Bootstrap Rigor:**  
   The 95% bootstrap confidence interval (2,000 resamples of items) of the geomean advantage and total byte margin must strictly exclude zero:
   $$\text{CI}_{95\%}[\text{Advantage}] > 0.0\%$$

5. **Bit-Exact Mathematical Losslessness:**  
   100% of all evaluated items must be restored bit-for-bit identical to the original input ($0$ differences, $0$ corruptions, verified by SHA-256 and CRC32C).

6. **Decompression Throughput:**  
   Average decompression speed must be **at least 1.0 MB/s** on standard hardware.

7. **Modeling Wins vs Arbitrated Floors:**  
   Floors by arbitration (min over general compressors) prove no modeling advantage and are counted as ties/non-wins. Only genuine structural modeling wins (container opening, solid clustering, context mixing) count toward the Win verdict.

---

## 4. Diversity & Independence Standards
- Every blind set draws from **at least five unrelated public sources**:
  - Arena A: GitHub (CPython, Rust, React, Linux drivers), Project Gutenberg, Wikimedia, GovInfo, ArXiv.
  - Arena C: ArXiv PDFs, W3C standards, US Federal Open Data DOCX, UN Demographics, World Bank / Census XLSX, CPython / Linux / Rust source code, LogHub distributed logs.
  - Arena B: Wikimedia Commons, Kodak lossless set, Application UI screenshots, Open Images, TCIA medical rasters.
- Stratified by size across small, medium, and large files.
- Single frozen benchmark execution run with unedited output.

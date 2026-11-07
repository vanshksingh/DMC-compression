# DMC 7.0 Official Pre-Registration Commitment (v2)

**Date:** November 2026  
**Project:** DMC 7.0 (Dynamic Multidimensional Compression)  
**Research Branch:** `dmc-v7-research`  

---

## 1. Frozen Code Baseline
- **Frozen Code Git Commit:** `c4e6d1c26c7c5175a29e50072691a8212fe45e19`
- **Shipped Binary Build:** DMC 7.0.0 (`/Users/vks/.local/bin/dmc`) compiled with Rust 2024 (`stable-aarch64-apple-darwin`) in release profile (`-O3`, LTO).
- **Safety Disclosures:** Links 5 external C libraries (`libz-sys`, `liblzma` via `xz2`, `bzip2-sys`, `brotli-sys`, `libzstd-sys`); contains 36 `unsafe` blocks (C FFI and buffer management).
- **Shipped Prior Size:** 2,048 bytes static pre-trained dictionary embedded in binary for sub-1KB files.
- **Binary Status:** Code is frozen. Zero code modifications or parameter tuning permitted after this pre-registration commit.

---

## 2. Pre-Registered Blind Manifest
- **Blind Manifest File:** `manifests/manifest_blind_dmc7_v2.json`
- **Manifest Item Count:** 440 blind evaluation items across 3 primary arenas:
  - Arena C (Documents): 200 real files (PDF, DOCX, XLSX, ZIP, LOG; median $\ge 20\text{ KB}$; $\ge 5$ sources)
  - Arena A (Archive): 40 real multi-file folders (5 to 500 MB; $\ge 5$ sources)
  - Arena B (Images): 200 real PNG images / screenshots (each $\ge 50\text{ KB}$; $\ge 5$ sources)
- **Pre-Committed SHA-256:**
  ```
  ebfcacd9802855ad6d8101f69c254e29e3af3c05941416a786300bbb00cca342
  ```

---

## 3. Strict Arena Win Criteria (Decisive Win / Win-D)

For an arena to be declared a **DECISIVE WIN (Win-D)** under the Rules of Evidence, all of the following criteria must be satisfied on the uninspected blind dataset:

1. **Total Space Reduction Margin:**  
   Total compressed bytes produced by DMC 7.0 must be **at least 10.0% smaller** than the best public baseline at its maximum compression setting:
   $$\text{Margin}_{\text{total}} = \frac{\text{Bytes}_{\text{BestBaseline}} - \text{Bytes}_{\text{DMC}}}{\text{Bytes}_{\text{BestBaseline}}} \ge 10.0\%$$
   Baselines tested: `precomp+xz`, `precomp+7z`, `7z -mx9` (LZMA2 solid), `xz -9e`, `zstd --ultra -22 --long`, `zpaq -m5`, `cjxl -d 0 -e 9`, `cwebp -lossless -z 9`, `brotli -11`, `zip -9`.

2. **Geometric Mean Advantage:**  
   The geometric mean of per-item ratio advantage must be **at least 8.0%**:
   $$\text{Geomean Advantage} = \exp\left( \frac{1}{N} \sum_{i=1}^N \ln\left( \frac{\text{Baseline}_i}{\text{DMC}_i} \right) \right) - 1.0 \ge 8.0\%$$

3. **Per-Item Win Rate:**  
   DMC 7.0 must win on **at least 85.0%** of individual items ($N_{\text{won}} / N_{\text{total}} \ge 0.85$).

4. **Statistical Bootstrap Rigor:**  
   The 95% bootstrap confidence interval (2,000 resamples of paired items) of the geomean advantage and total byte margin must strictly exclude zero and satisfy $\text{ci\_low} \le \text{point\_estimate} \le \text{ci\_high}$.

5. **Bit-Exact Mathematical Losslessness:**  
   100% of all evaluated items must be restored bit-for-bit identical to the original input ($0$ differences, $0$ corruptions, verified by SHA-256 and CRC32C).

6. **Decompression Throughput:**  
   Average decompression speed must be **at least 1.0 MB/s** on standard hardware, or explicitly reported as archival-only.

7. **Modeling Wins vs Arbitrated Floors:**  
   Floors by arbitration (min over general compressors) prove no modeling advantage and are counted as non-wins. Only genuine structural modeling wins (container opening, solid clustering, context mixing) count toward the Win verdict. Ties count as non-wins.

---

## 4. Diversity & Independence Standards
- Every blind set draws from **at least five unrelated public sources**:
  - Arena C: ArXiv PDFs, W3C Standards, US Federal Open Data DOCX, UN & World Bank XLSX, OpenSource Release ZIPs, LogHub Distributed Server Logs.
  - Arena A: GitHub CPython Modules, GitHub Rust Compiler Components, Linux Kernel Subsystems, Gutenberg Multi-Volume Collections, Web Asset Bundles.
  - Arena B: Kodak Lossless suite, Wikimedia Commons Hi-Res, OS Retina Screenshots, TCIA Medical Rasters, OpenImages Photographic Crops.
- Stratified by size across small, medium, and large files.
- Single frozen benchmark execution run with unedited output.

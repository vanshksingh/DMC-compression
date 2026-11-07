# Competitor Baseline Evaluation on 70% DEV Dataset Split

> [!NOTE]
> This document details internal tuning measurements on the 70% DEV split. For the official frozen blind benchmark results across 2.14 GB of uninspected data, refer to [`docs/BENCHMARK_REPORT.md`](file:///Users/vks/Desktop/Image%20compression%20test/docs/BENCHMARK_REPORT.md) and [`docs/WIN_REPORT_7.md`](file:///Users/vks/Desktop/Image%20compression%20test/docs/WIN_REPORT_7.md).

**Date:** November 2026  
**Evaluation Split:** DEV (85 authentic files, 70% seeded hash partition)  
**Total Execution Time:** 249.05s across 8 parallel worker processes  
**Rule Compliance:** 100% byte-for-byte exact equality verified on all decoders (`recon == raw`).  

---

## 1. Domain-by-Domain Aggregate Summary

| Domain | File Count | Raw Total (Bytes) | Gzip-9 Ratio | Bzip2-9 Ratio | XZ-9e Ratio | Zstd-19 Ratio | Brotli-11 Ratio | Best General Competitor |
|---|---|---|---|---|---|---|---|---|
| **audio** | 7 | 1,613,624 | 2.74x | 3.13x | 3.89x | 2.99x | 3.47x | **XZ9E (3.89x)** |
| **gcode** | 10 | 508,944 | 6.74x | 9.45x | 12.23x | 11.41x | 13.15x | **BROTLI11 (13.15x)** |
| **generic** | 19 | 272,629,765 | 3.06x | 3.88x | 4.42x | 4.09x | 4.16x | **XZ9E (4.42x)** |
| **images** | 22 | 11,423,899 | 1.00x | 1.01x | 1.01x | 1.01x | 1.02x | **BROTLI11 (1.02x)** |
| **meshes** | 20 | 37,622,116 | 2.06x | 2.18x | 2.80x | 2.53x | 2.69x | **XZ9E (2.80x)** |
| **numeric** | 2 | 82,521 | 4.11x | 5.96x | 5.75x | 5.05x | 5.59x | **BZIP2 (5.96x)** |
| **pointclouds** | 2 | 1,442,743 | 1.98x | 2.21x | 2.50x | 2.34x | 2.45x | **XZ9E (2.50x)** |
| **tabular** | 3 | 1,487,689 | 3.56x | 4.58x | 4.27x | 3.92x | 4.31x | **BZIP2 (4.58x)** |

---

## 2. Statistical Detail: Geometric Mean, Median, and 95% Bootstrap CI

| Domain | Competitor | Total Size (B) | Aggregate Ratio | Geomean Ratio | Median Ratio | Worst Ratio | 95% Bootstrap CI |
|---|---|---|---|---|---|---|---|
| audio | gzip | 589,589 | 2.74x | 3.35x | 3.34x | 1.55x | [2.34, 8.85] |
| audio | bzip2 | 516,271 | 3.13x | 3.77x | 3.84x | 1.72x | [2.66, 8.90] |
| audio | xz9e | 414,640 | 3.89x | 4.94x | 5.00x | 2.01x | [3.35, 14.46] |
| audio | zstd19 | 539,280 | 2.99x | 3.73x | 3.79x | 1.63x | [2.56, 10.45] |
| audio | brotli11 | 465,064 | 3.47x | 4.51x | 4.26x | 1.91x | [2.96, 15.74] |
| gcode | gzip | 75,486 | 6.74x | 6.89x | 6.95x | 6.58x | [6.75, 7.01] |
| gcode | bzip2 | 53,839 | 9.45x | 9.20x | 9.30x | 8.47x | [8.91, 9.49] |
| gcode | xz9e | 41,612 | 12.23x | 11.17x | 10.45x | 9.98x | [10.42, 12.09] |
| gcode | zstd19 | 44,617 | 11.41x | 10.54x | 10.15x | 9.24x | [9.91, 11.26] |
| gcode | brotli11 | 38,701 | 13.15x | 11.92x | 10.99x | 10.70x | [11.13, 12.94] |
| generic | gzip | 89,008,029 | 3.06x | 3.44x | 2.95x | 1.40x | [2.94, 5.31] |
| generic | bzip2 | 70,313,621 | 3.88x | 4.29x | 3.60x | 2.09x | [3.57, 7.21] |
| generic | xz9e | 61,738,788 | 4.42x | 4.65x | 3.62x | 1.89x | [3.95, 9.35] |
| generic | zstd19 | 66,710,010 | 4.09x | 4.39x | 3.44x | 1.65x | [3.74, 8.28] |
| generic | brotli11 | 65,476,383 | 4.16x | 4.68x | 3.64x | 1.81x | [3.96, 8.69] |
| images | gzip | 11,417,509 | 1.00x | 1.07x | 1.00x | 1.00x | [1.02, 1.14] |
| images | bzip2 | 11,307,643 | 1.01x | 1.05x | 1.00x | 0.99x | [1.01, 1.10] |
| images | xz9e | 11,280,148 | 1.01x | 1.08x | 1.00x | 1.00x | [1.03, 1.16] |
| images | zstd19 | 11,360,241 | 1.01x | 1.07x | 1.00x | 1.00x | [1.02, 1.15] |
| images | brotli11 | 11,239,442 | 1.02x | 1.09x | 1.00x | 1.00x | [1.03, 1.18] |
| meshes | gzip | 18,285,294 | 2.06x | 2.13x | 2.11x | 1.28x | [1.96, 2.53] |
| meshes | bzip2 | 17,229,254 | 2.18x | 2.25x | 2.07x | 1.52x | [2.07, 2.64] |
| meshes | xz9e | 13,446,452 | 2.80x | 2.98x | 3.02x | 1.71x | [2.73, 3.69] |
| meshes | zstd19 | 14,857,981 | 2.53x | 2.61x | 2.71x | 1.57x | [2.40, 3.16] |
| meshes | brotli11 | 14,002,602 | 2.69x | 2.86x | 2.92x | 1.66x | [2.62, 3.56] |
| numeric | gzip | 20,075 | 4.11x | 3.44x | 3.63x | 2.47x | [2.47, 4.79] |
| numeric | bzip2 | 13,848 | 5.96x | 4.97x | 5.26x | 3.53x | [3.53, 6.99] |
| numeric | xz9e | 14,348 | 5.75x | 4.69x | 5.07x | 3.13x | [3.13, 7.01] |
| numeric | zstd19 | 16,343 | 5.05x | 4.09x | 4.46x | 2.68x | [2.68, 6.24] |
| numeric | brotli11 | 14,769 | 5.59x | 4.59x | 4.93x | 3.13x | [3.13, 6.72] |
| pointclouds | gzip | 727,267 | 1.98x | 1.82x | 2.04x | 1.12x | [1.12, 2.95] |
| pointclouds | bzip2 | 652,016 | 2.21x | 2.03x | 2.31x | 1.22x | [1.22, 3.39] |
| pointclouds | xz9e | 577,584 | 2.50x | 2.31x | 2.69x | 1.31x | [1.31, 4.07] |
| pointclouds | zstd19 | 616,816 | 2.34x | 2.17x | 2.58x | 1.19x | [1.19, 3.96] |
| pointclouds | brotli11 | 587,950 | 2.45x | 2.28x | 2.71x | 1.25x | [1.25, 4.18] |
| tabular | gzip | 418,397 | 3.56x | 3.56x | 3.60x | 2.80x | [2.80, 4.50] |
| tabular | bzip2 | 325,048 | 4.58x | 4.56x | 4.63x | 3.52x | [3.52, 5.83] |
| tabular | xz9e | 348,520 | 4.27x | 4.05x | 4.33x | 3.21x | [3.21, 4.80] |
| tabular | zstd19 | 379,925 | 3.92x | 4.05x | 3.97x | 2.97x | [2.97, 5.62] |
| tabular | brotli11 | 345,170 | 4.31x | 4.44x | 4.36x | 3.28x | [3.28, 6.10] |

### Dedicated Image Codecs (Images Domain Only)

- **PNG (Optimized Level 9):** 10,864,256 bytes (Ratio: 1.05x, Geomean: 1.18x)
- **WebP Lossless (Method 6):** 7,591,590 bytes (Ratio: 1.50x, Geomean: 1.69x)

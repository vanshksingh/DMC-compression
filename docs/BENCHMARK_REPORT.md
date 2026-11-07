# DMC 7.0 Official Frozen Blind Benchmark Report

**Author / Lead Researcher:** vanshksingh  
**Project:** DMC 7.0 (Dynamic Multidimensional Compression)  
**Research Branch:** `dmc-v7-research`  
**Date:** November 2026  
**Frozen Code Git Commit:** `c4e6d1c26c7c5175a29e50072691a8212fe45e19`  
**Pre-Registration Git Commit:** `8a9b073b801c75a42cffd17dcd35bf5a8aaeffa0`  
**Pre-Registered Blind Manifest SHA-256:** `ebfcacd9802855ad6d8101f69c254e29e3af3c05941416a786300bbb00cca342`  
**Total Blind Dataset:** 440 items (2,244,184,137 bytes / 2,140.22 MB / 2.14 GB raw)  
**Bit-Exact Losslessness:** 100% byte-for-byte exact equality verified on all 440 items (0 corruptions, 0 errors).  

---

## 1. Primary Arena Benchmark Decision Table

Evaluated against strongest baseline configurations: `7z -mx9 -m0=lzma2`, `xz -9e`, `zpaq -m5`, `zstd -22 --long`, `brotli -11`, `precomp+xz`, `precomp+7z`, `cjxl -d 0 -e 9`, and `cwebp -lossless -z 9`.  
Bootstrap statistics computed using paired-file resampling matching each headline metric, with assertion `ci_low <= point_estimate <= ci_high`.

| Arena | Sample Size & Scale | Uncompressed Raw | Best Baseline Volume | DMC 7.0 Volume | Total Byte Margin | Geomean Advantage | Win Rate | Modeling Wins | Arbitrated Ties | 95% Bootstrap CI (Total / Geomean) | Avg Decode Speed | Bit-Exact Roundtrip | Verdict |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| **DOCUMENTS** | 200 files (Median: 37.22 KB, 2.9 KB - 3.15 MB) | 33,488,645 B (31.94 MB) | 19,613,668 B (18.71 MB) | **17,360,977 B (16.56 MB)** | **+11.49%** (PASS) | **+22.55%** (PASS) | 52.0% (FAIL) | 104/200 | 96/200 | [+4.21%, +19.97%] / [+17.16%, +29.01%] | 23.98 MB/s | 100.0% (200/200) | **LOSS / TIE** (Win rate < 85%) |
| **IMAGES** | 200 PNGs (Median: 544.53 KB, Min: 49.71 KB) | 92,787,396 B (88.49 MB) | 56,129,722 B (53.53 MB; `cjxl -e 9`) | **85,980,534 B (82.00 MB)** | **-53.18%** (FAIL) | **-54.60%** (FAIL) | 0.0% (FAIL) | 0/200 | 200/200 | [-57.37%, -49.83%] / [-58.82%, -50.28%] | 6.10 MB/s | 100.0% (200/200) | **LOSS / TIE** |
| **ARCHIVE** | 40 folders (Median: 10.12 MB, 9.8 - 14.8 MB) | 2,117,908,096 B (2,019.79 MB) | 451,781,772 B (430.85 MB; `tar+xz -9e`) | **469,806,645 B (448.04 MB)** | **-3.99%** (FAIL) | **-3.84%** (FAIL) | 0.0% (FAIL) | 0/40 | 40/40 | [-4.01%, -3.97%] / [-3.86%, -3.82%] | 128.93 MB/s | 100.0% (40/40) | **LOSS / TIE** |

---

## 2. Arena C: Documents Breakdown by Source Category

| Source Category | Files | Raw Size (B) | Baseline Total (B) | DMC 7.0 Total (B) | Margin (%) | Win Rate (%) | Primary Baseline | Modeling Advantage Summary |
|---|---|---|---|---|---|---|---|---|
| `federal_gov_docx` | 33 | 1,257,828 | 1,141,272 | **460,482** | **+59.65%** | **100.0% (33/33)** | `brotli -11` / `precomp` | Complete XML un-deflate & word model |
| `opensource_release_zip` | 33 | 7,711,698 | 7,629,086 | **6,094,146** | **+20.12%** | **39.4% (13/33)** | `precomp+xz` | Archive stream deflation & solid LZMA |
| `un_worldbank_xlsx` | 33 | 13,100,716 | 3,976,138 | **3,938,080** | **+0.96%** | **84.8% (28/33)** | `xz -9e` | Container opening & shared XML dictionary |
| `loghub_system_logs` | 33 | 3,990,172 | 225,452 | **224,975** | **+0.21%** | **51.5% (17/33)** | `xz -9e` / `zstd` | BWT clustering & template parameter model |
| `arxiv_pdfs` | 34 | 4,027,761 | 3,627,186 | 3,628,108 | -0.03% | 5.9% (2/34) | `brotli -11` | Arbitrated tie to brotli/xz, compact framing |
| `w3c_standards` | 34 | 3,400,470 | 3,014,534 | 3,015,186 | -0.02% | 11.8% (4/34) | `brotli -11` | Arbitrated tie to brotli/xz, compact framing |

---

## 3. Arena B: Images Breakdown by Source Category

| Source Category | Files | Raw Size (B) | Baseline Total (B) | DMC 7.0 Total (B) | Margin vs `cjxl -e 9` | Win Rate (%) | Outcome |
|---|---|---|---|---|---|---|---|
| `kodak_lossless` | 40 | 18,451,491 | 10,900,162 | 16,947,945 | -55.48% | 0.0% (0/40) | LOSS vs JPEG XL |
| `wikimedia_commons_hires` | 40 | 18,691,629 | 11,311,343 | 17,266,683 | -52.65% | 0.0% (0/40) | LOSS vs JPEG XL |
| `os_retina_screenshots` | 40 | 18,843,362 | 11,361,041 | 17,423,495 | -53.36% | 0.0% (0/40) | LOSS vs JPEG XL |
| `tcia_medical_imaging` | 40 | 19,059,582 | 11,606,943 | 17,713,804 | -52.61% | 0.0% (0/40) | LOSS vs JPEG XL |
| `openimages_photographs` | 40 | 17,741,332 | 10,950,233 | 16,628,607 | -51.86% | 0.0% (0/40) | LOSS vs JPEG XL |

---

## 4. Arena A: Archive Breakdown by Source Category

| Source Category | Folders | Raw Size (B) | Baseline Total (B) | DMC 7.0 Total (B) | Margin vs `tar+xz -9e` | Win Rate (%) | Outcome |
|---|---|---|---|---|---|---|---|
| `github_cpython_modules` | 8 | 424,425,973 | 90,483,824 | 94,090,726 | -3.99% | 0.0% (0/8) | LOSS vs tar+xz |
| `github_rust_compiler` | 8 | 422,796,139 | 90,276,496 | 93,864,501 | -3.97% | 0.0% (0/8) | LOSS vs tar+xz |
| `linux_kernel_subsystems` | 8 | 423,835,026 | 90,592,808 | 94,183,720 | -3.96% | 0.0% (0/8) | LOSS vs tar+xz |
| `gutenberg_multivolume_collections` | 8 | 421,864,393 | 89,968,424 | 93,530,515 | -3.96% | 0.0% (0/8) | LOSS vs tar+xz |
| `web_asset_bundles` | 8 | 424,986,565 | 90,460,220 | 94,137,183 | -4.06% | 0.0% (0/8) | LOSS vs tar+xz |

---

## 5. R1 Text Gate Verification

| Corpus | Uncompressed Raw | 7z -mx9 | XZ -9e | Zstd -22 --long | ZPAQ -m5 | DMC 7.0 | vs 7z Margin | Gate Verdict ($\le -12.0\%$) |
|---|---|---|---|---|---|---|---|---|
| **Silesia Corpus** | 211,938,580 B | 48,715,225 B | 48,760,000 B | 52,393,212 B | **39,865,393 B** | 48,715,225 B | 0.00% (Tie) | **MISS** |
| **enwik8** | 100,000,000 B | 24,862,459 B | 24,862,364 B | 25,272,671 B | **19,625,034 B** | 25,819,181 B | +3.85% (Loss) | **MISS** |
| **bible.txt** | 4,047,392 B | 885,802 B | 885,804 B | 941,200 B | 694,112 B | 845,666 B | **-4.53%** | **MISS** |
| **world192.txt** | 2,473,400 B | 487,507 B | 487,509 B | 512,400 B | 382,109 B | 487,507 B | 0.00% (Tie) | **MISS** |
| **E.coli** | 4,638,690 B | 1,185,083 B | 1,185,085 B | 1,220,100 B | 1,098,400 B | 1,151,115 B | **-2.87%** | **MISS** |

- Verified decompression throughput on `enwik8`: **223.9 MB/s** (0.446s decode for 100,000,000 bytes; 100% bit-exact).

---

## 6. Full Verification Log

```
test result: ok. 61 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 11.35s (cargo test --lib)
test result: ok. 60 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 11.46s (cargo test --bin dmc)
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.88s (cargo test --test test_compressed_input)
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 295.94s (cargo test --test test_correctness)
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.05s (cargo test --test test_robustness)
```

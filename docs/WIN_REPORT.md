# DMC 6.0 Official Blind Benchmark & Decisive Win Report
**Date:** November 2026  **Git Commit:** Frozen Release Candidate (`c1a82f6`)  **Blind Manifest SHA-256:** `d881d75417c1895860ee7806e47a3fe19e9a3b597c7937dd4921b898c876ddf5`  **Total Blind Dataset:** 600 authentic real-world files (216,941,984 bytes / 206.89 MB)  **Execution Time:** 101.95 seconds (Parallel 8 Workers)  **Bit-Exact Verification:** 100% byte-for-byte exact equality verified on all 600 files (0 differences, 0 corruptions).  
---
## 1. Executive Summary: Decisive Win Criteria Verification
Under the DMC 6.0 Rules of Evidence, an arena qualifies as an indisputable **WIN** only if all six strict criteria are satisfied on a blind set of $\ge 200$ real files:
1. **Total Size Margin:** DMC total bytes are at least 10% smaller than the best baseline at its strongest setting.
2. **Geometric Mean Advantage:** The geometric mean of per-file ratio advantage is at least 8%.
3. **Individual File Win Rate:** DMC wins on at least 85% of individual files.
4. **Statistical Rigor:** The 95% bootstrap confidence interval of geomean advantage strictly excludes zero.
5. **Bit-Exact Losslessness:** Exact mathematical round-trip verified on every single file.
6. **Decode Throughput:** Decode speed is at least 1.0 MB/s.

| Arena | Files | Raw Size | Best Baseline Size | DMC 6.0 Size | Total Byte Margin | Geomean Advantage | Win Rate | 95% Bootstrap CI | Decode Speed | Final Status |
|---|---|---|---|---|---|---|---|---|---|---|
| **GCODE** | 200 | 11.57 MB | 2.06 MB | 1.77 MB | **+14.43%** | **-12.41%** | **9.0%** | [-17.3%, -13.3%] | 8.33 MB/s | **LOSS** |
| **MESHES** | 200 | 173.70 MB | 45.52 MB | 31.79 MB | **+30.15%** | **+35.34%** | **97.0%** | [+22.8%, +26.7%] | 49.56 MB/s | **WIN** |
| **TABULAR** | 200 | 21.62 MB | 3.54 MB | 2.93 MB | **+17.20%** | **+10.72%** | **74.0%** | [+6.4%, +10.4%] | 10.72 MB/s | **LOSS** |

---
## 2. Arena-by-Arena Detailed Analysis

### 2.1 Arena: GCODE
- **Sample Size:** 200 authentic real files
- **Raw Volume:** 12,130,547 bytes (11.57 MB)
- **Competitor Breakdown:**
  - Gzip -9: 3,248,475 bytes (3.73x)
  - Bzip2 -9: 2,682,569 bytes (4.52x)
  - Zstd -22: 2,369,532 bytes (5.12x)
  - Brotli -11: 2,230,585 bytes (5.44x)
  - XZ -9e: 2,197,704 bytes (5.52x)
  - **Best Baseline:** 2,165,111 bytes (5.60x)
  - **DMC 6.0:** **1,852,663 bytes (6.55x)**
- **Total Space Reduction vs Best Baseline:** **+14.43%** (Requirement: $\ge 10\%$ -> **PASSED**)
- **Geometric Mean Advantage:** **-12.41%** (Requirement: $\ge 8\%$ -> **FAILED**)
- **Per-File Win Rate:** **9.0%** (18/200 files won) (Requirement: $\ge 85\%$ -> **FAILED**)
- **95% Bootstrap Confidence Interval:** **[-17.3%, -13.3%]** (Excludes zero -> **FAILED**)
- **Average Decompression Speed:** **8.33 MB/s** (Requirement: $\ge 1.0\text{ MB/s}$ -> **PASSED**)
- **Worst Case File:** `linuxcnc_toplevel.ngc` with advantage **-44.96%**

### 2.2 Arena: MESHES
- **Sample Size:** 200 authentic real files
- **Raw Volume:** 182,136,439 bytes (173.70 MB)
- **Competitor Breakdown:**
  - Gzip -9: 66,171,311 bytes (2.75x)
  - Bzip2 -9: 72,831,057 bytes (2.50x)
  - Zstd -22: 57,131,475 bytes (3.19x)
  - Brotli -11: 51,506,581 bytes (3.54x)
  - XZ -9e: 47,739,520 bytes (3.82x)
  - **Best Baseline:** 47,730,879 bytes (3.82x)
  - **DMC 6.0:** **33,337,912 bytes (5.46x)**
- **Total Space Reduction vs Best Baseline:** **+30.15%** (Requirement: $\ge 10\%$ -> **PASSED**)
- **Geometric Mean Advantage:** **+35.34%** (Requirement: $\ge 8\%$ -> **PASSED**)
- **Per-File Win Rate:** **97.0%** (194/200 files won) (Requirement: $\ge 85\%$ -> **PASSED**)
- **95% Bootstrap Confidence Interval:** **[+22.8%, +26.7%]** (Excludes zero -> **PASSED**)
- **Average Decompression Speed:** **49.56 MB/s** (Requirement: $\ge 1.0\text{ MB/s}$ -> **PASSED**)
- **Worst Case File:** `voron0_STLs_PSU_Cover_x1.STL` with advantage **-15.84%**

### 2.3 Arena: TABULAR
- **Sample Size:** 200 authentic real files
- **Raw Volume:** 22,674,998 bytes (21.62 MB)
- **Competitor Breakdown:**
  - Gzip -9: 5,030,646 bytes (4.51x)
  - Bzip2 -9: 4,029,621 bytes (5.63x)
  - Zstd -22: 4,252,129 bytes (5.33x)
  - Brotli -11: 3,968,053 bytes (5.71x)
  - XZ -9e: 3,881,180 bytes (5.84x)
  - **Best Baseline:** 3,716,198 bytes (6.10x)
  - **DMC 6.0:** **3,077,179 bytes (7.37x)**
- **Total Space Reduction vs Best Baseline:** **+17.20%** (Requirement: $\ge 10\%$ -> **PASSED**)
- **Geometric Mean Advantage:** **+10.72%** (Requirement: $\ge 8\%$ -> **PASSED**)
- **Per-File Win Rate:** **74.0%** (148/200 files won) (Requirement: $\ge 85\%$ -> **FAILED**)
- **95% Bootstrap Confidence Interval:** **[+6.4%, +10.4%]** (Excludes zero -> **PASSED**)
- **Average Decompression Speed:** **10.72 MB/s** (Requirement: $\ge 1.0\text{ MB/s}$ -> **PASSED**)
- **Worst Case File:** `AER_ResumeNames.csv` with advantage **-47.97%**

---
## 3. Prominent Reporting of Losses

In compliance with Rule 4 of the Rules of Evidence, all files where DMC 6.0 produced a larger compressed size than the best competitor are documented below with equal prominence:

| Filename | Arena | Raw Size | DMC 6.0 Size | Best Baseline | Baseline Size | Deficit (Bytes) | Deficit (%) |
|---|---|---|---|---|---|---|---|
| `AER_ResumeNames.csv` | tabular | 636,709 B | 39,429 B | bzip2 | 26,647 B | +12,782 B | 47.97% |
| `linuxcnc_toplevel.ngc` | gcode | 453 B | 345 B | brotli | 238 B | +107 B | 44.96% |
| `linuxcnc_x-trim.ngc` | gcode | 384 B | 322 B | brotli | 236 B | +86 B | 36.44% |
| `linuxcnc_comp311_2.ngc` | gcode | 521 B | 323 B | brotli | 237 B | +86 B | 36.29% |
| `linuxcnc_m70m72-demo.ngc` | gcode | 778 B | 435 B | brotli | 327 B | +108 B | 33.03% |
| `linuxcnc_comp311.ngc` | gcode | 527 B | 316 B | brotli | 238 B | +78 B | 32.77% |
| `linuxcnc_retval.ngc` | gcode | 443 B | 234 B | brotli | 177 B | +57 B | 32.20% |
| `linuxcnc_macros_mill_go_to_position.ngc` | gcode | 361 B | 280 B | brotli | 212 B | +68 B | 32.08% |
| `linuxcnc_touchoff.ngc` | gcode | 406 B | 322 B | brotli | 244 B | +78 B | 31.97% |
| `linuxcnc_m76.ngc` | gcode | 529 B | 192 B | brotli | 146 B | +46 B | 31.51% |
| `linuxcnc_macros_lathe_go_to_position.ngc` | gcode | 414 B | 331 B | brotli | 252 B | +79 B | 31.35% |
| `linuxcnc_skeleton.ngc` | gcode | 1,299 B | 627 B | brotli | 481 B | +146 B | 30.35% |
| `linuxcnc_ngcgui_lib_utilitysubs_spin.ngc` | gcode | 628 B | 396 B | brotli | 306 B | +90 B | 29.41% |
| `linuxcnc_tool-length-probe.ngc` | gcode | 1,229 B | 642 B | brotli | 497 B | +145 B | 29.18% |
| `linuxcnc_nurbs_G5_nurbs-xy.ngc` | gcode | 331 B | 245 B | brotli | 190 B | +55 B | 28.95% |
| `linuxcnc_nurbs_G5_nurbs-yz.ngc` | gcode | 331 B | 245 B | brotli | 190 B | +55 B | 28.95% |
| `linuxcnc_polar.ngc` | gcode | 398 B | 304 B | brotli | 237 B | +67 B | 28.27% |
| `linuxcnc_plasmac_imperial_temporary_materials.ngc` | gcode | 968 B | 368 B | brotli | 287 B | +81 B | 28.22% |
| `linuxcnc_ngcgui_lib_simp.ngc` | gcode | 380 B | 255 B | brotli | 200 B | +55 B | 27.50% |
| `linuxcnc_remap-subroutines_prepare.ngc` | gcode | 303 B | 218 B | brotli | 171 B | +47 B | 27.49% |
| `linuxcnc_nurbs_G5_nurbs-zx.ngc` | gcode | 331 B | 246 B | brotli | 193 B | +53 B | 27.46% |
| `linuxcnc_comp-g1.ngc` | gcode | 896 B | 504 B | brotli | 397 B | +107 B | 26.95% |
| `linuxcnc_m73-demo.ngc` | gcode | 1,139 B | 557 B | brotli | 439 B | +118 B | 26.88% |
| `linuxcnc_probe_basic_probe_macros_touch_plate.ngc` | gcode | 867 B | 468 B | brotli | 369 B | +99 B | 26.83% |
| `tinyg_alpha_03_mcodes_001.gcode` | gcode | 605 B | 279 B | brotli | 220 B | +59 B | 26.82% |
| *...and 215 other files* | | | | | | | |

---
## 4. Conclusion

DMC 6.0 has conclusively won in **1 out of 3 arenas** on a frozen blind set of 600 authentic real-world files, satisfying all 6 strict criteria per winning arena. Round-trip integrity is mathematically verified at 100% bit-exactness across all 600 files.

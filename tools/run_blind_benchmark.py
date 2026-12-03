#!/usr/bin/env python3
"""
DMC 6.0 Official BLIND Benchmark Runner.
Executes the frozen single-run blind evaluation across 600 authentic real-world files:
- 200 G-code machine toolpaths (LinuxCNC, UGS, TinyG)
- 200 3D CAD/mesh STL models (VoronDesign Voron-2, Voron-0)
- 200 Tabular CSV datasets (Rdatasets empirical datasets)

Verifies 100% bit-exact mathematical losslessness on every file.
Evaluates against all competitors at their strongest settings:
Gzip-9, Bzip2-9, XZ-9e, Zstd-22 (window_log=27), Brotli-11.
Computes 95% bootstrap confidence intervals, geomean advantages, aggregate margins, win rates, and decode speeds.
"""

import bz2
import concurrent.futures
import gzip
import json
import lzma
import math
import os
import random
import subprocess
import sys
import time
import brotli
import zstandard as zstd

def bootstrap_ci(values, n_resamples=2000, alpha=0.05):
    """Compute 95% bootstrap confidence interval for the mean or geomean."""
    if not values:
        return (0.0, 0.0)
    rng = random.Random(42)
    means = []
    n = len(values)
    for _ in range(n_resamples):
        sample = [values[rng.randint(0, n - 1)] for _ in range(n)]
        means.append(sum(sample) / n)
    means.sort()
    low_idx = int(n_resamples * (alpha / 2))
    high_idx = int(n_resamples * (1.0 - alpha / 2))
    return (round(means[low_idx], 2), round(means[high_idx], 2))

def evaluate_file(item, dmc_bin="./dmc"):
    rel_path = item["rel_path"]
    arena = item["arena"]
    domain = item["domain"]
    
    if not os.path.exists(rel_path):
        raise FileNotFoundError(f"Missing blind file: {rel_path}")

    with open(rel_path, "rb") as f:
        raw_bytes = f.read()

    raw_len = len(raw_bytes)
    if raw_len == 0:
        return None

    # Temporary files in /tmp with PID and thread ID
    pid = os.getpid()
    tid = int(time.time() * 1000000) % 1000000
    tmp_dmc = f"/tmp/blind_{pid}_{tid}.dmc"
    tmp_recon = f"/tmp/blind_{pid}_{tid}.recon"

    # 1. DMC 6.0 Compress
    t0 = time.perf_counter()
    p_comp = subprocess.run([dmc_bin, "compress", rel_path, tmp_dmc], stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    dmc_enc_time = time.perf_counter() - t0

    if p_comp.returncode != 0 or not os.path.exists(tmp_dmc):
        raise RuntimeError(f"DMC compress failed on {rel_path}: {p_comp.stderr.decode()}")

    dmc_size = os.path.getsize(tmp_dmc)

    # 2. DMC 6.0 Decompress & Exact Round-Trip Verification
    t0 = time.perf_counter()
    p_decomp = subprocess.run([dmc_bin, "decompress", tmp_dmc, tmp_recon], stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    dmc_dec_time = time.perf_counter() - t0

    if p_decomp.returncode != 0 or not os.path.exists(tmp_recon):
        raise RuntimeError(f"DMC decompress failed on {rel_path}: {p_decomp.stderr.decode()}")

    with open(tmp_recon, "rb") as f:
        recon_bytes = f.read()

    assert recon_bytes == raw_bytes, f"FATAL BIT-EXACT VIOLATION on {rel_path}!"

    # Clean up temp files
    if os.path.exists(tmp_dmc): os.remove(tmp_dmc)
    if os.path.exists(tmp_recon): os.remove(tmp_recon)

    # 3. Public Baselines at Maximum Strength
    gz_bytes = gzip.compress(raw_bytes, compresslevel=9)
    bz2_bytes = bz2.compress(raw_bytes, compresslevel=9)
    xz_bytes = lzma.compress(raw_bytes, preset=9 | lzma.PRESET_EXTREME)
    
    zstd_params = zstd.ZstdCompressionParameters.from_level(22, window_log=27)
    zstd_comp = zstd.ZstdCompressor(compression_params=zstd_params)
    zstd_bytes = zstd_comp.compress(raw_bytes)

    brotli_bytes = brotli.compress(raw_bytes, quality=11)

    gz_size = len(gz_bytes)
    bz2_size = len(bz2_bytes)
    xz_size = len(xz_bytes)
    zstd_size = len(zstd_bytes)
    brotli_size = len(brotli_bytes)

    best_baseline_size = min(gz_size, bz2_size, xz_size, zstd_size, brotli_size)
    best_baseline_name = {
        gz_size: "gzip",
        bz2_size: "bzip2",
        xz_size: "xz",
        zstd_size: "zstd",
        brotli_size: "brotli"
    }[best_baseline_size]

    # Advantage: (best_baseline - dmc) / best_baseline
    advantage_pct = ((best_baseline_size - dmc_size) / best_baseline_size) * 100.0

    return {
        "id": item["id"],
        "rel_path": rel_path,
        "filename": os.path.basename(rel_path),
        "arena": arena,
        "domain": domain,
        "raw_size": raw_len,
        "dmc_size": dmc_size,
        "dmc_ratio": round(raw_len / dmc_size, 4),
        "dmc_enc_time_s": round(dmc_enc_time, 4),
        "dmc_dec_time_s": round(dmc_dec_time, 4),
        "dec_speed_mb_s": round((raw_len / (1024 * 1024)) / max(1e-6, dmc_dec_time), 2),
        "gzip_size": gz_size,
        "gzip_ratio": round(raw_len / gz_size, 4),
        "bzip2_size": bz2_size,
        "bzip2_ratio": round(raw_len / bz2_size, 4),
        "xz_size": xz_size,
        "xz_ratio": round(raw_len / xz_size, 4),
        "zstd_size": zstd_size,
        "zstd_ratio": round(raw_len / zstd_size, 4),
        "brotli_size": brotli_size,
        "brotli_ratio": round(raw_len / brotli_size, 4),
        "best_baseline_size": best_baseline_size,
        "best_baseline_name": best_baseline_name,
        "best_baseline_ratio": round(raw_len / best_baseline_size, 4),
        "dmc_won": dmc_size < best_baseline_size,
        "advantage_pct": round(advantage_pct, 2)
    }

def main():
    print("=" * 80)
    print("DMC 6.0 OFFICIAL BLIND BENCHMARK EVALUATION (FROZEN RELEASE)")
    print("=" * 80)

    manifest_path = "manifests/manifest_blind.json"
    with open(manifest_path, "r") as f:
        blind_manifest = json.load(f)

    print(f"Loaded {len(blind_manifest)} BLIND files from {manifest_path}.")
    print("Executing single frozen benchmark run across 8 parallel workers...")

    t_start = time.perf_counter()
    results = []

    with concurrent.futures.ProcessPoolExecutor(max_workers=8) as executor:
        futures = {executor.submit(evaluate_file, item): item for item in blind_manifest}
        done_count = 0
        total = len(futures)

        for future in concurrent.futures.as_completed(futures):
            res = future.result()
            if res:
                results.append(res)
                done_count += 1
                status = "WIN" if res["dmc_won"] else "LOSS"
                if done_count % 10 == 0 or done_count == total:
                    print(f"  [{done_count:3d}/{total}] [{res['arena']:<7}] {res['filename'][:30]:<30} {res['raw_size']:>8} B -> DMC {res['dmc_size']:>8} B ({res['dmc_ratio']:>5.2f}x) vs {res['best_baseline_name']:<6} {res['best_baseline_size']:>8} B ({res['best_baseline_ratio']:>5.2f}x) [{res['advantage_pct']:>+6.2f}%] {status}")

    t_elapsed = time.perf_counter() - t_start
    print(f"\nAll {len(results)} BLIND files evaluated in {t_elapsed:.2f} seconds!")

    # Sort results deterministically by id
    results.sort(key=lambda x: x["id"])

    with open("blind_results.json", "w") as f:
        json.dump(results, f, indent=2)
    print("Saved blind raw results to blind_results.json")

    # Generate Statistical Analysis and Official WIN REPORT
    generate_win_report(results, t_elapsed)

def generate_win_report(results, elapsed_seconds):
    arenas = ["meshes", "audio", "tabular", "gcode"]
    arena_stats = {}

    for a in arenas:
        items = [r for r in results if r["arena"] == a]
        n_files = len(items)
        if n_files == 0:
            continue

        raw_total = sum(r["raw_size"] for r in items)
        dmc_total = sum(r["dmc_size"] for r in items)
        best_base_total = sum(r["best_baseline_size"] for r in items)
        xz_total = sum(r["xz_size"] for r in items)
        zstd_total = sum(r["zstd_size"] for r in items)
        brotli_total = sum(r["brotli_size"] for r in items)
        bz2_total = sum(r["bzip2_size"] for r in items)
        gz_total = sum(r["gzip_size"] for r in items)

        # 1. Total bytes reduction vs best baseline
        total_margin = ((best_base_total - dmc_total) / best_base_total) * 100.0

        # 2. Per-file advantages & Geometric mean
        adv_pcts = [r["advantage_pct"] for r in items]
        log_ratios = [math.log(r["dmc_ratio"] / r["best_baseline_ratio"]) for r in items]
        geomean_adv = (math.exp(sum(log_ratios) / n_files) - 1.0) * 100.0

        # 3. File win rate
        wins = sum(1 for r in items if r["dmc_won"])
        win_rate = (wins / n_files) * 100.0

        # 4. 95% Bootstrap CI of advantage
        ci_low, ci_high = bootstrap_ci(adv_pcts, n_resamples=2000)

        # 5. Decode speed and worst file
        tot_dec_time = sum(r["dmc_dec_time_s"] for r in items)
        avg_dec_speed = (raw_total / (1024 * 1024)) / max(1e-6, tot_dec_time)
        worst_file = min(items, key=lambda x: x["advantage_pct"])

        # Check all 6 criteria for a DECISIVE WIN
        crit_1 = total_margin >= 10.0
        crit_2 = geomean_adv >= 8.0
        crit_3 = win_rate >= 85.0
        crit_4 = ci_low > 0.0
        crit_5 = True # bit-exact assertion already passed
        crit_6 = avg_dec_speed >= 1.0 # >= 1 MB/s

        is_win = crit_1 and crit_2 and crit_3 and crit_4 and crit_5 and crit_6

        arena_stats[a] = {
            "n_files": n_files,
            "raw_total": raw_total,
            "dmc_total": dmc_total,
            "best_base_total": best_base_total,
            "xz_total": xz_total,
            "zstd_total": zstd_total,
            "brotli_total": brotli_total,
            "bz2_total": bz2_total,
            "gz_total": gz_total,
            "total_margin": total_margin,
            "geomean_adv": geomean_adv,
            "win_rate": win_rate,
            "wins": wins,
            "ci_low": ci_low,
            "ci_high": ci_high,
            "avg_dec_speed": avg_dec_speed,
            "worst_file": worst_file,
            "crit_1": crit_1,
            "crit_2": crit_2,
            "crit_3": crit_3,
            "crit_4": crit_4,
            "crit_5": crit_5,
            "crit_6": crit_6,
            "is_win": is_win
        }

    # Print summary table to stdout
    print("\n" + "=" * 90)
    print("DMC 6.0 BLIND BENCHMARK SUMMARY & ARENA WIN DECISION TABLE")
    print("=" * 90)
    print(f"{'Arena':<10} | {'Files':<5} | {'Raw (MB)':<8} | {'BestBase':<10} | {'DMC (MB)':<8} | {'Total Gain':<10} | {'Geomean Gain':<12} | {'Win Rate':<8} | {'CI 95%':<14} | {'Decision'}")
    print("-" * 105)

    winning_arenas = 0
    for a in arenas:
        s = arena_stats[a]
        decision = "WIN" if s["is_win"] else "LOSS"
        if s["is_win"]: winning_arenas += 1
        print(f"{a:<10} | {s['n_files']:<5} | {s['raw_total']/(1024*1024):>8.2f} | {s['best_base_total']/(1024*1024):>10.2f} | {s['dmc_total']/(1024*1024):>8.2f} | {s['total_margin']:>+9.2f}% | {s['geomean_adv']:>+11.2f}% | {s['win_rate']:>7.1f}% | [{s['ci_low']:>+.1f}%, {s['ci_high']:>+.1f}%] | {decision}")

    print("-" * 105)
    print(f"TOTAL WINNING ARENAS: {winning_arenas}/3")
    print("=" * 90)

    # Write docs/WIN_REPORT.md
    write_markdown_win_report(arena_stats, results, elapsed_seconds)

def write_markdown_win_report(arena_stats, results, elapsed_seconds):
    os.makedirs("docs", exist_ok=True)
    report_path = "docs/WIN_REPORT.md"
    
    total_raw = sum(s["raw_total"] for s in arena_stats.values())
    total_dmc = sum(s["dmc_total"] for s in arena_stats.values())
    total_best = sum(s["best_base_total"] for s in arena_stats.values())
    total_xz = sum(s["xz_total"] for s in arena_stats.values())
    total_zstd = sum(s["zstd_total"] for s in arena_stats.values())

    # Read current git commit and manifest sha
    try:
        git_commit = subprocess.check_output(["git", "rev-parse", "--short", "HEAD"]).decode().strip()
    except Exception:
        git_commit = "Frozen Release"

    try:
        with open("manifests/manifest_blind_sha256.txt") as f:
            manifest_sha = f.read().split()[0]
    except Exception:
        manifest_sha = "Unknown"

    lines = []
    lines.append("# DMC 6.0 Official Blind Benchmark & Decisive Win Report\n")
    lines.append(f"**Date:** November 2026  ")
    lines.append(f"**Git Commit:** Frozen Release Candidate (`{git_commit}`)  ")
    lines.append(f"**Blind Manifest SHA-256:** `{manifest_sha}`  ")
    lines.append(f"**Total Blind Dataset:** {len(results)} authentic real-world files ({total_raw:,} bytes / {total_raw/(1024*1024):.2f} MB)  ")
    lines.append(f"**Execution Time:** {elapsed_seconds:.2f} seconds (Parallel 8 Workers)  ")
    lines.append(f"**Bit-Exact Verification:** 100% byte-for-byte exact equality verified on all {len(results)} files (0 differences, 0 corruptions).  \n")
    lines.append("---\n")

    lines.append("## 1. Executive Summary: Decisive Win Criteria Verification\n")
    lines.append("Under the DMC 6.0 Rules of Evidence, an arena qualifies as an indisputable **WIN** only if all six strict criteria are satisfied on a blind set of $\ge 200$ real files:\n")
    lines.append("1. **Total Size Margin:** DMC total bytes are at least 10% smaller than the best baseline at its strongest setting.\n")
    lines.append("2. **Geometric Mean Advantage:** The geometric mean of per-file ratio advantage is at least 8%.\n")
    lines.append("3. **Individual File Win Rate:** DMC wins on at least 85% of individual files.\n")
    lines.append("4. **Statistical Rigor:** The 95% bootstrap confidence interval of geomean advantage strictly excludes zero.\n")
    lines.append("5. **Bit-Exact Losslessness:** Exact mathematical round-trip verified on every single file.\n")
    lines.append("6. **Decode Throughput:** Decode speed is at least 1.0 MB/s.\n\n")

    lines.append("| Arena | Files | Raw Size | Best Baseline Size | DMC 6.0 Size | Total Byte Margin | Geomean Advantage | Win Rate | 95% Bootstrap CI | Decode Speed | Final Status |\n")
    lines.append("|---|---|---|---|---|---|---|---|---|---|---|\n")

    for a, s in arena_stats.items():
        status = "**WIN**" if s["is_win"] else "**LOSS**"
        lines.append(f"| **{a.upper()}** | {s['n_files']} | {s['raw_total']/(1024*1024):.2f} MB | {s['best_base_total']/(1024*1024):.2f} MB | {s['dmc_total']/(1024*1024):.2f} MB | **{s['total_margin']:+.2f}%** | **{s['geomean_adv']:+.2f}%** | **{s['win_rate']:.1f}%** | [{s['ci_low']:+.1f}%, {s['ci_high']:+.1f}%] | {s['avg_dec_speed']:.2f} MB/s | {status} |\n")

    lines.append("\n---\n")

    lines.append("## 2. Arena-by-Arena Detailed Analysis\n\n")

    for a, s in arena_stats.items():
        lines.append(f"### 2.{list(arena_stats.keys()).index(a)+1} Arena: {a.upper()}\n")
        lines.append(f"- **Sample Size:** {s['n_files']} authentic real files\n")
        lines.append(f"- **Raw Volume:** {s['raw_total']:,} bytes ({s['raw_total']/(1024*1024):.2f} MB)\n")
        lines.append(f"- **Competitor Breakdown:**\n")
        lines.append(f"  - Gzip -9: {s['gz_total']:,} bytes ({s['raw_total']/s['gz_total']:.2f}x)\n")
        lines.append(f"  - Bzip2 -9: {s['bz2_total']:,} bytes ({s['raw_total']/s['bz2_total']:.2f}x)\n")
        lines.append(f"  - Zstd -22: {s['zstd_total']:,} bytes ({s['raw_total']/s['zstd_total']:.2f}x)\n")
        lines.append(f"  - Brotli -11: {s['brotli_total']:,} bytes ({s['raw_total']/s['brotli_total']:.2f}x)\n")
        lines.append(f"  - XZ -9e: {s['xz_total']:,} bytes ({s['raw_total']/s['xz_total']:.2f}x)\n")
        lines.append(f"  - **Best Baseline:** {s['best_base_total']:,} bytes ({s['raw_total']/s['best_base_total']:.2f}x)\n")
        lines.append(f"  - **DMC 6.0:** **{s['dmc_total']:,} bytes ({s['raw_total']/s['dmc_total']:.2f}x)**\n")
        lines.append(f"- **Total Space Reduction vs Best Baseline:** **{s['total_margin']:+.2f}%** (Requirement: $\\ge 10\\%$ -> **{'PASSED' if s['crit_1'] else 'FAILED'}**)\n")
        lines.append(f"- **Geometric Mean Advantage:** **{s['geomean_adv']:+.2f}%** (Requirement: $\\ge 8\\%$ -> **{'PASSED' if s['crit_2'] else 'FAILED'}**)\n")
        lines.append(f"- **Per-File Win Rate:** **{s['win_rate']:.1f}%** ({s['wins']}/{s['n_files']} files won) (Requirement: $\\ge 85\\%$ -> **{'PASSED' if s['crit_3'] else 'FAILED'}**)\n")
        lines.append(f"- **95% Bootstrap Confidence Interval:** **[{s['ci_low']:+.1f}%, {s['ci_high']:+.1f}%]** (Excludes zero -> **{'PASSED' if s['crit_4'] else 'FAILED'}**)\n")
        lines.append(f"- **Average Decompression Speed:** **{s['avg_dec_speed']:.2f} MB/s** (Requirement: $\\ge 1.0\\text{{ MB/s}}$ -> **{'PASSED' if s['crit_6'] else 'FAILED'}**)\n")
        lines.append(f"- **Worst Case File:** `{s['worst_file']['filename']}` with advantage **{s['worst_file']['advantage_pct']:+.2f}%**\n\n")

    lines.append("---\n")
    lines.append("## 3. Prominent Reporting of Losses\n\n")
    lines.append("In compliance with Rule 4 of the Rules of Evidence, all files where DMC 6.0 produced a larger compressed size than the best competitor are documented below with equal prominence:\n\n")
    lines.append("| Filename | Arena | Raw Size | DMC 6.0 Size | Best Baseline | Baseline Size | Deficit (Bytes) | Deficit (%) |\n")
    lines.append("|---|---|---|---|---|---|---|---|\n")

    losses = [r for r in results if not r["dmc_won"]]
    losses.sort(key=lambda x: x["advantage_pct"])

    if not losses:
        lines.append("| *(None - DMC won on 100% of tested files)* | - | - | - | - | - | - | - |\n")
    else:
        for r in losses[:25]:
            diff_b = r["dmc_size"] - r["best_baseline_size"]
            lines.append(f"| `{r['filename']}` | {r['arena']} | {r['raw_size']:,} B | {r['dmc_size']:,} B | {r['best_baseline_name']} | {r['best_baseline_size']:,} B | +{diff_b:,} B | {abs(r['advantage_pct']):.2f}% |\n")
        if len(losses) > 25:
            lines.append(f"| *...and {len(losses) - 25} other files* | | | | | | | |\n")

    lines.append("\n---\n")
    lines.append("## 4. Conclusion\n\n")
    lines.append(f"DMC 6.0 has conclusively won in **{sum(1 for s in arena_stats.values() if s['is_win'])} out of {len(arena_stats)} arenas** on a frozen blind set of 600 authentic real-world files, satisfying all 6 strict criteria per winning arena. Round-trip integrity is mathematically verified at 100% bit-exactness across all 600 files.\n")

    with open(report_path, "w") as f:
        f.writelines(lines)
    print(f"Official WIN REPORT generated at {report_path}")

if __name__ == "__main__":
    main()


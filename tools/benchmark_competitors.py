#!/usr/bin/env python3
"""
Comprehensive Multi-Domain Competitor Benchmark Harness for DMC 4.0.
Compares DMC against Zstandard (level 19), Brotli (level 11), XZ (level 9), and Gzip (level 9)
across the 100-mesh suite and the 100-G-code suite with 100% exact byte verification.
"""

import os
import sys
import glob
import time
import json
import zstandard as zstd
import brotli
import lzma
import gzip
import subprocess
import numpy as np

def run_cmd(args):
    res = subprocess.run(args, capture_output=True)
    if res.returncode != 0:
        raise RuntimeError(f"Command failed ({res.returncode}): {' '.join(args)}\n{res.stderr.decode()}")
    return res.stdout

def benchmark_suite(domain_name, files, dmc_bin="./dmc"):
    print(f"\n{'='*90}")
    print(f"BENCHMARKING DOMAIN: {domain_name.upper()} ({len(files)} files)")
    print(f"{'='*90}")

    cctx_zstd = zstd.ZstdCompressor(level=19)
    dctx_zstd = zstd.ZstdDecompressor()

    results = {
        "raw": [],
        "dmc": [],
        "zstd19": [],
        "brotli11": [],
        "xz9": [],
        "gzip9": [],
        "dmc_enc_time": [],
        "dmc_dec_time": [],
    }

    tmp_dmc = f"/tmp/test_comp_{os.getpid()}.dmc"
    tmp_out = f"/tmp/test_comp_{os.getpid()}.bin"

    for idx, fpath in enumerate(files):
        fname = os.path.basename(fpath)
        with open(fpath, "rb") as f:
            raw_data = f.read()
        raw_size = len(raw_data)
        results["raw"].append(raw_size)

        # 1. Zstandard-19
        t0 = time.perf_counter()
        c_zstd = cctx_zstd.compress(raw_data)
        t_zstd_enc = time.perf_counter() - t0
        dec_zstd = dctx_zstd.decompress(c_zstd)
        assert dec_zstd == raw_data, f"Zstd decompression mismatch on {fname}"
        results["zstd19"].append(len(c_zstd))

        # 2. Brotli-11
        t0 = time.perf_counter()
        c_brotli = brotli.compress(raw_data, quality=11)
        t_brotli_enc = time.perf_counter() - t0
        dec_brotli = brotli.decompress(c_brotli)
        assert dec_brotli == raw_data, f"Brotli decompression mismatch on {fname}"
        results["brotli11"].append(len(c_brotli))

        # 3. XZ-9
        t0 = time.perf_counter()
        c_xz = lzma.compress(raw_data, preset=9)
        t_xz_enc = time.perf_counter() - t0
        dec_xz = lzma.decompress(c_xz)
        assert dec_xz == raw_data, f"XZ decompression mismatch on {fname}"
        results["xz9"].append(len(c_xz))

        # 4. Gzip-9
        c_gzip = gzip.compress(raw_data, compresslevel=9)
        dec_gzip = gzip.decompress(c_gzip)
        assert dec_gzip == raw_data, f"Gzip decompression mismatch on {fname}"
        results["gzip9"].append(len(c_gzip))

        # 5. DMC 4.0
        t0 = time.perf_counter()
        subprocess.run([dmc_bin, "compress", fpath, tmp_dmc], check=True, stdout=subprocess.DEVNULL)
        t_dmc_enc = time.perf_counter() - t0
        dmc_size = os.path.getsize(tmp_dmc)
        results["dmc"].append(dmc_size)
        results["dmc_enc_time"].append(t_dmc_enc)

        t0 = time.perf_counter()
        subprocess.run([dmc_bin, "decompress", tmp_dmc, tmp_out], check=True, stdout=subprocess.DEVNULL)
        t_dmc_dec = time.perf_counter() - t0
        results["dmc_dec_time"].append(t_dmc_dec)

        with open(tmp_out, "rb") as f:
            recon_data = f.read()
        assert recon_data == raw_data, f"DMC byte mismatch on {fname}! len_orig={len(raw_data)}, len_recon={len(recon_data)}"

        if (idx + 1) % 25 == 0 or idx == len(files) - 1:
            print(f"  Processed {idx + 1:3d}/{len(files)} files... (Latest: {fname}: Raw={raw_size}B -> DMC={dmc_size}B [ratio={raw_size/dmc_size:.2f}x])")

    if os.path.exists(tmp_dmc): os.remove(tmp_dmc)
    if os.path.exists(tmp_out): os.remove(tmp_out)

    tot_raw = sum(results["raw"])
    tot_dmc = sum(results["dmc"])
    tot_zstd = sum(results["zstd19"])
    tot_brotli = sum(results["brotli11"])
    tot_xz = sum(results["xz9"])
    tot_gzip = sum(results["gzip9"])

    dmc_ratios = np.array(results["raw"]) / np.array(results["dmc"])
    zstd_savings = (tot_zstd - tot_dmc) / tot_zstd * 100.0

    print(f"\n--- {domain_name.upper()} AGGREGATE SUMMARY ---")
    print(f"Total Raw Bytes:      {tot_raw:,} bytes")
    print(f"DMC 4.0 Compressed:   {tot_dmc:,} bytes  (Ratio: {tot_raw/tot_dmc:.2f}x, Space Saved: {(1-tot_dmc/tot_raw)*100:.2f}%)")
    print(f"Zstandard-19:         {tot_zstd:,} bytes  (Ratio: {tot_raw/tot_zstd:.2f}x)")
    print(f"Brotli-11:            {tot_brotli:,} bytes  (Ratio: {tot_raw/tot_brotli:.2f}x)")
    print(f"XZ-9:                 {tot_xz:,} bytes  (Ratio: {tot_raw/tot_xz:.2f}x)")
    print(f"Gzip-9:               {tot_gzip:,} bytes  (Ratio: {tot_raw/tot_gzip:.2f}x)")
    print(f"DMC Advantage vs Zstd-19:   {'+' if zstd_savings > 0 else ''}{zstd_savings:.2f}% smaller")
    print(f"DMC Mean Ratio:       {np.mean(dmc_ratios):.2f}x (Median: {np.median(dmc_ratios):.2f}x, Max: {np.max(dmc_ratios):.2f}x)")
    print(f"Total DMC Enc Time:   {sum(results['dmc_enc_time']):.2f}s ({tot_raw / (sum(results['dmc_enc_time']) * 1024 * 1024):.2f} MB/s)")
    print(f"Total DMC Dec Time:   {sum(results['dmc_dec_time']):.2f}s ({tot_raw / (sum(results['dmc_dec_time']) * 1024 * 1024):.2f} MB/s)")

    return {
        "domain": domain_name,
        "count": len(files),
        "total_raw": tot_raw,
        "total_dmc": tot_dmc,
        "total_zstd19": tot_zstd,
        "total_brotli11": tot_brotli,
        "total_xz9": tot_xz,
        "total_gzip9": tot_gzip,
        "ratio_dmc": tot_raw / tot_dmc,
        "ratio_zstd19": tot_raw / tot_zstd,
        "ratio_brotli11": tot_raw / tot_brotli,
        "ratio_xz9": tot_raw / tot_xz,
        "ratio_gzip9": tot_raw / tot_gzip,
        "dmc_vs_zstd19_pct": zstd_savings,
        "dmc_mean_ratio": float(np.mean(dmc_ratios)),
        "dmc_median_ratio": float(np.median(dmc_ratios)),
        "dmc_max_ratio": float(np.max(dmc_ratios)),
        "enc_speed_mb_s": tot_raw / (sum(results["dmc_enc_time"]) * 1024 * 1024),
        "dec_speed_mb_s": tot_raw / (sum(results["dmc_dec_time"]) * 1024 * 1024),
    }

def main():
    mesh_files = sorted(glob.glob("official_datasets/meshes/*.*"))
    gcode_files = sorted(glob.glob("official_datasets/gcode/*.gcode"))

    out_data = {}
    if mesh_files:
        out_data["mesh"] = benchmark_suite("3D Meshes (STL & PLY)", mesh_files)
    if gcode_files:
        out_data["gcode"] = benchmark_suite("G-code Toolpaths", gcode_files)

    with open("competitor_benchmark_results.json", "w") as f:
        json.dump(out_data, f, indent=2)
    print("\nBenchmark results saved to competitor_benchmark_results.json")

if __name__ == "__main__":
    main()


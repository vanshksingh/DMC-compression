#!/usr/bin/env python3
"""
Official Kodak Lossless True Color Image Benchmark Harness.
Evaluates DMC 3.0 vs PNG (libpng Level 9) vs WebP Lossless (VP8L Method 6)
on the canonical 24-image Kodak Lossless True Color Image Suite.
"""

import os
import glob
import time
import subprocess
import tempfile
import io
import json
import numpy as np
from PIL import Image

KODAK_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "official_datasets", "kodak"))
DMC_BIN = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "dmc"))

def run_kodak_benchmark():
    images = sorted(glob.glob(os.path.join(KODAK_DIR, "kodim*.png")))
    if len(images) != 24:
        print(f"Expected 24 Kodak images, found {len(images)} in {KODAK_DIR}")
        return

    print("=" * 120)
    print("OFFICIAL KODAK LOSSLESS TRUE COLOR IMAGE SUITE BENCHMARK (24 IMAGES)")
    print("=" * 120)
    print(f"{'Image':<12} | {'Raw Bytes':>9} | {'PNG (B)':>8} | {'WebP (B)':>8} | {'DMC 3.0 (B)':>11} | {'DMC Ratio':>9} | {'vs PNG':>7} | {'Exact'}")
    print("-" * 120)

    tot_raw = 0
    tot_png = 0
    tot_webp = 0
    tot_dmc = 0
    tot_enc_time = 0.0
    tot_dec_time = 0.0

    results = []

    for path in images:
        name = os.path.basename(path)
        img = Image.open(path)
        w, h = img.size
        ch = len(img.getbands())
        raw_size = w * h * ch
        png_size = os.path.getsize(path)

        # WebP Lossless
        buf = io.BytesIO()
        t_webp0 = time.perf_counter()
        img.save(buf, format='WEBP', lossless=True, quality=100, method=6)
        webp_size = buf.tell()
        webp_time = (time.perf_counter() - t_webp0) * 1000.0

        # DMC 3.0
        with tempfile.NamedTemporaryFile(suffix='.dmc', delete=False) as tmp_dmc, \
             tempfile.NamedTemporaryFile(suffix='.png', delete=False) as tmp_recon:
            tmp_dmc_path = tmp_dmc.name
            tmp_recon_path = tmp_recon.name

        try:
            t0 = time.perf_counter()
            subprocess.run([DMC_BIN, 'compress', path, tmp_dmc_path], check=True, stdout=subprocess.DEVNULL)
            enc_ms = (time.perf_counter() - t0) * 1000.0
            dmc_size = os.path.getsize(tmp_dmc_path)

            t1 = time.perf_counter()
            subprocess.run([DMC_BIN, 'decompress', tmp_dmc_path, tmp_recon_path], check=True, stdout=subprocess.DEVNULL)
            dec_ms = (time.perf_counter() - t1) * 1000.0

            recon_img = Image.open(tmp_recon_path)
            orig_arr = np.array(img)
            recon_arr = np.array(recon_img)
            exact_match = np.array_equal(orig_arr, recon_arr)
            match_str = "YES" if exact_match else "FAIL"

        finally:
            if os.path.exists(tmp_dmc_path): os.remove(tmp_dmc_path)
            if os.path.exists(tmp_recon_path): os.remove(tmp_recon_path)

        dmc_ratio = raw_size / dmc_size
        vs_png = ((png_size - dmc_size) / png_size) * 100.0

        tot_raw += raw_size
        tot_png += png_size
        tot_webp += webp_size
        tot_dmc += dmc_size
        tot_enc_time += enc_ms
        tot_dec_time += dec_ms

        results.append({
            "name": name,
            "raw_size": raw_size,
            "png_size": png_size,
            "webp_size": webp_size,
            "dmc_size": dmc_size,
            "dmc_ratio": dmc_ratio,
            "gain_vs_png": vs_png,
            "exact": exact_match,
            "enc_ms": enc_ms,
            "dec_ms": dec_ms,
        })

        print(f"{name:<12} | {raw_size:>9,d} | {png_size:>8,d} | {webp_size:>8,d} | {dmc_size:>11,d} | {dmc_ratio:>8.2f}x | {vs_png:>6.1f}% | {match_str}")

    print("-" * 120)
    overall_ratio = tot_raw / tot_dmc
    overall_vs_png = ((tot_png - tot_dmc) / tot_png) * 100.0
    overall_vs_webp = ((tot_webp - tot_dmc) / tot_webp) * 100.0
    all_exact = all(r["exact"] for r in results)

    print(f"{'TOTAL (24)':<12} | {tot_raw:>9,d} | {tot_png:>8,d} | {tot_webp:>8,d} | {tot_dmc:>11,d} | {overall_ratio:>8.2f}x | {overall_vs_png:>6.1f}% | {'ALL MATCH' if all_exact else 'FAIL'}")
    print("=" * 120)
    print(f"DMC 3.0 Aggregate Compression Ratio: {overall_ratio:.2f}x ({(1.0 - tot_dmc/tot_raw)*100:.2f}% space reduction)")
    print(f"PNG Aggregate Compression Ratio:     {tot_raw/tot_png:.2f}x ({(1.0 - tot_png/tot_raw)*100:.2f}% space reduction)")
    print(f"WebP Aggregate Compression Ratio:    {tot_raw/tot_webp:.2f}x ({(1.0 - tot_webp/tot_raw)*100:.2f}% space reduction)")
    print(f"DMC 3.0 Performance vs PNG:          {'+' if overall_vs_png >= 0 else ''}{overall_vs_png:.2f}%")
    print(f"Average Decoding Latency:            {tot_dec_time / 24.0:.2f} ms per image")
    print("=" * 120)

    # Save to json
    out_json = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "docs", "kodak_benchmark_results.json"))
    with open(out_json, "w") as f:
        json.dump({
            "aggregate": {
                "raw_size": tot_raw,
                "png_size": tot_png,
                "webp_size": tot_webp,
                "dmc_size": tot_dmc,
                "dmc_ratio": overall_ratio,
                "gain_vs_png": overall_vs_png,
                "all_exact": all_exact,
                "total_enc_time_ms": tot_enc_time,
                "total_dec_time_ms": tot_dec_time,
            },
            "per_image": results
        }, f, indent=2)
    print(f"\n[+] Official Kodak benchmark results written to {out_json}")

if __name__ == '__main__':
    run_kodak_benchmark()


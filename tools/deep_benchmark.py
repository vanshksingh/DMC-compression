#!/usr/bin/env python3
"""
Deep Benchmarking and Scientific Validation Harness for DMC vs Established Codecs.
Compares:
- DMC (Dynamic Multidimensional Compression)
- PNG (libpng / DEFLATE Level 9)
- WebP Lossless (VP8L method 6)

Measures:
- Original size
- Compressed size
- Compression ratio
- Percentage space saved
- Encoding time
- Decoding time
- Exact byte equality verification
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

DATASET_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "dataset"))
DMC_BIN = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "dmc"))

def benchmark_all():
    image_paths = sorted(glob.glob(os.path.join(DATASET_DIR, "*.png")))
    if not image_paths:
        print(f"No PNG images found in {DATASET_DIR}")
        return

    results = []

    print("=" * 115)
    print("DMC SCIENTIFIC BENCHMARK & VALIDATION REPORT")
    print("=" * 115)
    print(f"{'Image Name':<28} | {'Raw Bytes':>9} | {'PNG (B)':>8} | {'WebP (B)':>8} | {'DMC (B)':>8} | {'DMC Ratio':>9} | {'vs PNG':>7} | {'Exact'}")
    print("-" * 115)

    tot_raw = 0
    tot_png = 0
    tot_webp = 0
    tot_dmc = 0
    tot_dmc_enc_time = 0.0
    tot_dmc_dec_time = 0.0

    for path in image_paths:
        name = os.path.basename(path)
        img = Image.open(path)
        w, h = img.size
        ch = len(img.getbands())
        raw_size = w * h * ch
        png_size = os.path.getsize(path)

        # WebP Lossless benchmark
        t_webp0 = time.perf_counter()
        buf = io.BytesIO()
        img.save(buf, format='WEBP', lossless=True, quality=100, method=6)
        webp_size = buf.tell()
        webp_enc_time = (time.perf_counter() - t_webp0) * 1000.0

        # DMC benchmark
        with tempfile.NamedTemporaryFile(suffix='.dmc', delete=False) as tmp_dmc, \
             tempfile.NamedTemporaryFile(suffix='.png', delete=False) as tmp_recon:
            tmp_dmc_path = tmp_dmc.name
            tmp_recon_path = tmp_recon.name

        try:
            # Measure DMC encode time
            t_dmc0 = time.perf_counter()
            subprocess.run([DMC_BIN, 'compress', path, tmp_dmc_path], check=True, stdout=subprocess.DEVNULL)
            dmc_enc_time = (time.perf_counter() - t_dmc0) * 1000.0
            dmc_size = os.path.getsize(tmp_dmc_path)

            # Measure DMC decode time
            t_dec0 = time.perf_counter()
            subprocess.run([DMC_BIN, 'decompress', tmp_dmc_path, tmp_recon_path], check=True, stdout=subprocess.DEVNULL)
            dmc_dec_time = (time.perf_counter() - t_dec0) * 1000.0

            # Verify bit-exact reconstruction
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
        tot_dmc_enc_time += dmc_enc_time
        tot_dmc_dec_time += dmc_dec_time

        results.append({
            "name": name,
            "raw_size": raw_size,
            "png_size": png_size,
            "webp_size": webp_size,
            "dmc_size": dmc_size,
            "dmc_ratio": dmc_ratio,
            "gain_vs_png": vs_png,
            "exact": exact_match,
            "enc_ms": dmc_enc_time,
            "dec_ms": dmc_dec_time,
        })

        print(f"{name:<28} | {raw_size:>9,d} | {png_size:>8,d} | {webp_size:>8,d} | {dmc_size:>8,d} | {dmc_ratio:>8.2f}x | {vs_png:>6.1f}% | {match_str}")

    print("-" * 115)
    overall_ratio = tot_raw / tot_dmc
    overall_vs_png = ((tot_png - tot_dmc) / tot_png) * 100.0
    overall_vs_webp = ((tot_webp - tot_dmc) / tot_webp) * 100.0
    all_exact = all(r["exact"] for r in results)

    print(f"{'TOTAL / AGGREGATE':<28} | {tot_raw:>9,d} | {tot_png:>8,d} | {tot_webp:>8,d} | {tot_dmc:>8,d} | {overall_ratio:>8.2f}x | {overall_vs_png:>6.1f}% | {'ALL MATCH' if all_exact else 'FAIL'}")
    print("=" * 115)
    print(f"DMC Aggregate Compression Ratio: {overall_ratio:.2f}x ({(1.0 - tot_dmc/tot_raw)*100:.2f}% space reduction)")
    print(f"PNG Aggregate Compression Ratio: {tot_raw/tot_png:.2f}x ({(1.0 - tot_png/tot_raw)*100:.2f}% space reduction)")
    print(f"WebP Aggregate Compression Ratio: {tot_raw/tot_webp:.2f}x ({(1.0 - tot_webp/tot_raw)*100:.2f}% space reduction)")
    print(f"DMC Performance vs PNG:           {'+' if overall_vs_png >= 0 else ''}{overall_vs_png:.2f}% smaller")
    print(f"Total DMC Encoding Time:          {tot_dmc_enc_time:.1f} ms")
    print(f"Total DMC Decoding Time:          {tot_dmc_dec_time:.1f} ms")
    print("=" * 115)

    # Save benchmark json
    report_path = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "docs", "benchmark_results.json"))
    os.makedirs(os.path.dirname(report_path), exist_ok=True)
    with open(report_path, "w") as f:
        json.dump({
            "aggregate": {
                "raw_size": tot_raw,
                "png_size": tot_png,
                "webp_size": tot_webp,
                "dmc_size": tot_dmc,
                "dmc_ratio": overall_ratio,
                "gain_vs_png": overall_vs_png,
                "all_exact": all_exact,
                "total_enc_time_ms": tot_dmc_enc_time,
                "total_dec_time_ms": tot_dmc_dec_time,
            },
            "per_image": results
        }, f, indent=2)
    print(f"\n[+] Detailed benchmark metrics saved to {report_path}")

if __name__ == '__main__':
    benchmark_all()


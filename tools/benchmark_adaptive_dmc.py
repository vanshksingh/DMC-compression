#!/usr/bin/env python3
"""
Comprehensive Benchmark of DMC Adaptive Multi-Mode Codec Pipeline.
Evaluates:
- Mode 1: Global Multidimensional Palette Indexing (when unique colors <= 256)
- Mode 2: Adaptive 2D Spatial-Spectral Predictor (testing RGB vs YCoCg-R, MED, Paeth, Avg, Up, Left)
- Multi-strategy entropy coder (Z_FILTERED / Z_DEFAULT)
"""

import os
import glob
import zlib
import numpy as np
from PIL import Image

DATASET_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "dataset"))

def rct_ycocg_r(rgb):
    r = rgb[:, :, 0].astype(np.int32)
    g = rgb[:, :, 1].astype(np.int32)
    b = rgb[:, :, 2].astype(np.int32)
    co = r - b
    t = b + (co >> 1)
    cg = g - t
    y = t + (cg >> 1)
    return y, co, cg

def compress_dmc_candidate(arr):
    h, w = arr.shape[:2]
    ch = arr.shape[2] if arr.ndim == 3 else 1
    
    # 1. Check Global Palette Mode
    pixels = arr.reshape(-1, ch)
    unique_colors, inverse = np.unique(pixels, axis=0, return_inverse=True)
    k = len(unique_colors)
    
    best_size = 10**12
    best_candidate = None
    
    if k <= 256:
        index_map = inverse.reshape(h, w)
        filtered = bytearray()
        for y in range(h):
            best_mode = 0
            best_line = None
            min_sum = 10**12
            for mode in range(6):
                cand = bytearray(w)
                cand_sum = 0
                for x in range(w):
                    W = index_map[y, x-1] if x > 0 else 0
                    N = index_map[y-1, x] if y > 0 else W
                    NW = index_map[y-1, x-1] if (x > 0 and y > 0) else W
                    if mode == 0: pred = 0
                    elif mode == 1: pred = W
                    elif mode == 2: pred = N
                    elif mode == 3: pred = (W + N) >> 1
                    elif mode == 4:
                        p = W + N - NW
                        pa = abs(p - W); pb = abs(p - N); pc = abs(p - NW)
                        pred = W if pa <= pb and pa <= pc else (N if pb <= pc else NW)
                    else: # MED
                        pred = min(W, N) if NW >= max(W, N) else (max(W, N) if NW <= min(W, N) else (W + N - NW))
                    diff = (index_map[y, x] - pred) % 256
                    cand[x] = diff
                    cand_sum += min(diff, 256 - diff)
                if cand_sum < min_sum:
                    min_sum = cand_sum
                    best_mode = mode
                    best_line = cand
            filtered.append(best_mode)
            filtered.extend(best_line)
            
        # Try both strategies
        for strat in [zlib.Z_DEFAULT_STRATEGY, zlib.Z_FILTERED]:
            c = zlib.compressobj(level=9, strategy=strat)
            out = c.compress(filtered) + c.flush()
            sz = 16 + (k * ch) + len(out)
            if sz < best_size:
                best_size = sz
                best_candidate = ("PALETTE", sz)
                
    # 2. Continuous-Tone Mode (Testing RGB vs YCoCg-R)
    color_spaces = []
    if ch >= 3:
        color_spaces.append(("RGB", [arr[:, :, c] for c in range(ch)]))
        y, co, cg = rct_ycocg_r(arr[:, :, :3])
        if ch == 4:
            color_spaces.append(("YCoCgR", [y, co, cg, arr[:, :, 3]]))
        else:
            color_spaces.append(("YCoCgR", [y, co, cg]))
    else:
        color_spaces.append(("GRAY", [arr.reshape(h, w)]))
        
    for cs_name, channels in color_spaces:
        # Interleaved 2D Spatial Prediction
        interleaved = bytearray()
        for y_idx in range(h):
            best_mode = 0
            best_line = None
            min_sum = 10**12
            for mode in range(6):
                line = bytearray(w * ch)
                line_sum = 0
                for x_idx in range(w):
                    for c_idx in range(ch):
                        c_plane = channels[c_idx]
                        W = c_plane[y_idx, x_idx - 1] if x_idx > 0 else 0
                        N = c_plane[y_idx - 1, x_idx] if y_idx > 0 else W
                        NW = c_plane[y_idx - 1, x_idx - 1] if (x_idx > 0 and y_idx > 0) else W
                        if mode == 0: pred = 0
                        elif mode == 1: pred = W
                        elif mode == 2: pred = N
                        elif mode == 3: pred = (W + N) >> 1
                        elif mode == 4:
                            p = W + N - NW
                            pa = abs(p - W); pb = abs(p - N); pc = abs(p - NW)
                            pred = W if pa <= pb and pa <= pc else (N if pb <= pc else NW)
                        else: # MED
                            pred = min(W, N) if NW >= max(W, N) else (max(W, N) if NW <= min(W, N) else (W + N - NW))
                        diff = (c_plane[y_idx, x_idx] - pred) & 0xFF
                        line[x_idx * ch + c_idx] = diff
                        line_sum += min(diff, 256 - diff)
                if line_sum < min_sum:
                    min_sum = line_sum
                    best_mode = mode
                    best_line = line
            interleaved.append(best_mode)
            interleaved.extend(best_line)
            
        for strat in [zlib.Z_DEFAULT_STRATEGY, zlib.Z_FILTERED]:
            c = zlib.compressobj(level=9, strategy=strat)
            out = c.compress(interleaved) + c.flush()
            sz = 16 + len(out)
            if sz < best_size:
                best_size = sz
                best_candidate = (f"{cs_name}+2D", sz)
                
    return best_candidate[0], best_size

def run_all():
    print("=" * 105)
    print("DMC ADAPTIVE MULTI-MODE PIPELINE BENCHMARK")
    print("=" * 105)
    print(f"{'Image':<28} | {'Raw':>8} | {'PNG':>8} | {'WebP':>8} | {'DMC Mode':<10} | {'DMC Size':>9} | {'vs PNG':>8} | {'vs WebP':>8}")
    print("-" * 105)
    
    total_raw = 0
    total_png = 0
    total_webp = 0
    total_dmc = 0
    
    for f in sorted(glob.glob(os.path.join(DATASET_DIR, "*.png"))):
        img = Image.open(f)
        arr = np.array(img, dtype=np.int32)
        name = os.path.basename(f)
        png_size = os.path.getsize(f)
        raw_size = arr.size
        
        import io
        buf = io.BytesIO()
        img.save(buf, format='WEBP', lossless=True, quality=100, method=6)
        webp_size = buf.tell()
        
        mode, dmc_sz = compress_dmc_candidate(arr)
        
        total_raw += raw_size
        total_png += png_size
        total_webp += webp_size
        total_dmc += dmc_sz
        
        gain_png = ((png_size - dmc_sz) / png_size) * 100.0
        gain_webp = ((webp_size - dmc_sz) / webp_size) * 100.0
        
        print(f"{name:<28} | {raw_size:>8,d} | {png_size:>8,d} | {webp_size:>8,d} | {mode:<10} | {dmc_sz:>9,d} | {gain_png:>7.1f}% | {gain_webp:>7.1f}%")
        
    print("-" * 105)
    total_gain_png = ((total_png - total_dmc) / total_png) * 100.0
    total_gain_webp = ((total_webp - total_dmc) / total_webp) * 100.0
    print(f"{'TOTAL':<28} | {total_raw:>8,d} | {total_png:>8,d} | {total_webp:>8,d} | {'ADAPTIVE':<10} | {total_dmc:>9,d} | {total_gain_png:>7.1f}% | {total_gain_webp:>7.1f}%")
    print(f"DMC Compression Ratio: {total_raw / total_dmc:.2f}x ({ (1.0 - total_dmc/total_raw)*100:.1f}% saved)")
    print(f"PNG Compression Ratio: {total_raw / total_png:.2f}x ({ (1.0 - total_png/total_raw)*100:.1f}% saved)")
    print(f"WebP Compression Ratio: {total_raw / total_webp:.2f}x ({ (1.0 - total_webp/total_raw)*100:.1f}% saved)")
    print("=" * 105)

if __name__ == '__main__':
    run_all()


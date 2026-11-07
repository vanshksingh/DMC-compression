#!/usr/bin/env python3
"""
Test combining DMC Reversible Transformations & Predictors with Entropy Engines.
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

def test_dmc_transforms_with_entropy():
    print("=" * 95)
    print("DMC REVERSIBLE MULTIDIMENSIONAL TRANSFORMS BENCHMARK")
    print("=" * 95)
    print(f"{'Image':<28} | {'Raw':>8} | {'PNG':>8} | {'WebP':>8} | {'DMC (YCoCg+2D)':>14} | {'Gain vs PNG':>11} | {'vs WebP':>8}")
    print("-" * 95)
    
    total_raw = 0
    total_png = 0
    total_webp = 0
    total_dmc = 0
    
    for f in sorted(glob.glob(os.path.join(DATASET_DIR, "*.png"))):
        img = Image.open(f)
        arr = np.array(img)
        name = os.path.basename(f)
        png_size = os.path.getsize(f)
        raw_size = arr.size
        
        # Get WebP size
        import io
        buf = io.BytesIO()
        img.save(buf, format='WEBP', lossless=True, quality=100, method=6)
        webp_size = buf.tell()
        
        # Apply DMC Multidimensional Transform
        if arr.ndim == 2:
            channels = [arr.astype(np.int32)]
        elif arr.shape[2] == 4:
            y, co, cg = rct_ycocg_r(arr[:, :, :3])
            channels = [y, co, cg, arr[:, :, 3].astype(np.int32)]
        else:
            y, co, cg = rct_ycocg_r(arr)
            channels = [y, co, cg]
            
        transformed_channels = []
        for ch in channels:
            h, w = ch.shape
            # For each scanline, evaluate best 2D predictor:
            # None (0), Left (1), Up (2), Average (3), Paeth (4), MED (5)
            filtered = bytearray()
            for y_idx in range(h):
                best_filter = 0
                best_bytes = None
                min_sum = 10**12
                
                # Test candidate filters on this scanline
                for mode in range(6):
                    cand = bytearray(w)
                    cand_sum = 0
                    for x_idx in range(w):
                        W = ch[y_idx, x_idx - 1] if x_idx > 0 else 0
                        N = ch[y_idx - 1, x_idx] if y_idx > 0 else W
                        NW = ch[y_idx - 1, x_idx - 1] if (x_idx > 0 and y_idx > 0) else W
                        
                        if mode == 0:
                            pred = 0
                        elif mode == 1:
                            pred = W
                        elif mode == 2:
                            pred = N
                        elif mode == 3:
                            pred = (W + N) >> 1
                        elif mode == 4:
                            p = W + N - NW
                            pa = abs(p - W)
                            pb = abs(p - N)
                            pc = abs(p - NW)
                            pred = W if pa <= pb and pa <= pc else (N if pb <= pc else NW)
                        else: # MED
                            pred = min(W, N) if NW >= max(W, N) else (max(W, N) if NW <= min(W, N) else (W + N - NW))
                            
                        # Modular 8-bit difference
                        diff = (ch[y_idx, x_idx] - pred) & 0xFF
                        cand[x_idx] = diff
                        # Energy metric
                        cand_sum += min(diff, 256 - diff)
                        
                    if cand_sum < min_sum:
                        min_sum = cand_sum
                        best_filter = mode
                        best_bytes = cand
                        
                filtered.append(best_filter)
                filtered.extend(best_bytes)
            transformed_channels.append(filtered)
            
        # Compress the multidimensional filtered stream
        combined = b''.join(transformed_channels)
        # Compress with zlib level 9 (max compression)
        comp = zlib.compress(combined, level=9)
        dmc_size = 16 + len(comp) # 16 byte header + compressed payload
        
        total_raw += raw_size
        total_png += png_size
        total_webp += webp_size
        total_dmc += dmc_size
        
        gain_png = ((png_size - dmc_size) / png_size) * 100.0
        gain_webp = ((webp_size - dmc_size) / webp_size) * 100.0
        print(f"{name:<28} | {raw_size:>8,d} | {png_size:>8,d} | {webp_size:>8,d} | {dmc_size:>14,d} | {gain_png:>10.1f}% | {gain_webp:>7.1f}%")
        
    print("-" * 95)
    print(f"{'TOTAL':<28} | {total_raw:>8,d} | {total_png:>8,d} | {total_webp:>8,d} | {total_dmc:>14,d} | {((total_png-total_dmc)/total_png)*100:>10.1f}% | {((total_webp-total_dmc)/total_webp)*100:>7.1f}%")
    print(f"Overall DMC Compression Ratio: {total_raw / total_dmc:.2f}x")
    print(f"Overall PNG Compression Ratio: {total_raw / total_png:.2f}x")
    print("=" * 95)

if __name__ == '__main__':
    test_dmc_transforms_with_entropy()


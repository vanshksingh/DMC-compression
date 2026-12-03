#!/usr/bin/env python3
"""
Research Experiment: Recursive Residual Compression (RRC).
Evaluates:
- Primary residual R1 = (I - P1(I)) mod 256
- Secondary residual R2 = (R1 - P2(R1)) mod 256
- Higher-order residual R3 = (R2 - P3(R2)) mod 256
"""

import os
import glob
import zlib
import numpy as np
from PIL import Image

DATASET_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "dataset"))

def evaluate_rrc(path):
    img = Image.open(path)
    arr = np.array(img, dtype=np.uint8)
    h, w = arr.shape[:2]
    ch = arr.shape[2] if arr.ndim == 3 else 1
    
    # Flatten channels for evaluation
    orig_bytes = arr.tobytes()
    raw_zlib = len(zlib.compress(orig_bytes, 9))
    
    # 1. Level 1: Primary Residual (MED / Paeth)
    r1 = np.zeros_like(arr)
    for y in range(h):
        for x in range(w):
            for c in range(ch):
                val = int(arr[y, x, c]) if ch > 1 else int(arr[y, x])
                W = int(arr[y, x-1, c]) if (x > 0 and ch > 1) else (int(arr[y, x-1]) if x > 0 else 0)
                N = int(arr[y-1, x, c]) if (y > 0 and ch > 1) else (int(arr[y-1, x]) if y > 0 else W)
                NW = int(arr[y-1, x-1, c]) if (x > 0 and y > 0 and ch > 1) else (int(arr[y-1, x-1]) if (x > 0 and y > 0) else W)
                # MED
                p = min(W, N) if NW >= max(W, N) else (max(W, N) if NW <= min(W, N) else (W + N - NW))
                diff = (val - p) & 0xFF
                if ch > 1: r1[y, x, c] = diff
                else: r1[y, x] = diff
                
    z_r1 = len(zlib.compress(r1.tobytes(), 9))
    
    # 2. Level 2: Secondary Residual on R1 (predicting residual from causal neighbor residual)
    r2 = np.zeros_like(arr)
    for y in range(h):
        for x in range(w):
            for c in range(ch):
                val = int(r1[y, x, c]) if ch > 1 else int(r1[y, x])
                W = int(r1[y, x-1, c]) if (x > 0 and ch > 1) else (int(r1[y, x-1]) if x > 0 else 0)
                N = int(r1[y-1, x, c]) if (y > 0 and ch > 1) else (int(r1[y-1, x]) if y > 0 else W)
                # Left prediction on residual
                diff = (val - W) & 0xFF
                if ch > 1: r2[y, x, c] = diff
                else: r2[y, x] = diff
                
    z_r2 = len(zlib.compress(r2.tobytes(), 9))
    
    name = os.path.basename(path)
    print(f"{name:<28} | Raw zlib: {raw_zlib:>8,d} | R1 (Primary): {z_r1:>8,d} | R2 (Secondary): {z_r2:>8,d} | Gain R2 vs R1: {((z_r1 - z_r2)/z_r1)*100:>5.1f}%")

def main():
    print("=" * 85)
    print("RECURSIVE RESIDUAL COMPRESSION (RRC) EXPERIMENT")
    print("=" * 85)
    for name in ["06_gradients.png", "08_synthetic_patterns.png", "01_photograph.png", "22_astronomy_nebula.png"]:
        evaluate_rrc(os.path.join(DATASET_DIR, name))
    print("=" * 85)

if __name__ == '__main__':
    main()


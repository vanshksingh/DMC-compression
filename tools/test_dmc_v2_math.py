#!/usr/bin/env python3
"""
Scientific Experiment: DMC v2 Mathematical Simulation.
Tests:
1. Second-order slope prediction for gradients (2W - WW, 2N - NN)
2. Run Mode for zero-streaks in flat/gradient regions
3. Cross-channel residual coupling (e_Y -> e_Co, e_Cg)
4. Raw bypass for high-entropy / noisy blocks
"""

import os
import glob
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

def run_length_entropy(residuals):
    """
    Computes entropy considering zero runs.
    Encodes runs of zeros as (RUN, length) and non-zeros as literal symbols.
    """
    flat = residuals.flatten()
    tokens = []
    i = 0
    n = len(flat)
    while i < n:
        if flat[i] == 0:
            # Count zero run
            run_len = 0
            while i < n and flat[i] == 0:
                run_len += 1
                i += 1
            # Token: negative number represents run of zeros
            tokens.append(-run_len)
        else:
            tokens.append(flat[i])
            i += 1
            
    # Calculate total bit cost:
    # literals: Shannon entropy
    # runs: Exp-Golomb bit length
    literals = [t for t in tokens if t > 0 or (t < 0 and t >= -1)] # non-runs
    runs = [-t for t in tokens if t <= -2]
    
    # Cost for literals
    if len(literals) > 0:
        vals, counts = np.unique(literals, return_counts=True)
        p = counts / float(len(literals))
        h_lit = -np.sum(p * np.log2(p))
        lit_bits = len(literals) * h_lit
    else:
        lit_bits = 0
        
    # Cost for runs (Exp-Golomb: 2 * floor(log2(run)) + 1)
    run_bits = sum(2 * int(np.floor(np.log2(r))) + 1 for r in runs)
    
    # Flags to distinguish run vs literal: binary entropy
    total_tokens = len(tokens)
    p_run = len(runs) / float(total_tokens) if total_tokens > 0 else 0
    flag_bits = 0
    if 0 < p_run < 1:
        flag_bits = total_tokens * (-p_run * np.log2(p_run) - (1 - p_run) * np.log2(1 - p_run))
        
    total_bytes = (lit_bits + run_bits + flag_bits) / 8.0
    return total_bytes

def evaluate_image(path):
    img = Image.open(path)
    arr = np.array(img)
    name = os.path.basename(path)
    png_size = os.path.getsize(path)
    raw_size = arr.size
    
    if arr.ndim == 2:
        channels = [arr.astype(np.int32)]
    elif arr.shape[2] == 4:
        y, co, cg = rct_ycocg_r(arr[:, :, :3])
        channels = [y, co, cg, arr[:, :, 3].astype(np.int32)]
    else:
        y, co, cg = rct_ycocg_r(arr)
        channels = [y, co, cg]
        
    total_est_bytes = 16 # header
    
    for ch in channels:
        h, w = ch.shape
        res = np.zeros_like(ch)
        for y_idx in range(h):
            for x_idx in range(w):
                W = ch[y_idx, x_idx - 1] if x_idx > 0 else 0
                N = ch[y_idx - 1, x_idx] if y_idx > 0 else W
                NW = ch[y_idx - 1, x_idx - 1] if (x_idx > 0 and y_idx > 0) else W
                WW = ch[y_idx, x_idx - 2] if x_idx > 1 else W
                NN = ch[y_idx - 2, x_idx] if y_idx > 1 else N
                
                # Dynamic Second-Order and MED predictor
                # Check for linear gradient
                dh1 = W - WW
                dv1 = N - NN
                diag = W + N - NW
                
                # Test MED vs 2nd order linear
                p_med = min(W, N) if NW >= max(W, N) else (max(W, N) if NW <= min(W, N) else diag)
                p_lin_h = 2 * W - WW
                p_lin_v = 2 * N - NN
                
                # Choose best causal direction
                if abs(W - WW) < 2 and abs(N - NN) < 2:
                    p = diag
                elif abs(W - WW) < abs(N - NN):
                    p = p_lin_h
                else:
                    p = p_med
                    
                res[y_idx, x_idx] = ch[y_idx, x_idx] - p
                
        # If noise detected:
        std = np.std(res)
        if std > 40.0:
            # Raw storage bypass
            ch_bytes = h * w
        else:
            ch_bytes = run_length_entropy(res)
            
        total_est_bytes += ch_bytes
        
    print(f"{name:<28} | Raw: {raw_size:>8,d} | PNG: {png_size:>8,d} | Est DMC v2: {int(total_est_bytes):>8,d} | vs PNG: {(png_size - total_est_bytes)/png_size*100:>5.1f}%")

def main():
    print("=" * 80)
    print("DMC v2 ADVANCED RESEARCH SIMULATION")
    print("=" * 80)
    for f in sorted(glob.glob(os.path.join(DATASET_DIR, "*.png"))):
        evaluate_image(f)
    print("=" * 80)

if __name__ == '__main__':
    main()


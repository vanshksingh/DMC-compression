#!/usr/bin/env python3
"""
Mathematical Entropy Study for DMC Algorithm Design.
Tests various transforms and predictors on the benchmark dataset:
- Color transforms: RGB, GCS, YCoCg-R
- Predictors: None, Left, Up, Paeth, MED, GAP, Clamped Linear
- Context-conditioned Shannon entropy vs zero-order Shannon entropy
"""

import os
import glob
import math
import numpy as np
from PIL import Image

DATASET_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "dataset"))

def shannon_entropy(data):
    """Computes zero-order Shannon entropy in bits per symbol."""
    vals, counts = np.unique(data, return_counts=True)
    p = counts / float(len(data))
    return -np.sum(p * np.log2(p))

def rct_ycocg_r(rgb):
    """Reversible YCoCg-R integer color transform."""
    r = rgb[:, :, 0].astype(np.int32)
    g = rgb[:, :, 1].astype(np.int32)
    b = rgb[:, :, 2].astype(np.int32)
    
    co = r - b
    t = b + (co >> 1)
    cg = g - t
    y = t + (cg >> 1)
    return y, co, cg

def rct_gcs(rgb):
    """Green-Centric Subtraction."""
    r = rgb[:, :, 0].astype(np.int32)
    g = rgb[:, :, 1].astype(np.int32)
    b = rgb[:, :, 2].astype(np.int32)
    return g, (r - g), (b - g)

def med_predict_channel(ch):
    """LOCO-I / JPEG-LS Median Edge Detector."""
    h, w = ch.shape
    res = np.zeros_like(ch, dtype=np.int32)
    for y in range(h):
        for x in range(w):
            left = ch[y, x-1] if x > 0 else 0
            up = ch[y-1, x] if y > 0 else left
            diag = ch[y-1, x-1] if (x > 0 and y > 0) else 0
            
            # MED rule
            max_val = max(left, up)
            min_val = min(left, up)
            if diag >= max_val:
                pred = min_val
            elif diag <= min_val:
                pred = max_val
            else:
                pred = left + up - diag
                
            res[y, x] = ch[y, x] - pred
    return res

def gap_predict_channel(ch):
    """CALIC Gradient-Adjusted Predictor."""
    h, w = ch.shape
    res = np.zeros_like(ch, dtype=np.int32)
    for y in range(h):
        for x in range(w):
            # Causal neighbors: W, N, NW, NE, NN, WW, NNE
            W = ch[y, x-1] if x > 0 else 0
            N = ch[y-1, x] if y > 0 else W
            NW = ch[y-1, x-1] if (x > 0 and y > 0) else W
            NE = ch[y-1, x+1] if (y > 0 and x < w-1) else N
            NN = ch[y-2, x] if y > 1 else N
            WW = ch[y, x-2] if x > 1 else W
            NNE = ch[y-2, x+1] if (y > 1 and x < w-1) else NE
            
            # Gradients
            dh = abs(W - WW) + abs(N - NW) + abs(N - NE)
            dv = abs(W - NW) + abs(N - NN) + abs(NE - NNE)
            
            diff = dv - dh
            if diff > 80:
                pred = W
            elif diff < -80:
                pred = N
            elif diff > 32:
                pred = (W * 3 + N) // 4 + (W - NW) // 8
            elif diff < -32:
                pred = (W + N * 3) // 4 + (N - NW) // 8
            elif diff > 8:
                pred = (W * 3 + N) // 4
            elif diff < -8:
                pred = (W + N * 3) // 4
            else:
                pred = (W + N) // 2
                
            res[y, x] = ch[y, x] - pred
    return res

def conditional_entropy(res, ch):
    """Computes conditional entropy based on local activity context bins."""
    h, w = ch.shape
    contexts = np.zeros_like(ch, dtype=np.int32)
    for y in range(h):
        for x in range(w):
            W = ch[y, x-1] if x > 0 else 0
            N = ch[y-1, x] if y > 0 else 0
            NW = ch[y-1, x-1] if (x > 0 and y > 0) else 0
            NE = ch[y-1, x+1] if (y > 0 and x < w-1) else 0
            
            act = abs(W - NW) + abs(N - NW) + abs(N - NE)
            # Quantize activity into 8 bins: 0, 1-2, 3-6, 7-14, 15-30, 31-62, 63-126, 127+
            if act == 0:
                bin_id = 0
            elif act <= 2:
                bin_id = 1
            elif act <= 6:
                bin_id = 2
            elif act <= 14:
                bin_id = 3
            elif act <= 30:
                bin_id = 4
            elif act <= 62:
                bin_id = 5
            elif act <= 126:
                bin_id = 6
            else:
                bin_id = 7
            contexts[y, x] = bin_id
            
    total_bits = 0.0
    total_count = h * w
    for b in range(8):
        mask = (contexts == b)
        count = np.sum(mask)
        if count > 0:
            h_b = shannon_entropy(res[mask])
            total_bits += count * h_b
            
    return total_bits / total_count

def run_study():
    files = sorted(glob.glob(os.path.join(DATASET_DIR, "*.png")))
    print("=" * 88)
    print("DMC MATHEMATICAL ENTROPY STUDY: PREDICTORS & CONTEXT MODELS")
    print("=" * 88)
    print(f"{'Image':<28} | {'Raw RGB':<8} | {'YCoCg-R':<8} | {'MED':<8} | {'GAP':<8} | {'Cond GAP':<8} | {'Theo Gain'}")
    print("-" * 88)
    
    for f in files:
        img = Image.open(f)
        arr = np.array(img)
        name = os.path.basename(f)
        if arr.ndim == 2:
            arr = np.stack([arr]*3, axis=-1)
        elif arr.shape[2] == 4:
            arr = arr[:, :, :3]
            
        h_raw = np.mean([shannon_entropy(arr[:, :, c].flatten()) for c in range(3)])
        
        # YCoCg-R
        y, co, cg = rct_ycocg_r(arr)
        h_ycocg = np.mean([shannon_entropy(ch.flatten()) for ch in [y, co, cg]])
        
        # MED on YCoCg-R
        res_med = [med_predict_channel(ch) for ch in [y, co, cg]]
        h_med = np.mean([shannon_entropy(r.flatten()) for r in res_med])
        
        # GAP on YCoCg-R
        res_gap = [gap_predict_channel(ch) for ch in [y, co, cg]]
        h_gap = np.mean([shannon_entropy(r.flatten()) for r in res_gap])
        
        # Conditional GAP (Context Adaptive)
        h_cond = np.mean([conditional_entropy(res_gap[i], [y, co, cg][i]) for i in range(3)])
        
        gain = ((h_raw - h_cond) / h_raw) * 100.0
        print(f"{name:<28} | {h_raw:7.2f}  | {h_ycocg:7.2f}  | {h_med:7.2f}  | {h_gap:7.2f}  | {h_cond:7.2f}   | {gain:5.1f}%")
        
    print("=" * 88)

if __name__ == '__main__':
    run_study()


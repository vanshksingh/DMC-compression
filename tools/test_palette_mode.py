#!/usr/bin/env python3
"""
Test Global Palette Indexing and 2D Spatial Prediction for DMC.
"""

import os
import glob
import numpy as np
from PIL import Image

DATASET_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "dataset"))

def test_palette_efficiency():
    for f in sorted(glob.glob(os.path.join(DATASET_DIR, "*.png"))):
        img = Image.open(f)
        arr = np.array(img)
        h, w = arr.shape[:2]
        ch = arr.shape[2] if arr.ndim == 3 else 1
        
        # Reshape to list of tuples
        pixels = arr.reshape(-1, ch)
        unique_colors, inverse_indices = np.unique(pixels, axis=0, return_inverse=True)
        k = len(unique_colors)
        
        if k <= 256:
            index_map = inverse_indices.reshape(h, w)
            # Spatial prediction on index map
            # Predict each index from Left or Up
            diffs = np.zeros_like(index_map)
            for y in range(h):
                for x in range(w):
                    left = index_map[y, x-1] if x > 0 else 0
                    up = index_map[y-1, x] if y > 0 else left
                    # If left == up, pred = left; else pred = left
                    pred = left
                    diffs[y, x] = (index_map[y, x] - pred) % k
                    
            # Compute zero fraction
            zero_frac = np.mean(diffs == 0) * 100.0
            
            # Estimate theoretical palette stream size:
            # Header: 4 + 4 + 1 + 1 + 2 + (k * ch) bytes
            palette_table_bytes = k * ch
            
            # Shannon entropy of diffs
            vals, counts = np.unique(diffs, return_counts=True)
            p = counts / float(len(diffs.flatten()))
            h_diff = -np.sum(p * np.log2(p))
            est_stream_bytes = int(palette_table_bytes + (h_diff * w * h) / 8.0)
            
            png_size = os.path.getsize(f)
            name = os.path.basename(f)
            print(f"{name:<30} | {k:>3} colors | {zero_frac:5.1f}% zeros | Est DMC: {est_stream_bytes:>7,d} B | PNG: {png_size:>7,d} B | Gain: {(png_size - est_stream_bytes)/png_size*100:5.1f}%")

if __name__ == '__main__':
    test_palette_efficiency()


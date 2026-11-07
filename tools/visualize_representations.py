#!/usr/bin/env python3
"""
Visualization Generator for DMC Algorithm and Research Analysis.
Produces visual representations of:
1. Multidimensional Spectral-Spatial Decomposition (RGB -> GCS/YCoCg-R -> 2D Residuals)
2. Spatial Predictor Energy Comparison (None vs Left vs Paeth vs MED)
3. Empirical Residual Distribution (Laplacian Spike)
4. Full Benchmark Comparison Bar Chart (DMC vs PNG vs WebP)
"""

import os
import glob
import json
import numpy as np
import matplotlib
matplotlib.use('Agg')
import matplotlib.pyplot as plt
from PIL import Image

DATASET_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "dataset"))
VIS_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "docs", "visualizations"))
os.makedirs(VIS_DIR, exist_ok=True)

def generate_decomposition_figure():
    """Figure 1: Multidimensional Spectral-Spatial Decomposition."""
    path = os.path.join(DATASET_DIR, "04_screenshot.png")
    img = Image.open(path)
    arr = np.array(img, dtype=np.int32)
    h, w, _ = arr.shape
    
    r = arr[:, :, 0]
    g = arr[:, :, 1]
    b = arr[:, :, 2]
    
    # GCS decorrelation
    r_diff = (r - g) % 256
    b_diff = (b - g) % 256
    
    # 2D MED predictor on Green channel
    res_g = np.zeros_like(g)
    act_g = np.zeros_like(g)
    for y in range(h):
        for x in range(w):
            W = g[y, x-1] if x > 0 else 0
            N = g[y-1, x] if y > 0 else W
            NW = g[y-1, x-1] if (x > 0 and y > 0) else W
            
            # MED
            pred = min(W, N) if NW >= max(W, N) else (max(W, N) if NW <= min(W, N) else (W + N - NW))
            diff = (g[y, x] - pred) % 256
            diff_signed = diff if diff < 128 else diff - 256
            res_g[y, x] = diff_signed
            act_g[y, x] = abs(W - NW) + abs(N - NW)
            
    fig, axes = plt.subplots(2, 3, figsize=(15, 10))
    fig.suptitle("DMC Multidimensional Intermediate Representations (Screenshot)", fontsize=16, fontweight='bold')
    
    axes[0, 0].imshow(arr.astype(np.uint8))
    axes[0, 0].set_title("1. Original Image $I(x, y, c)$", fontsize=12)
    axes[0, 0].axis('off')
    
    axes[0, 1].imshow(g, cmap='gray')
    axes[0, 1].set_title("2. Base Channel: Green $G(x, y)$", fontsize=12)
    axes[0, 1].axis('off')
    
    axes[0, 2].imshow(r_diff, cmap='magma')
    axes[0, 2].set_title("3. Unimodular Difference: R' = (R - G) mod 256", fontsize=12)
    axes[0, 2].axis('off')
    
    im_res = axes[1, 0].imshow(np.abs(res_g), cmap='inferno', vmin=0, vmax=30)
    axes[1, 0].set_title("4. 2D MED Spatial Residual $|e_G(x, y)|$", fontsize=12)
    axes[1, 0].axis('off')
    plt.colorbar(im_res, ax=axes[1, 0], fraction=0.046, pad=0.04)
    
    im_act = axes[1, 1].imshow(act_g, cmap='viridis', vmin=0, vmax=60)
    axes[1, 1].set_title("5. Activity Context Energy $\\Delta(x, y)$", fontsize=12)
    axes[1, 1].axis('off')
    plt.colorbar(im_act, ax=axes[1, 1], fraction=0.046, pad=0.04)
    
    # Histogram of residuals
    axes[1, 2].hist(res_g.flatten(), bins=101, range=(-50, 50), color='royalblue', edgecolor='navy', density=True)
    axes[1, 2].set_title("6. Residual Distribution (Near-Zero Spike)", fontsize=12)
    axes[1, 2].set_xlabel("Residual Value $e$")
    axes[1, 2].set_ylabel("Probability Density")
    axes[1, 2].grid(True, alpha=0.3)
    
    plt.tight_layout()
    out_path = os.path.join(VIS_DIR, "01_multidimensional_decomposition.png")
    plt.savefig(out_path, dpi=200)
    plt.close()
    print(f"  [+] Saved {out_path}")

def generate_benchmark_barchart():
    """Figure 2: Benchmark Comparison Bar Chart across all 12 dataset categories."""
    json_path = os.path.join(os.path.dirname(__file__), "..", "docs", "benchmark_results.json")
    if not os.path.exists(json_path):
        return
    with open(json_path) as f:
        data = json.load(f)
        
    items = data["per_image"]
    names = [r["name"].replace(".png", "") for r in items]
    # Clean names
    labels = [n.split("_", 1)[1].replace("_", " ").title() if "_" in n else n for n in names]
    
    png_ratios = [r["raw_size"] / r["png_size"] for r in items]
    webp_ratios = [r["raw_size"] / r["webp_size"] for r in items]
    dmc_ratios = [r["raw_size"] / r["dmc_size"] for r in items]
    
    x = np.arange(len(labels))
    width = 0.28
    
    fig, ax = plt.subplots(figsize=(16, 8))
    rects1 = ax.bar(x - width, png_ratios, width, label='PNG (DEFLATE)', color='#4575b4', alpha=0.9)
    rects2 = ax.bar(x, dmc_ratios, width, label='DMC (Ours)', color='#d73027', alpha=0.9)
    rects3 = ax.bar(x + width, webp_ratios, width, label='WebP Lossless', color='#91bfdb', alpha=0.9)
    
    ax.set_ylabel('Compression Ratio (Higher is Better)', fontsize=13, fontweight='bold')
    ax.set_title('Lossless Image Compression Benchmark: DMC vs PNG vs WebP', fontsize=15, fontweight='bold')
    ax.set_xticks(x)
    ax.set_xticklabels(labels, rotation=35, ha='right', fontsize=11)
    ax.legend(fontsize=12)
    ax.grid(True, axis='y', linestyle='--', alpha=0.5)
    ax.set_yscale('log') # Log scale because ratios range from 1x to 500x!
    
    plt.tight_layout()
    out_path = os.path.join(VIS_DIR, "02_compression_benchmark_barchart.png")
    plt.savefig(out_path, dpi=200)
    plt.close()
    print(f"  [+] Saved {out_path}")

def generate_predictor_comparison():
    """Figure 3: Predictor Residual Energy Surface Comparison."""
    path = os.path.join(DATASET_DIR, "06_gradients.png")
    img = Image.open(path)
    arr = np.array(img, dtype=np.int32)[:, :, 0] # Red channel of gradient
    crop = arr[100:160, 100:160] # 60x60 patch
    h, w = crop.shape
    
    # Compute residuals under Raw, Left, Up, Paeth, MED
    preds = {
        "Raw Pixel": crop,
        "Left Predictor": np.zeros_like(crop),
        "Paeth Predictor": np.zeros_like(crop),
        "MED (LOCO-I)": np.zeros_like(crop),
    }
    
    for y in range(h):
        for x in range(w):
            W = crop[y, x-1] if x > 0 else 0
            N = crop[y-1, x] if y > 0 else W
            NW = crop[y-1, x-1] if (x > 0 and y > 0) else W
            
            # Left
            preds["Left Predictor"][y, x] = abs(crop[y, x] - W)
            
            # Paeth
            p = W + N - NW
            pa = abs(p - W); pb = abs(p - N); pc = abs(p - NW)
            pred_paeth = W if pa <= pb and pa <= pc else (N if pb <= pc else NW)
            preds["Paeth Predictor"][y, x] = abs(crop[y, x] - pred_paeth)
            
            # MED
            pred_med = min(W, N) if NW >= max(W, N) else (max(W, N) if NW <= min(W, N) else (W + N - NW))
            preds["MED (LOCO-I)"][y, x] = abs(crop[y, x] - pred_med)
            
    fig, axes = plt.subplots(1, 4, figsize=(18, 5))
    fig.suptitle("Spatial Predictor Comparison on Gradient Manifold (Patch 60x60)", fontsize=15, fontweight='bold')
    
    for idx, (title, surf) in enumerate(preds.items()):
        vmax = 255 if idx == 0 else 15
        im = axes[idx].imshow(surf, cmap='turbo', vmin=0, vmax=vmax)
        axes[idx].set_title(title, fontsize=12)
        axes[idx].axis('off')
        plt.colorbar(im, ax=axes[idx], fraction=0.046, pad=0.04)
        
    plt.tight_layout()
    out_path = os.path.join(VIS_DIR, "03_predictor_residual_surfaces.png")
    plt.savefig(out_path, dpi=200)
    plt.close()
    print(f"  [+] Saved {out_path}")

def main():
    print("Generating comprehensive visual figures for DMC research report...")
    generate_decomposition_figure()
    generate_benchmark_barchart()
    generate_predictor_comparison()
    print("All visualizations successfully generated in docs/visualizations/")

if __name__ == '__main__':
    main()

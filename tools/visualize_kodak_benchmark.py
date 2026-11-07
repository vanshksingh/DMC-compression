#!/usr/bin/env python3
"""
Generate high-resolution visual comparison chart for the Official Kodak Benchmark:
DMC 3.0 vs PNG vs WebP Lossless across all 24 Kodak images.
"""

import os
import json
import matplotlib
matplotlib.use('Agg')
import matplotlib.pyplot as plt
import numpy as np

KODAK_JSON = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "docs", "kodak_benchmark_results.json"))
OUT_PNG = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "docs", "visualizations", "04_kodak_benchmark_comparison.png"))

def generate_kodak_chart():
    with open(KODAK_JSON, "r") as f:
        data = json.load(f)

    images = [r["name"].replace(".png", "") for r in data["per_image"]]
    png_kb = [r["png_size"] / 1024.0 for r in data["per_image"]]
    webp_kb = [r["webp_size"] / 1024.0 for r in data["per_image"]]
    dmc_kb = [r["dmc_size"] / 1024.0 for r in data["per_image"]]
    gains = [r["gain_vs_png"] for r in data["per_image"]]

    fig, (ax1, ax2) = plt.subplots(2, 1, figsize=(16, 10), gridspec_kw={'height_ratios': [2.2, 1.0]})

    x = np.arange(len(images))
    width = 0.28

    rects1 = ax1.bar(x - width, png_kb, width, label='PNG (libpng Level 9)', color='#9E9E9E', edgecolor='black', alpha=0.9)
    rects2 = ax1.bar(x, dmc_kb, width, label='DMC 3.0 (Ours)', color='#4CAF50', edgecolor='black', alpha=0.95)
    rects3 = ax1.bar(x + width, webp_kb, width, label='WebP Lossless (Method 6)', color='#2196F3', edgecolor='black', alpha=0.85)

    ax1.set_ylabel('Compressed Size (Kilobytes - Lower is Better)', fontsize=12, fontweight='bold')
    ax1.set_title('Official Kodak Lossless True Color Image Suite Benchmark (24 Images)\nDMC 3.0 vs Established Codecs | Aggregate DMC vs PNG: +14.67% Smaller (2.25 MB Saved)', fontsize=14, fontweight='bold', pad=15)
    ax1.set_xticks(x)
    ax1.set_xticklabels(images, rotation=45, ha='right', fontsize=10, fontweight='bold')
    ax1.legend(loc='upper right', fontsize=12)
    ax1.grid(axis='y', linestyle='--', alpha=0.5)

    # Subplot 2: Percentage gain of DMC vs PNG
    bars = ax2.bar(x, gains, width=0.6, color='#2E7D32', edgecolor='black')
    ax2.axhline(0, color='black', linewidth=1)
    ax2.set_ylabel('% Smaller vs PNG', fontsize=11, fontweight='bold')
    ax2.set_xlabel('Kodak Image Identifier', fontsize=12, fontweight='bold')
    ax2.set_xticks(x)
    ax2.set_xticklabels(images, rotation=45, ha='right', fontsize=10)
    ax2.set_ylim(0, 25)
    ax2.grid(axis='y', linestyle='--', alpha=0.5)

    for bar, g in zip(bars, gains):
        yval = bar.get_height()
        ax2.text(bar.get_x() + bar.get_width()/2.0, yval + 0.6, f"+{g:.1f}%", ha='center', va='bottom', fontsize=8, fontweight='bold')

    plt.tight_layout()
    os.makedirs(os.path.dirname(OUT_PNG), exist_ok=True)
    plt.savefig(OUT_PNG, dpi=300)
    plt.close()
    print(f"[+] Saved Kodak benchmark comparison chart to {OUT_PNG}")

if __name__ == '__main__':
    generate_kodak_chart()


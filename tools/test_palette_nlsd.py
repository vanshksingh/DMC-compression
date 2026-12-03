#!/usr/bin/env python3
"""
Test hypothesis: Non-Local Spatial Dictionary (NLSD) applied to 2D Palette Index Manifolds.
For images with K <= 256 colors, evaluating NLSD on the 1-channel index lattice
reduces novel block byte overhead by 3x (from B*B*3 bytes to B*B*1 bytes),
enabling massive compression improvements on screenshots, text, UI, and graphics!
"""

import os
import zlib
import numpy as np
from PIL import Image

def test_palette_nlsd(img_path, block_sz=8):
    img = Image.open(img_path)
    arr = np.array(img)
    h, w = arr.shape[:2]
    ch = arr.shape[2] if arr.ndim == 3 else 1
    
    # 1. Palette mapping
    pixels = arr.reshape(-1, ch)
    unique_colors, inverse = np.unique(pixels, axis=0, return_inverse=True)
    k = len(unique_colors)
    if k > 256:
        return None
        
    index_plane = inverse.reshape(h, w).astype(np.uint8)
    
    # 2. NLSD on Index Plane
    num_bx = w // block_sz
    num_by = h // block_sz
    
    dict_blocks = {}
    tokens = bytearray()
    novel_indices = bytearray()
    
    for by in range(num_by):
        for bx in range(num_bx):
            blk = index_plane[by*block_sz:(by+1)*block_sz, bx*block_sz:(bx+1)*block_sz]
            blk_bytes = blk.tobytes()
            
            if blk_bytes in dict_blocks:
                d_id = dict_blocks[blk_bytes]
                tokens.append(0)
                tokens.extend(int(d_id).to_bytes(2, 'little'))
            else:
                h_flip = np.fliplr(blk).tobytes()
                v_flip = np.flipud(blk).tobytes()
                if h_flip in dict_blocks:
                    tokens.append(1)
                    tokens.extend(int(dict_blocks[h_flip]).to_bytes(2, 'little'))
                elif v_flip in dict_blocks:
                    tokens.append(2)
                    tokens.extend(int(dict_blocks[v_flip]).to_bytes(2, 'little'))
                else:
                    d_id = len(dict_blocks)
                    if d_id < 65535:
                        dict_blocks[blk_bytes] = d_id
                    tokens.append(3)
                    tokens.extend(int(d_id).to_bytes(2, 'little'))
                    novel_indices.extend(blk_bytes)
                    
    comp_tokens = zlib.compress(tokens, level=9)
    comp_novel = zlib.compress(novel_indices, level=9) if len(novel_indices) > 0 else b''
    palette_bytes = unique_colors.tobytes()
    
    total_sz = 20 + len(palette_bytes) + 4 + len(comp_tokens) + len(comp_novel)
    return total_sz, k, len(dict_blocks), num_bx * num_by

images = [
    "dataset/03_anime_artwork.png",
    "dataset/04_screenshot.png",
    "dataset/05_text_heavy.png",
    "dataset/07_flat_graphics.png",
    "dataset/10_high_detail_texture.png",
    "dataset/12_rgba_transparent_badge.png",
    "dataset/18_document_article.png",
    "dataset/19_mobile_ui.png",
    "dataset/20_pixel_art.png",
    "dataset/24_isometric_cad.png",
]

print(f"{'Image':<32} | {'K':>4} | {'Blocks':>6} | {'Unique':>6} | {'PNG':>8} | {'WebP':>8} | {'DMC 3.0':>8} | {'Pal-NLSD':>8} | {'vs WebP':>7}")
print("-" * 110)

import io
for p in images:
    name = os.path.basename(p)
    im = Image.open(p)
    png_sz = os.path.getsize(p)
    
    buf = io.BytesIO()
    im.save(buf, format='WEBP', lossless=True, quality=100, method=6)
    webp_sz = buf.tell()
    
    res = test_palette_nlsd(p, block_sz=8)
    if res is None:
        continue
    sz_8, k, n_dict, n_tot = res
    res_16 = test_palette_nlsd(p, block_sz=16)
    sz_16 = res_16[0] if res_16 else 10**9
    best_pal_nlsd = min(sz_8, sz_16)
    
    # get current dmc 3.0 size from benchmark_results.json
    import json
    with open('docs/benchmark_results.json') as f:
        bm = json.load(f)
    cur_dmc = [r['dmc_size'] for r in bm['per_image'] if r['name'] == name][0]
    
    vs_webp = ((webp_sz - best_pal_nlsd) / webp_sz) * 100.0
    print(f"{name:<32} | {k:>4} | {n_tot:>6} | {n_dict:>6} | {png_sz:>8,d} | {webp_sz:>8,d} | {cur_dmc:>8,d} | {best_pal_nlsd:>8,d} | {vs_webp:>+6.1f}%")


#!/usr/bin/env python3
"""
Research Experiment: Non-Local Block Matching (NLBM) and Spatial Dictionary.
Evaluates:
- Dividing image into 16x16 or 8x8 blocks
- Searching causal dictionary for exact or near-exact antecedent block matches
- Testing geometric symmetries: Normal, Horizontal Flip, Vertical Flip, 180 Rotation
"""

import os
import glob
import zlib
import numpy as np
from PIL import Image

DATASET_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "dataset"))

def evaluate_nlbm(path, block_sz=16):
    img = Image.open(path)
    arr = np.array(img, dtype=np.uint8)
    h, w = arr.shape[:2]
    ch = arr.shape[2] if arr.ndim == 3 else 1
    
    num_bx = w // block_sz
    num_by = h // block_sz
    total_blocks = num_bx * num_by
    
    # Store past blocks in dictionary
    # Hash -> list of (block_idx, bx, by, block_array)
    dict_blocks = {}
    
    exact_matches = 0
    flipped_matches = 0
    novel_blocks = 0
    
    for by in range(num_by):
        for bx in range(num_bx):
            curr_blk = arr[by*block_sz:(by+1)*block_sz, bx*block_sz:(bx+1)*block_sz]
            
            # Check for exact match in past blocks
            found = False
            curr_bytes = curr_blk.tobytes()
            
            if curr_bytes in dict_blocks:
                exact_matches += 1
                found = True
            else:
                # Check flips
                h_flip = np.fliplr(curr_blk).tobytes()
                v_flip = np.flipud(curr_blk).tobytes()
                hv_flip = np.flipud(np.fliplr(curr_blk)).tobytes()
                
                if h_flip in dict_blocks or v_flip in dict_blocks or hv_flip in dict_blocks:
                    flipped_matches += 1
                    found = True
                    
            if not found:
                novel_blocks += 1
                dict_blocks[curr_bytes] = (bx, by)
                
    pct_reused = ((exact_matches + flipped_matches) / total_blocks) * 100.0
    name = os.path.basename(path)
    print(f"{name:<28} | Total: {total_blocks:>4} blks | Exact: {exact_matches:>4} | Flipped: {flipped_matches:>3} | Novel: {novel_blocks:>4} | Reused: {pct_reused:>5.1f}%")

def main():
    print("=" * 90)
    print("NON-LOCAL BLOCK MATCHING (NLBM) EXPERIMENT (16x16 Blocks)")
    print("=" * 90)
    for name in [
        "17_seamless_wallpaper.png", "10_high_detail_texture.png", "20_pixel_art.png",
        "04_screenshot.png", "19_mobile_ui.png", "24_isometric_cad.png", "07_flat_graphics.png"
    ]:
        evaluate_nlbm(os.path.join(DATASET_DIR, name), block_sz=16)
        
    print("\n" + "=" * 90)
    print("NON-LOCAL BLOCK MATCHING (NLBM) EXPERIMENT (8x8 Blocks)")
    print("=" * 90)
    for name in [
        "17_seamless_wallpaper.png", "10_high_detail_texture.png", "20_pixel_art.png",
        "04_screenshot.png", "19_mobile_ui.png", "24_isometric_cad.png", "07_flat_graphics.png"
    ]:
        evaluate_nlbm(os.path.join(DATASET_DIR, name), block_sz=8)
    print("=" * 90)

if __name__ == '__main__':
    main()


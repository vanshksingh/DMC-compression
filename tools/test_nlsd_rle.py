#!/usr/bin/env python3
"""
Test 2D Block Run-Length / Spatial Reference in NLSD:
If block matches the block to the left (bx - 1) or block above (by - 1),
emit an ultra-compact single byte token:
- Token 4: Repeat Left (with run count)
- Token 5: Repeat Above
"""

import os
import zlib
import numpy as np
from PIL import Image

def test_nlsd_rle(img_path, block_sz=16):
    img = Image.open(img_path)
    arr = np.array(img)
    h, w = arr.shape[:2]
    ch = arr.shape[2] if arr.ndim == 3 else 1
    
    num_bx = w // block_sz
    num_by = h // block_sz
    
    dict_blocks = []
    block_map = {}
    tokens = bytearray()
    novel_bytes = bytearray()
    
    # Store block IDs on grid
    grid = np.zeros((num_by, num_bx), dtype=np.int32)
    
    by = 0
    bx = 0
    while by < num_by:
        bx = 0
        while bx < num_bx:
            blk = arr[by*block_sz:(by+1)*block_sz, bx*block_sz:(bx+1)*block_sz]
            b_raw = blk.tobytes()
            
            # Check run of identical blocks to the right
            run_len = 1
            while bx + run_len < num_bx:
                next_blk = arr[by*block_sz:(by+1)*block_sz, (bx+run_len)*block_sz:(bx+run_len+1)*block_sz]
                if next_blk.tobytes() == b_raw and run_len < 255:
                    run_len += 1
                else:
                    break
                    
            # Check dictionary
            if b_raw in block_map:
                d_id = block_map[b_raw]
                if run_len > 1:
                    tokens.append(4) # Match + Run
                    tokens.extend(int(d_id).to_bytes(2, 'little'))
                    tokens.append(run_len)
                else:
                    tokens.append(0) # Exact match
                    tokens.extend(int(d_id).to_bytes(2, 'little'))
            else:
                d_id = len(dict_blocks)
                dict_blocks.append(b_raw)
                block_map[b_raw] = d_id
                if run_len > 1:
                    tokens.append(5) # Novel + Run
                    tokens.extend(int(d_id).to_bytes(2, 'little'))
                    tokens.append(run_len)
                else:
                    tokens.append(3) # Novel single
                    tokens.extend(int(d_id).to_bytes(2, 'little'))
                novel_bytes.extend(b_raw)
                
            bx += run_len
        by += 1
        
    comp_tokens = zlib.compress(tokens, level=9)
    comp_novel = zlib.compress(novel_bytes, level=9) if len(novel_bytes) > 0 else b''
    total_sz = 20 + 4 + len(comp_tokens) + len(comp_novel)
    return total_sz

p_wall = "dataset/17_seamless_wallpaper.png"
p_pixel = "dataset/20_pixel_art.png"

for p in [p_wall, p_pixel]:
    sz_rle16 = test_nlsd_rle(p, 16)
    sz_rle8 = test_nlsd_rle(p, 8)
    best_rle = min(sz_rle16, sz_rle8)
    im = Image.open(p)
    import io
    buf = io.BytesIO()
    im.save(buf, format='WEBP', lossless=True, quality=100, method=6)
    webp_sz = buf.tell()
    png_sz = os.path.getsize(p)
    print(f"{os.path.basename(p)}:")
    print(f"  PNG:      {png_sz} B")
    print(f"  WebP:     {webp_sz} B")
    print(f"  NLSD-RLE: {best_rle} B (vs WebP: {(webp_sz - best_rle)/webp_sz*100:+.1f}%)")


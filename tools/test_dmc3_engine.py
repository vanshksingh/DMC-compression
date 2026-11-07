#!/usr/bin/env python3
"""
DMC 3.0 Prototype Engine: Evaluates the combined performance of:
1. Global Palette Mode with Index Bit-Packing
2. Non-Local Spatial Dictionary (NLSD 16x16 and 8x8 with symmetry flips)
3. Recursive Residual Compression (RRAS)
4. Continuous 2D Spatial-Spectral Adaptive Mode (RGB & GCS)
"""

import os
import glob
import zlib
import numpy as np
from PIL import Image

DATASET_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "dataset"))

def compress_palette(arr):
    h, w = arr.shape[:2]
    ch = arr.shape[2] if arr.ndim == 3 else 1
    pixels = arr.reshape(-1, ch)
    unique_colors, inverse = np.unique(pixels, axis=0, return_inverse=True)
    k = len(unique_colors)
    if k > 256:
        return None
        
    index_map = inverse.reshape(h, w)
    
    # 2D prediction on index map
    filtered = bytearray()
    for y in range(h):
        best_mode = 0
        best_line = None
        min_sum = 10**12
        for mode in range(6):
            cand = bytearray(w)
            cand_sum = 0
            for x in range(w):
                W = index_map[y, x-1] if x > 0 else 0
                N = index_map[y-1, x] if y > 0 else W
                NW = index_map[y-1, x-1] if (x > 0 and y > 0) else W
                if mode == 0: pred = 0
                elif mode == 1: pred = W
                elif mode == 2: pred = N
                elif mode == 3: pred = (W + N) >> 1
                elif mode == 4:
                    p = W + N - NW
                    pa = abs(p - W); pb = abs(p - N); pc = abs(p - NW)
                    pred = W if pa <= pb and pa <= pc else (N if pb <= pc else NW)
                else: # MED
                    pred = min(W, N) if NW >= max(W, N) else (max(W, N) if NW <= min(W, N) else (W + N - NW))
                diff = (index_map[y, x] - pred) % 256
                cand[x] = diff
                cand_sum += min(diff, 256 - diff)
            if cand_sum < min_sum:
                min_sum = cand_sum
                best_mode = mode
                best_line = cand
        filtered.append(best_mode)
        filtered.extend(best_line)
        
    # Bit packing if k <= 16
    packed = bytearray()
    if k <= 2:
        for y in range(h):
            row = filtered[y*(w+1)+1:(y+1)*(w+1)]
            packed.append(filtered[y*(w+1)]) # filter mode
            for x in range(0, w, 8):
                b = 0
                for i in range(8):
                    if x + i < w: b |= (int(row[x + i]) & 1) << (7 - i)
                packed.append(b)
    elif k <= 4:
        for y in range(h):
            row = filtered[y*(w+1)+1:(y+1)*(w+1)]
            packed.append(filtered[y*(w+1)])
            for x in range(0, w, 4):
                b = 0
                for i in range(4):
                    if x + i < w: b |= (int(row[x + i]) & 3) << (6 - i * 2)
                packed.append(b)
    elif k <= 16:
        for y in range(h):
            row = filtered[y*(w+1)+1:(y+1)*(w+1)]
            packed.append(filtered[y*(w+1)])
            for x in range(0, w, 2):
                p0 = int(row[x]) & 0x0F
                p1 = int(row[x+1]) & 0x0F if x + 1 < w else 0
                packed.append((p0 << 4) | p1)
    else:
        packed = filtered
        
    comp = zlib.compress(packed, level=9)
    total_sz = 24 + (k * ch) + len(comp)
    return total_sz

def compress_nlsd(arr, block_sz=16):
    """Non-Local Spatial Dictionary (NLSD): 2D tile matching + spatial dictionary."""
    h, w = arr.shape[:2]
    ch = arr.shape[2] if arr.ndim == 3 else 1
    num_bx = w // block_sz
    num_by = h // block_sz
    
    dict_blocks = {}
    tokens = bytearray()
    novel_pixels = bytearray()
    
    for by in range(num_by):
        for bx in range(num_bx):
            blk = arr[by*block_sz:(by+1)*block_sz, bx*block_sz:(bx+1)*block_sz]
            blk_bytes = blk.tobytes()
            
            if blk_bytes in dict_blocks:
                d_id = dict_blocks[blk_bytes]
                tokens.append(0) # Exact match
                tokens.extend(int(d_id).to_bytes(2, 'little'))
            else:
                # Check flips
                h_flip = np.fliplr(blk).tobytes()
                v_flip = np.flipud(blk).tobytes()
                if h_flip in dict_blocks:
                    tokens.append(1) # H-Flip match
                    tokens.extend(int(dict_blocks[h_flip]).to_bytes(2, 'little'))
                elif v_flip in dict_blocks:
                    tokens.append(2) # V-Flip match
                    tokens.extend(int(dict_blocks[v_flip]).to_bytes(2, 'little'))
                else:
                    tokens.append(3) # Novel block
                    d_id = len(dict_blocks)
                    if d_id < 65535:
                        dict_blocks[blk_bytes] = d_id
                    novel_pixels.extend(blk_bytes)
                    
    # Compress tokens and novel pixels
    comp_tokens = zlib.compress(tokens, level=9)
    comp_novel = zlib.compress(novel_pixels, level=9) if len(novel_pixels) > 0 else b''
    total_sz = 24 + 4 + len(comp_tokens) + len(comp_novel)
    return total_sz

def compress_rras(arr):
    """Recursive Residual Adaptive Spatial Mode (RRAS)."""
    h, w = arr.shape[:2]
    ch = arr.shape[2] if arr.ndim == 3 else 1
    
    # 1. Primary Residual R1
    r1 = np.zeros_like(arr)
    for y in range(h):
        for x in range(w):
            for c in range(ch):
                val = int(arr[y, x, c]) if ch > 1 else int(arr[y, x])
                W = int(arr[y, x-1, c]) if (x > 0 and ch > 1) else (int(arr[y, x-1]) if x > 0 else 0)
                N = int(arr[y-1, x, c]) if (y > 0 and ch > 1) else (int(arr[y-1, x]) if y > 0 else W)
                NW = int(arr[y-1, x-1, c]) if (x > 0 and y > 0 and ch > 1) else (int(arr[y-1, x-1]) if (x > 0 and y > 0) else W)
                p = min(W, N) if NW >= max(W, N) else (max(W, N) if NW <= min(W, N) else (W + N - NW))
                diff = (val - p) & 0xFF
                if ch > 1: r1[y, x, c] = diff
                else: r1[y, x] = diff
                
    # 2. Secondary Residual R2
    r2 = np.zeros_like(arr)
    for y in range(h):
        for x in range(w):
            for c in range(ch):
                val = int(r1[y, x, c]) if ch > 1 else int(r1[y, x])
                W = int(r1[y, x-1, c]) if (x > 0 and ch > 1) else (int(r1[y, x-1]) if x > 0 else 0)
                diff = (val - W) & 0xFF
                if ch > 1: r2[y, x, c] = diff
                else: r2[y, x] = diff
                
    sz_r1 = 24 + len(zlib.compress(r1.tobytes(), 9))
    sz_r2 = 24 + len(zlib.compress(r2.tobytes(), 9))
    return min(sz_r1, sz_r2)

def compress_continuous2d(arr):
    """Continuous 2D Spatial-Spectral Adaptive Mode (RGB & GCS)."""
    h, w = arr.shape[:2]
    ch = arr.shape[2] if arr.ndim == 3 else 1
    
    candidates = []
    # RGB
    candidates.append([arr[:, :, c] for c in range(ch)] if ch > 1 else [arr])
    # GCS if RGB
    if ch >= 3:
        g = arr[:, :, 1]
        r_diff = arr[:, :, 0] - g
        b_diff = arr[:, :, 2] - g
        if ch == 4:
            candidates.append([r_diff, g, b_diff, arr[:, :, 3]])
        else:
            candidates.append([r_diff, g, b_diff])
            
    best_sz = 10**12
    for planes in candidates:
        interleaved = bytearray()
        for y in range(h):
            best_mode = 0
            best_line = None
            min_sum = 10**12
            for mode in range(6):
                line = bytearray(w * ch)
                line_sum = 0
                for x in range(w):
                    for c_idx in range(ch):
                        c_plane = planes[c_idx]
                        W = int(c_plane[y, x - 1]) if x > 0 else 0
                        N = int(c_plane[y - 1, x]) if y > 0 else W
                        NW = int(c_plane[y - 1, x - 1]) if (x > 0 and y > 0) else W
                        if mode == 0: pred = 0
                        elif mode == 1: pred = W
                        elif mode == 2: pred = N
                        elif mode == 3: pred = (W + N) >> 1
                        elif mode == 4:
                            p = W + N - NW
                            pa = abs(p - W); pb = abs(p - N); pc = abs(p - NW)
                            pred = W if pa <= pb and pa <= pc else (N if pb <= pc else NW)
                        else: # MED
                            pred = min(W, N) if NW >= max(W, N) else (max(W, N) if NW <= min(W, N) else (W + N - NW))
                        diff = (int(c_plane[y, x]) - pred) & 0xFF
                        line[x * ch + c_idx] = diff
                        line_sum += min(diff, 256 - diff)
                if line_sum < min_sum:
                    min_sum = line_sum
                    best_mode = mode
                    best_line = line
            interleaved.append(best_mode)
            interleaved.extend(best_line)
            
        c = zlib.compressobj(level=9, strategy=zlib.Z_FILTERED)
        out = c.compress(interleaved) + c.flush()
        sz = 24 + len(out)
        if sz < best_sz:
            best_sz = sz
            
    return best_sz

def benchmark_image(path):
    img = Image.open(path)
    arr = np.array(img, dtype=np.uint8)
    name = os.path.basename(path)
    raw_size = arr.size
    png_size = os.path.getsize(path)
    
    import io
    buf = io.BytesIO()
    img.save(buf, format='WEBP', lossless=True, quality=100, method=6)
    webp_size = buf.tell()
    
    # Evaluate candidate pipelines
    options = {}
    
    # Palette
    pal_sz = compress_palette(arr)
    if pal_sz: options['PALETTE'] = pal_sz
    
    # NLSD (16x16 & 8x8)
    nlsd_16 = compress_nlsd(arr, block_sz=16)
    options['NLSD-16'] = nlsd_16
    nlsd_8 = compress_nlsd(arr, block_sz=8)
    options['NLSD-8'] = nlsd_8
    
    # RRAS (Recursive residuals)
    rras_sz = compress_rras(arr)
    options['RRAS'] = rras_sz
    
    # Continuous 2D
    c2d_sz = compress_continuous2d(arr)
    options['C2D'] = c2d_sz
    
    best_mode = min(options, key=options.get)
    best_sz = options[best_mode]
    
    return {
        'name': name,
        'raw': raw_size,
        'png': png_size,
        'webp': webp_size,
        'dmc3': best_sz,
        'mode': best_mode,
        'vs_png': ((png_size - best_sz) / png_size) * 100.0,
        'vs_webp': ((webp_size - best_sz) / webp_size) * 100.0,
    }

def main():
    print("=" * 110)
    print("DMC 3.0 MULTI-PIPELINE RESEARCH BENCHMARK (24 IMAGES)")
    print("=" * 110)
    print(f"{'Image Name':<28} | {'Raw':>8} | {'PNG':>8} | {'WebP':>8} | {'DMC 3.0':>8} | {'Best Mode':<8} | {'vs PNG':>7} | {'vs WebP':>7}")
    print("-" * 110)
    
    tot_raw, tot_png, tot_webp, tot_dmc3 = 0, 0, 0, 0
    
    files = sorted(glob.glob(os.path.join(DATASET_DIR, "*.png")))
    for f in files:
        res = benchmark_image(f)
        tot_raw += res['raw']
        tot_png += res['png']
        tot_webp += res['webp']
        tot_dmc3 += res['dmc3']
        
        print(f"{res['name']:<28} | {res['raw']:>8,d} | {res['png']:>8,d} | {res['webp']:>8,d} | {res['dmc3']:>8,d} | {res['mode']:<8} | {res['vs_png']:>6.1f}% | {res['vs_webp']:>6.1f}%")
        
    print("-" * 110)
    total_gain_png = ((tot_png - tot_dmc3) / tot_png) * 100.0
    total_gain_webp = ((tot_webp - tot_dmc3) / tot_webp) * 100.0
    print(f"{'AGGREGATE TOTAL':<28} | {tot_raw:>8,d} | {tot_png:>8,d} | {tot_webp:>8,d} | {tot_dmc3:>8,d} | {'ADAPTIVE':<8} | {total_gain_png:>6.1f}% | {total_gain_webp:>6.1f}%")
    print("=" * 110)
    print(f"DMC 3.0 Aggregate Compression Ratio: {tot_raw / tot_dmc3:.2f}x ({(1.0 - tot_dmc3/tot_raw)*100:.2f}% reduction)")
    print(f"PNG Aggregate Compression Ratio:     {tot_raw / tot_png:.2f}x ({(1.0 - tot_png/tot_raw)*100:.2f}% reduction)")
    print(f"WebP Aggregate Compression Ratio:    {tot_raw / tot_webp:.2f}x ({(1.0 - tot_webp/tot_raw)*100:.2f}% reduction)")
    print("=" * 110)

if __name__ == '__main__':
    main()

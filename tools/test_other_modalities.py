#!/usr/bin/env python3
"""
Evaluation of Dynamic Multidimensional Compression (DMC) principles on Non-Image Data:
1. Tabular / Financial / IoT Records (Cross-column + temporal relationships)
2. Multi-channel Time-Series / Sensor / Audio Waveforms (Cross-channel + recursive residuals)
3. 3D Scientific Tensors / Physics Simulation Grids (3D spatial finite-difference relationships)
"""

import math
import zlib
import numpy as np

def evaluate_tabular():
    print("\n--- 1. TABULAR & IOT SENSOR DATA COMPRESSION ---")
    # Generate 5,000 rows of 5 correlated sensor/financial metrics:
    # Col 0: Timestamp (regular increment + small jitter)
    # Col 1: Base pressure (smooth random walk)
    # Col 2: High pressure (Base + offset)
    # Col 3: Low pressure (Base - offset)
    # Col 4: Temperature (linearly coupled with pressure + cyclic variation)
    np.random.seed(42)
    n_rows = 5000
    
    t = np.arange(n_rows, dtype=np.int32)
    base_walk = np.cumsum(np.random.randint(-3, 4, size=n_rows)).astype(np.int32) + 10000
    noise_h = np.random.randint(5, 50, size=n_rows, dtype=np.int32)
    noise_l = np.random.randint(5, 50, size=n_rows, dtype=np.int32)
    high = base_walk + noise_h
    low = base_walk - noise_l
    temp = ((base_walk - 10000) * 0.4 + 2500 + np.sin(np.linspace(0, 50, n_rows)) * 100).astype(np.int32)
    
    table = np.column_stack([t, base_walk, high, low, temp]) # shape (5000, 5) int32
    raw_bytes = table.tobytes()
    raw_sz = len(raw_bytes)
    
    # Baseline 1: Standard Deflate on row-major tabular bytes
    base_comp = zlib.compress(raw_bytes, level=9)
    base_sz = len(base_comp)
    
    # Method A: Column-major grouping (Standard columnar layout e.g. Parquet)
    col_bytes = table.T.tobytes()
    col_comp = zlib.compress(col_bytes, level=9)
    col_sz = len(col_comp)
    
    # Method B: DMC 1D Temporal Delta along each column
    delta_1d = np.zeros_like(table)
    delta_1d[0, :] = table[0, :]
    delta_1d[1:, :] = table[1:, :] - table[:-1, :]
    comp_delta1d = zlib.compress(delta_1d.T.tobytes(), level=9)
    delta1d_sz = len(comp_delta1d)
    
    # Method C: DMC Recursive Residual (Delta-of-Delta / 2nd order acceleration)
    delta_2d = np.zeros_like(delta_1d)
    delta_2d[:2, :] = delta_1d[:2, :]
    delta_2d[2:, :] = delta_1d[2:, :] - delta_1d[1:-1, :]
    comp_delta2d = zlib.compress(delta_2d.T.tobytes(), level=9)
    delta2d_sz = len(comp_delta2d)
    
    # Method D: DMC Dynamic Cross-Column Unimodular Spectral Predictor
    # Col 0: dt = t[i] - t[i-1] (regular time increment)
    # Col 1: d_base = base[i] - base[i-1]
    # Col 2: residual_high = high[i] - base[i] (cross-column correlation!)
    # Col 3: residual_low = base[i] - low[i] (cross-column correlation!)
    # Col 4: residual_temp = temp[i] - (temp[i-1] + alpha * d_base)
    cross_col = np.zeros_like(table)
    cross_col[:, 0] = delta_2d[:, 0] # timestamp delta-of-delta
    cross_col[:, 1] = delta_1d[:, 1] # base pressure delta
    cross_col[:, 2] = table[:, 2] - table[:, 1] # High - Base (positive spread)
    cross_col[:, 3] = table[:, 1] - table[:, 3] # Base - Low (positive spread)
    # Predict temp from base change
    temp_pred = table[:-1, 4] + ((delta_1d[1:, 1] * 4) // 10)
    cross_col[0, 4] = table[0, 4]
    cross_col[1:, 4] = table[1:, 4] - temp_pred
    
    comp_cross = zlib.compress(cross_col.T.tobytes(), level=9)
    cross_sz = len(comp_cross)
    
    print(f"  Raw Tabular Data:             {raw_sz:7,d} B (1.00x)")
    print(f"  Standard Row-major Gzip:      {base_sz:7,d} B ({raw_sz/base_sz:.2f}x)")
    print(f"  Columnar Layout (Parquet):    {col_sz:7,d} B ({raw_sz/col_sz:.2f}x, {-(col_sz - base_sz)/base_sz*100:+.1f}% vs Row-Gzip)")
    print(f"  DMC 1D Columnar Delta:        {delta1d_sz:7,d} B ({raw_sz/delta1d_sz:.2f}x, {-(delta1d_sz - base_sz)/base_sz*100:+.1f}% vs Row-Gzip)")
    print(f"  DMC Recursive Residual (2nd): {delta2d_sz:7,d} B ({raw_sz/delta2d_sz:.2f}x, {-(delta2d_sz - base_sz)/base_sz*100:+.1f}% vs Row-Gzip)")
    print(f"  DMC Cross-Column Predictive:  {cross_sz:7,d} B ({raw_sz/cross_sz:.2f}x, {-(cross_sz - base_sz)/base_sz*100:+.1f}% vs Row-Gzip)")
    return {
        "raw": raw_sz, "row_gzip": base_sz, "columnar": col_sz,
        "delta1d": delta1d_sz, "delta2d": delta2d_sz, "cross_col": cross_sz
    }

def evaluate_time_series_audio():
    print("\n--- 2. MULTI-CHANNEL TIME-SERIES / AUDIO (STEREO PCM) ---")
    # Simulate 44.1 kHz 16-bit stereo audio with high inter-channel correlation and acoustic resonance
    sr = 44100
    duration = 2.0
    n_samples = int(sr * duration)
    t = np.linspace(0, duration, n_samples)
    
    # Sound source: sum of harmonics with envelope
    env = np.exp(-t * 1.5)
    f0 = 220.0 # A3
    signal = (0.6 * np.sin(2 * np.pi * f0 * t) +
              0.3 * np.sin(2 * np.pi * 2 * f0 * t) +
              0.15 * np.sin(2 * np.pi * 3 * f0 * t)) * env * 25000.0
              
    # Left and Right with slight stereo pan/delay
    left = signal.astype(np.int16)
    pan_factor = 0.92
    right = (signal * pan_factor + np.random.normal(0, 15, n_samples)).astype(np.int16)
    
    pcm = np.column_stack([left, right]) # shape (n_samples, 2)
    raw_bytes = pcm.tobytes()
    raw_sz = len(raw_bytes)
    
    # Standard Gzip
    base_comp = zlib.compress(raw_bytes, level=9)
    base_sz = len(base_comp)
    
    # DMC Spatial-Spectral: Mid-Side Unimodular Transformation (like GCS for stereo)
    # M = (L + R) >> 1, S = L - R (reversible integer transform)
    mid = ((left.astype(np.int32) + right.astype(np.int32)) >> 1).astype(np.int16)
    side = (left.astype(np.int32) - right.astype(np.int32)).astype(np.int16)
    ms_pcm = np.column_stack([mid, side])
    ms_comp = zlib.compress(ms_pcm.tobytes(), level=9)
    ms_sz = len(ms_comp)
    
    # DMC Recursive Residual on Mid-Side (2nd order linear prediction)
    def lpc2_residual(series):
        res = np.zeros_like(series)
        res[0] = series[0]
        res[1] = series[1] - series[0]
        for i in range(2, len(series)):
            p = 2 * int(series[i-1]) - int(series[i-2]) # 2nd order extrapolation
            diff = int(series[i]) - p
            # wrap to int16 range
            res[i] = np.int16((diff + 32768) % 65536 - 32768)
        return res
        
    ms_r2 = np.column_stack([lpc2_residual(mid), lpc2_residual(side)])
    comp_dmc_audio = zlib.compress(ms_r2.tobytes(), level=9)
    dmc_audio_sz = len(comp_dmc_audio)
    
    print(f"  Raw Stereo 16-bit PCM:        {raw_sz:7,d} B (1.00x)")
    print(f"  Standard Deflate/Gzip:        {base_sz:7,d} B ({raw_sz/base_sz:.2f}x)")
    print(f"  DMC Mid-Side (Spectral):      {ms_sz:7,d} B ({raw_sz/ms_sz:.2f}x, {-(ms_sz - base_sz)/base_sz*100:+.1f}% vs Gzip)")
    print(f"  DMC MS + Recursive Residual:  {dmc_audio_sz:7,d} B ({raw_sz/dmc_audio_sz:.2f}x, {-(dmc_audio_sz - base_sz)/base_sz*100:+.1f}% vs Gzip)")
    return {"raw": raw_sz, "gzip": base_sz, "ms": ms_sz, "dmc_ms_rrc": dmc_audio_sz}

def evaluate_3d_tensor():
    print("\n--- 3. 3D SCIENTIFIC TENSOR / SIMULATION GRID ---")
    # 64 x 64 x 64 volumetric temperature grid
    dim = 64
    x = np.linspace(-3, 3, dim)
    y = np.linspace(-3, 3, dim)
    z = np.linspace(-3, 3, dim)
    X, Y, Z = np.meshgrid(x, y, z, indexing='ij')
    
    # Gaussian thermal core with spherical harmonic perturbations
    field = 5000.0 * np.exp(-(X**2 + Y**2 + Z**2) / 4.0) + 500.0 * np.sin(2 * X) * np.cos(2 * Y)
    tensor = field.astype(np.int16)
    raw_bytes = tensor.tobytes()
    raw_sz = len(raw_bytes)
    
    base_comp = zlib.compress(raw_bytes, level=9)
    base_sz = len(base_comp)
    
    # 1D Delta along flattened order
    d1 = np.diff(tensor.flatten(), prepend=tensor.flatten()[0]).astype(np.int16)
    d1_sz = len(zlib.compress(d1.tobytes(), level=9))
    
    # 3D Multidimensional Gradient Predictor:
    # Predict T(x, y, z) from (T(x-1,y,z) + T(x,y-1,z) + T(x,y,z-1)) - (T(x-1,y-1,z) + ...)
    r3d = np.zeros_like(tensor)
    for ix in range(dim):
        for iy in range(dim):
            for iz in range(dim):
                val = int(tensor[ix, iy, iz])
                px = int(tensor[ix-1, iy, iz]) if ix > 0 else 0
                py = int(tensor[ix, iy-1, iz]) if iy > 0 else 0
                pz = int(tensor[ix, iy, iz-1]) if iz > 0 else 0
                # 3D tri-linear predictor
                num_neighbors = (1 if ix > 0 else 0) + (1 if iy > 0 else 0) + (1 if iz > 0 else 0)
                pred = (px + py + pz) // num_neighbors if num_neighbors > 0 else 0
                diff = (val - pred + 32768) % 65536 - 32768
                r3d[ix, iy, iz] = np.int16(diff)
                
    dmc_3d_sz = len(zlib.compress(r3d.tobytes(), level=9))
    
    print(f"  Raw 3D Tensor (64x64x64):     {raw_sz:7,d} B (1.00x)")
    print(f"  Standard Deflate/Gzip:        {base_sz:7,d} B ({raw_sz/base_sz:.2f}x)")
    print(f"  Flattened 1D Delta:           {d1_sz:7,d} B ({raw_sz/d1_sz:.2f}x, {-(d1_sz - base_sz)/base_sz*100:+.1f}% vs Gzip)")
    print(f"  DMC 3D Multidimensional Diff: {dmc_3d_sz:7,d} B ({raw_sz/dmc_3d_sz:.2f}x, {-(dmc_3d_sz - base_sz)/base_sz*100:+.1f}% vs Gzip)")
    return {"raw": raw_sz, "gzip": base_sz, "d1": d1_sz, "dmc_3d": dmc_3d_sz}

if __name__ == "__main__":
    t_res = evaluate_tabular()
    a_res = evaluate_time_series_audio()
    s_res = evaluate_3d_tensor()


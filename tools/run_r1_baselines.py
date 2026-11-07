#!/usr/bin/env python3
import os
import subprocess
import time
import zstandard as zstd

def measure_baselines(file_path):
    raw_size = os.path.getsize(file_path)
    base_name = os.path.basename(file_path)
    
    # 1. 7z -mx9
    p_7z = f"/tmp/bench_{base_name}.7z"
    if os.path.exists(p_7z): os.remove(p_7z)
    subprocess.run(["7z", "a", "-mx9", p_7z, file_path], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    sz_7z = os.path.getsize(p_7z) if os.path.exists(p_7z) else 0

    # 2. XZ -9e
    p_xz = f"/tmp/bench_{base_name}.xz"
    if os.path.exists(p_xz): os.remove(p_xz)
    subprocess.run(["7z", "a", "-txz", "-mx9", p_xz, file_path], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    sz_xz = os.path.getsize(p_xz) if os.path.exists(p_xz) else 0

    # 3. Zstd --ultra -22 --long
    raw_data = open(file_path, "rb").read()
    params = zstd.ZstdCompressionParameters.from_level(22, window_log=27)
    comp_zstd = zstd.ZstdCompressor(compression_params=params).compress(raw_data)
    sz_zstd = len(comp_zstd)

    return {
        "file": base_name,
        "raw_size": raw_size,
        "7z": sz_7z,
        "xz": sz_xz,
        "zstd": sz_zstd
    }

def main():
    cant_files = [
        "benchmarks/r1_gate/bible.txt",
        "benchmarks/r1_gate/world192.txt",
        "benchmarks/r1_gate/E.coli"
    ]
    silesia_files = [os.path.join("benchmarks/r1_gate/silesia", f) for f in sorted(os.listdir("benchmarks/r1_gate/silesia")) if not f.startswith(".")]

    print(f"{'Corpus / File':<20} | {'Raw':>10} | {'7z -mx9':>10} | {'XZ -9e':>10} | {'Zstd -22':>10}")
    print("-" * 75)

    all_raw = 0
    all_7z = 0
    all_xz = 0
    all_zstd = 0

    for f in cant_files + silesia_files:
        res = measure_baselines(f)
        all_raw += res["raw_size"]
        all_7z += res["7z"]
        all_xz += res["xz"]
        all_zstd += res["zstd"]
        print(f"{res['file']:<20} | {res['raw_size']:>10} | {res['7z']:>10} | {res['xz']:>10} | {res['zstd']:>10}")

    print("-" * 75)
    print(f"{'TOTAL':<20} | {all_raw:>10} | {all_7z:>10} | {all_xz:>10} | {all_zstd:>10}")

if __name__ == "__main__":
    main()


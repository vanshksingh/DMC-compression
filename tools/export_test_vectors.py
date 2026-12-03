#!/usr/bin/env python3
"""
DMC 5.0 Public Test Vector Generator.
Exports exactly 50 canonical test vectors covering all 8 domains plus rigorous boundary/edge inputs.
For each vector, exports:
- <id>_<name>.raw: exact uncompressed bytes
- <id>_<name>.dmc: DMC 5.0 compressed archive
- <id>_<name>.sha256: SHA-256 checksums of original and compressed archive
Also generates test_vectors/MANIFEST.json with full verification metadata.
"""

import hashlib
import json
import os
import shutil
import subprocess
import sys

OUTPUT_DIR = "test_vectors"
DMC_BIN = "./dmc"
MAX_VECTOR_RAW_SIZE = 3 * 1024 * 1024  # Max 3 MB per vector to keep git repo nimble

def make_edge_cases():
    import random
    rng = random.Random(20261107)
    edges = [
        ("edge_01_empty_0b", b""),
        ("edge_02_single_zero_1b", b"\x00"),
        ("edge_03_single_byte_1b", b"\x42"),
        ("edge_04_two_bytes_2b", b"\x12\x34"),
        ("edge_05_three_bytes_3b", b"\xAA\xBB\xCC"),
        ("edge_06_fifteen_bytes_15b", bytes(range(15))),
        ("edge_07_sixteen_bytes_16b", bytes(range(16))),
        ("edge_08_seventeen_bytes_17b", bytes(range(17))),
        ("edge_09_zeros_16kb", b"\x00" * 16384),
        ("edge_10_ones_16kb", b"\xFF" * 16384),
        ("edge_11_byte_ramp_64kb", bytes(i % 256 for i in range(65536))),
        ("edge_12_alternating_32kb", bytes([0xAA, 0x55] * 16384)),
        ("edge_13_ascii_lorem_4kb", (b"Lorem ipsum dolor sit amet, consectetur adipiscing elit. " * 75)[:4096]),
        ("edge_14_powers_of_two_8kb", bytes((1 << (i % 8)) for i in range(8192))),
        ("edge_15_prime_length_32771b", bytes(rng.getrandbits(8) for _ in range(32771))),
        ("edge_16_chunk_boundary_minus_1_65535b", bytes(i % 251 for i in range(65535))),
        ("edge_17_chunk_boundary_exact_65536b", bytes(i % 251 for i in range(65536))),
        ("edge_18_chunk_boundary_plus_1_65537b", bytes(i % 251 for i in range(65537))),
        ("edge_19_fibonacci_sequence_256b", bytes(int(round(((1+5**0.5)/2)**(n%12)/5**0.5)) % 256 for n in range(256))),
        ("edge_20_pseudo_random_noise_64kb", bytes(rng.getrandbits(8) for _ in range(65536))),
        ("edge_21_repeated_pattern_abab_16kb", b"ABABABAB" * 2048),
    ]
    return edges

def sha256_file(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        while chunk := f.read(65536):
            h.update(chunk)
    return h.hexdigest()

def main():
    if os.path.exists(OUTPUT_DIR):
        shutil.rmtree(OUTPUT_DIR)
    os.makedirs(OUTPUT_DIR, exist_ok=True)
    
    # 1. Collect candidate files from real_datasets
    candidates = []
    
    domain_map = [
        ("audio", "real_datasets/audio"),
        ("images", "real_datasets/images"),
        ("meshes", "real_datasets/meshes"),
        ("gcode", "real_datasets/gcode"),
        ("tabular", "real_datasets/tabular"),
        ("numeric", "real_datasets/numeric"),
        ("pointclouds", "real_datasets/pointclouds"),
        ("generic", "real_datasets/generic"),
    ]
    
    for d_name, d_dir in domain_map:
        if os.path.exists(d_dir):
            files = sorted(os.listdir(d_dir))
            picked = []
            for f in files:
                p = os.path.join(d_dir, f)
                if os.path.isfile(p) and os.path.getsize(p) <= MAX_VECTOR_RAW_SIZE:
                    picked.append(p)
            # Pick up to 4 per domain
            for p in picked[:4]:
                candidates.append((d_name, p))
                
    # 32 candidates from domains + 18 edge cases = exactly 50 total test vectors
    edge_cases = make_edge_cases()
    assert len(candidates) + len(edge_cases) == 50, f"Expected 50 vectors, got {len(candidates)} domain + {len(edge_cases)} edge = {len(candidates)+len(edge_cases)}"
    
    manifest_records = []
    
    print(f"Generating 50 public test vectors in {OUTPUT_DIR}/...")
    
    vector_idx = 1
    
    # Process domain files
    for domain, file_path in candidates:
        fname = os.path.basename(file_path)
        base_id = f"vec_{vector_idx:02d}_{domain}_{fname}"
        raw_dest = os.path.join(OUTPUT_DIR, f"{base_id}.raw")
        dmc_dest = os.path.join(OUTPUT_DIR, f"{base_id}.dmc")
        sha_dest = os.path.join(OUTPUT_DIR, f"{base_id}.sha256")
        
        # Copy raw file
        shutil.copyfile(file_path, raw_dest)
        
        # Compress with DMC 5.0
        p = subprocess.run([DMC_BIN, "compress", raw_dest, dmc_dest], stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        if p.returncode != 0:
            print(f"Error compressing {file_path}: {p.stderr.decode()}")
            sys.exit(1)
            
        # Verify decompression
        recon_dest = f"/tmp/verify_{base_id}.recon"
        p_dec = subprocess.run([DMC_BIN, "decompress", dmc_dest, recon_dest], stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        if p_dec.returncode != 0:
            print(f"Error decompressing {dmc_dest}: {p_dec.stderr.decode()}")
            sys.exit(1)
            
        with open(raw_dest, "rb") as f1, open(recon_dest, "rb") as f2:
            assert f1.read() == f2.read(), f"Lossless verification failed for {base_id}!"
            
        if os.path.exists(recon_dest):
            os.remove(recon_dest)
            
        raw_sha = sha256_file(raw_dest)
        dmc_sha = sha256_file(dmc_dest)
        raw_size = os.path.getsize(raw_dest)
        dmc_size = os.path.getsize(dmc_dest)
        
        with open(sha_dest, "w") as f:
            f.write(f"{raw_sha}  {os.path.basename(raw_dest)}\n")
            f.write(f"{dmc_sha}  {os.path.basename(dmc_dest)}\n")
            
        manifest_records.append({
            "vector_id": vector_idx,
            "domain": domain,
            "source_file": file_path,
            "raw_name": os.path.basename(raw_dest),
            "dmc_name": os.path.basename(dmc_dest),
            "raw_size": raw_size,
            "dmc_size": dmc_size,
            "ratio": round(raw_size / dmc_size, 4) if dmc_size > 0 else 1.0,
            "raw_sha256": raw_sha,
            "dmc_sha256": dmc_sha,
        })
        print(f"  [{vector_idx:02d}/50] OK: {base_id} ({raw_size} -> {dmc_size} bytes, {raw_size/dmc_size:.2f}x)")
        vector_idx += 1

    # Process edge cases
    for name, data in edge_cases:
        base_id = f"vec_{vector_idx:02d}_{name}"
        raw_dest = os.path.join(OUTPUT_DIR, f"{base_id}.raw")
        dmc_dest = os.path.join(OUTPUT_DIR, f"{base_id}.dmc")
        sha_dest = os.path.join(OUTPUT_DIR, f"{base_id}.sha256")
        
        with open(raw_dest, "wb") as f:
            f.write(data)
            
        p = subprocess.run([DMC_BIN, "compress", raw_dest, dmc_dest], stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        if p.returncode != 0:
            print(f"Error compressing edge case {name}: {p.stderr.decode()}")
            sys.exit(1)
            
        recon_dest = f"/tmp/verify_{base_id}.recon"
        p_dec = subprocess.run([DMC_BIN, "decompress", dmc_dest, recon_dest], stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        if p_dec.returncode != 0:
            print(f"Error decompressing edge case {dmc_dest}: {p_dec.stderr.decode()}")
            sys.exit(1)
            
        with open(raw_dest, "rb") as f1, open(recon_dest, "rb") as f2:
            assert f1.read() == f2.read(), f"Lossless verification failed for edge case {base_id}!"
            
        if os.path.exists(recon_dest):
            os.remove(recon_dest)
            
        raw_sha = sha256_file(raw_dest)
        dmc_sha = sha256_file(dmc_dest)
        raw_size = os.path.getsize(raw_dest)
        dmc_size = os.path.getsize(dmc_dest)
        
        with open(sha_dest, "w") as f:
            f.write(f"{raw_sha}  {os.path.basename(raw_dest)}\n")
            f.write(f"{dmc_sha}  {os.path.basename(dmc_dest)}\n")
            
        manifest_records.append({
            "vector_id": vector_idx,
            "domain": "edge_case",
            "source_file": "synthetic_edge_case",
            "raw_name": os.path.basename(raw_dest),
            "dmc_name": os.path.basename(dmc_dest),
            "raw_size": raw_size,
            "dmc_size": dmc_size,
            "ratio": round(raw_size / dmc_size, 4) if dmc_size > 0 else 1.0,
            "raw_sha256": raw_sha,
            "dmc_sha256": dmc_sha,
        })
        ratio_str = f"{raw_size/dmc_size:.2f}x" if dmc_size > 0 else "N/A"
        print(f"  [{vector_idx:02d}/50] OK: {base_id} ({raw_size} -> {dmc_size} bytes, {ratio_str})")
        vector_idx += 1

    manifest_path = os.path.join(OUTPUT_DIR, "MANIFEST.json")
    with open(manifest_path, "w") as f:
        json.dump({"total_vectors": len(manifest_records), "vectors": manifest_records}, f, indent=2)
        
    print(f"\nAll {len(manifest_records)} public test vectors successfully generated and verified in {OUTPUT_DIR}/!")
    print(f"Manifest written to {manifest_path}")

if __name__ == "__main__":
    main()

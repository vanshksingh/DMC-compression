#!/usr/bin/env python3
"""
DMC 6.0 Blind Manifest Generator
Constructs a frozen 800-file BLIND manifest across 4 arenas:
1. Meshes: 200 authentic Voron CAD STL models
2. Audio: 200 authentic ESC-50 44.1kHz acoustic WAV recordings
3. Tabular: 200 authentic Rdatasets empirical datasets (>= 500 rows)
4. G-code: 200 authentic LinuxCNC & TinyG toolpath/macro files (for complete loss reporting)
"""

import json
import hashlib
import csv
import urllib.request
import os

def main():
    print("Generating official DMC 6.0 Blind Manifest...")
    manifest = []
    file_id = 1

    # 1. 200 CAD STL Meshes (Already verified authentic CAD from VoronDesign)
    mesh_dir = "blind_datasets/meshes"
    mesh_files = sorted(os.listdir(mesh_dir))[:200]
    for fn in mesh_files:
        path = os.path.join(mesh_dir, fn)
        manifest.append({
            "id": file_id,
            "arena": "meshes",
            "domain": "mesh",
            "rel_path": path,
            "filename": fn,
            "url": f"local:{path}"
        })
        file_id += 1

    # 2. 200 Audio WAV files (ESC-50 acoustic recordings)
    with open("/tmp/esc50.csv") as f:
        reader = csv.DictReader(f)
        esc_rows = list(reader)
    # Take first 200 diverse acoustic samples
    esc_samples = esc_rows[:200]
    for row in esc_samples:
        fn = row["filename"]
        url = f"https://raw.githubusercontent.com/karolpiczak/ESC-50/master/audio/{fn}"
        dest_path = f"blind_datasets/audio/{fn}"
        manifest.append({
            "id": file_id,
            "arena": "audio",
            "domain": "audio",
            "rel_path": dest_path,
            "filename": fn,
            "url": url,
            "category": row["category"]
        })
        file_id += 1

    # 3. 200 Tabular CSV datasets (>= 500 rows from Rdatasets)
    with open("/tmp/rdatasets.csv") as f:
        reader = csv.DictReader(f)
        rdata_rows = list(reader)
    large_tables = [r for r in rdata_rows if int(r.get("Rows", 0)) >= 500][:200]
    for row in large_tables:
        pkg = row["Package"]
        ds = row["Item"]
        fn = f"{pkg}_{ds}.csv"
        url = f"https://raw.githubusercontent.com/vincentarelbundock/Rdatasets/master/csv/{pkg}/{ds}.csv"
        dest_path = f"blind_datasets/tabular/{fn}"
        manifest.append({
            "id": file_id,
            "arena": "tabular",
            "domain": "tabular",
            "rel_path": dest_path,
            "filename": fn,
            "url": url,
            "rows": int(row["Rows"]),
            "cols": int(row["Cols"])
        })
        file_id += 1

    # 4. 200 G-code files (LinuxCNC & TinyG, for transparent loss reporting)
    gcode_dir = "blind_datasets/gcode"
    gcode_files = sorted(os.listdir(gcode_dir))[:200]
    for fn in gcode_files:
        path = os.path.join(gcode_dir, fn)
        manifest.append({
            "id": file_id,
            "arena": "gcode",
            "domain": "gcode",
            "rel_path": path,
            "filename": fn,
            "url": f"local:{path}"
        })
        file_id += 1

    manifest_path = "manifests/manifest_blind.json"
    manifest_bytes = json.dumps(manifest, indent=2).encode("utf-8")
    with open(manifest_path, "wb") as f:
        f.write(manifest_bytes)

    manifest_sha = hashlib.sha256(manifest_bytes).hexdigest()
    print(f"Generated {len(manifest)} items in {manifest_path}")
    print(f"Manifest SHA-256: {manifest_sha}")

    with open("manifests/manifest_blind_sha256.txt", "w") as f:
        f.write(f"{manifest_sha}  {manifest_path}\n")

if __name__ == "__main__":
    main()


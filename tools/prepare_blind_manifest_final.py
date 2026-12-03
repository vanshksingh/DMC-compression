#!/usr/bin/env python3
"""
Generates the final frozen 800-file BLIND manifest from verified on-disk files.
200 files per arena: meshes, audio, tabular, gcode.
"""

import json
import hashlib
import os

def main():
    arenas = [
        ("meshes", "mesh", "blind_datasets/meshes"),
        ("audio", "audio", "blind_datasets/audio"),
        ("tabular", "tabular", "blind_datasets/tabular"),
        ("gcode", "gcode", "blind_datasets/gcode"),
    ]

    manifest = []
    file_id = 1

    for arena_name, domain, directory in arenas:
        all_files = sorted([f for f in os.listdir(directory) if not f.startswith(".") and os.path.isfile(os.path.join(directory, f))])
        # Filter files with size > 0
        valid_files = [f for f in all_files if os.path.getsize(os.path.join(directory, f)) > 0][:200]
        assert len(valid_files) == 200, f"Arena {arena_name} only has {len(valid_files)} valid files, need 200!"

        for fn in valid_files:
            rel_path = os.path.join(directory, fn)
            manifest.append({
                "id": file_id,
                "arena": arena_name,
                "domain": domain,
                "rel_path": rel_path,
                "filename": fn,
                "raw_size": os.path.getsize(rel_path)
            })
            file_id += 1

    manifest_path = "manifests/manifest_blind.json"
    manifest_bytes = json.dumps(manifest, indent=2).encode("utf-8")
    with open(manifest_path, "wb") as f:
        f.write(manifest_bytes)

    manifest_sha = hashlib.sha256(manifest_bytes).hexdigest()
    print(f"Generated {len(manifest)} items across 4 arenas ({len(manifest)//4} each).")
    print(f"Manifest SHA-256: {manifest_sha}")

    with open("manifests/manifest_blind_sha256.txt", "w") as f:
        f.write(f"{manifest_sha}  {manifest_path}\n")

if __name__ == "__main__":
    main()


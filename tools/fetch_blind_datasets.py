#!/usr/bin/env python3
"""
Downloads any missing blind files defined in manifests/manifest_blind.json.
Uses concurrent workers and retries for robust fetching.
"""

import json
import os
import subprocess
import concurrent.futures

def download_file(item):
    rel_path = item["rel_path"]
    url = item.get("url", "")
    
    if os.path.exists(rel_path) and os.path.getsize(rel_path) > 0:
        return True
    
    if url.startswith("local:"):
        return os.path.exists(rel_path)
    
    os.makedirs(os.path.dirname(rel_path), exist_ok=True)
    
    # Use curl with retry and max time
    cmd = ["curl", "-s", "-L", "--retry", "3", "--max-time", "15", url, "-o", rel_path]
    p = subprocess.run(cmd, capture_output=True)
    return p.returncode == 0 and os.path.exists(rel_path) and os.path.getsize(rel_path) > 0

def main():
    manifest_path = "manifests/manifest_blind.json"
    with open(manifest_path, "r") as f:
        manifest = json.load(f)

    to_download = [item for item in manifest if not (os.path.exists(item["rel_path"]) and os.path.getsize(item["rel_path"]) > 0)]
    print(f"Total manifest files: {len(manifest)}. Files to fetch: {len(to_download)}")

    if not to_download:
        print("All blind files are already present on disk!")
        return

    print("Fetching files using 16 parallel workers...")
    success = 0
    with concurrent.futures.ThreadPoolExecutor(max_workers=16) as pool:
        futures = {pool.submit(download_file, item): item for item in to_download}
        done = 0
        for future in concurrent.futures.as_completed(futures):
            item = futures[future]
            done += 1
            if future.result():
                success += 1
            if done % 20 == 0 or done == len(to_download):
                print(f"  [{done:3d}/{len(to_download)}] fetched ({success} successful)")

    print(f"Finished downloading {success} / {len(to_download)} files.")

if __name__ == "__main__":
    main()

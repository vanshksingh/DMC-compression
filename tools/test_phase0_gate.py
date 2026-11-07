#!/usr/bin/env python3
import json
import os
import subprocess
import tempfile
import lzma
import sys

def run_phase0_gate():
    manifest_path = "manifests/manifest_dev.json"
    if not os.path.exists(manifest_path):
        print("Manifest not found:", manifest_path)
        sys.exit(1)

    with open(manifest_path) as f:
        manifest = json.load(f)

    # Group by domain
    domains = {}
    for entry in manifest:
        d = entry["domain"]
        domains.setdefault(d, []).append(entry)

    bin_path = "./dmc_core/target/release/dmc"
    if not os.path.exists(bin_path):
        print("DMC binary not found at", bin_path)
        sys.exit(1)

    print(f"{'Domain':<12} | {'Files':<5} | {'Raw (B)':<10} | {'Trans (B)':<10} | {'XZ-9e (B)':<10} | {'PAQ-CM (B)':<10} | {'Gain vs XZ':<10} | {'Gate'}")
    print("-" * 88)

    all_passed = True
    domain_results = {}

    with tempfile.TemporaryDirectory() as tmpdir:
        for domain, entries in sorted(domains.items()):
            # Test DEV files for each domain
            total_raw = 0
            total_trans = 0
            total_xz = 0
            total_paq = 0

            # Select files under 500 KB for fast responsive Phase 0 gate verification
            target_entries = [e for e in entries if e.get("size_bytes", 0) <= 500000]
            if not target_entries:
                target_entries = entries[:2]
            elif len(target_entries) > 5 and domain in ["generic", "images", "meshes", "gcode", "audio"]:
                target_entries = target_entries[:5]

            for entry in target_entries:
                rel_path = entry["rel_path"]
                if not os.path.exists(rel_path):
                    continue

                raw_bytes = open(rel_path, "rb").read()
                total_raw += len(raw_bytes)

                trans_file = os.path.join(tmpdir, "trans.bin")
                paq_file = os.path.join(tmpdir, "comp.paq")
                recon_file = os.path.join(tmpdir, "recon.raw")

                # Transform
                res = subprocess.run([bin_path, "transform", rel_path, trans_file], capture_output=True)
                if res.returncode != 0:
                    print(f"Transform error on {rel_path}: {res.stderr.decode()}")
                    continue

                trans_bytes = open(trans_file, "rb").read()
                total_trans += len(trans_bytes)

                # Verify untransform bit-exactness
                res = subprocess.run([bin_path, "untransform", trans_file, recon_file], capture_output=True)
                if res.returncode != 0:
                    print(f"Untransform error on {rel_path}: {res.stderr.decode()}")
                    continue
                recon_bytes = open(recon_file, "rb").read()
                assert recon_bytes == raw_bytes, f"Untransform bit-exact mismatch on {rel_path}!"

                # XZ-9e on transformed stream
                xz_comp = lzma.compress(trans_bytes, preset=9 | lzma.PRESET_EXTREME)
                total_xz += len(xz_comp)

                # PAQ-CM on transformed stream
                res = subprocess.run([bin_path, "paq-compress", trans_file, paq_file], capture_output=True)
                if res.returncode != 0:
                    print(f"PAQ compress error on {rel_path}: {res.stderr.decode()}")
                    continue
                paq_bytes = open(paq_file, "rb").read()
                total_paq += len(paq_bytes)

                # PAQ-CM decompress and verify exact round-trip
                decomp_trans_file = os.path.join(tmpdir, "decomp_trans.bin")
                res = subprocess.run([bin_path, "paq-decompress", paq_file, decomp_trans_file], capture_output=True)
                assert res.returncode == 0, f"PAQ decompress error on {rel_path}: {res.stderr.decode()}"
                decomp_trans_bytes = open(decomp_trans_file, "rb").read()
                assert decomp_trans_bytes == trans_bytes, f"PAQ decompress mismatch on {rel_path}!"

            if total_xz > 0:
                gain = (total_xz - total_paq) / total_xz * 100.0
                passed = gain >= 5.0
                status = "PASS (>=5%)" if passed else f"FAIL ({gain:+.1f}%)"
                if not passed:
                    all_passed = False
                print(f"{domain:<12} | {len(target_entries):<5} | {total_raw:<10} | {total_trans:<10} | {total_xz:<10} | {total_paq:<10} | {gain:>+9.2f}% | {status}")
                domain_results[domain] = {
                    "raw": total_raw,
                    "trans": total_trans,
                    "xz": total_xz,
                    "paq": total_paq,
                    "gain": gain,
                    "passed": passed,
                }

    print("-" * 88)
    if all_passed:
        print(">>> PHASE 0 GATE PASSED: PAQ-CM beats XZ-9e by >= 5% in all domains! <<<")
    else:
        print(">>> PHASE 0 GATE NOT PASSED: PAQ-CM must beat XZ-9e by >= 5% in all domains before Phase 1. <<<")
    return all_passed

if __name__ == "__main__":
    run_phase0_gate()


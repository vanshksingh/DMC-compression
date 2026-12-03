//! DMC 5.0 Comprehensive Correctness Verification Suite.
//! Tests edge cases, pathological byte patterns, chunk boundaries, and all real DEV files.
//! Asserts 100% byte-for-byte exact equality (original_bytes == decoded_bytes).

use dmc_core::container::{dmc_compress, dmc_decompress};
use std::fs;
use std::path::Path;

#[test]
fn test_pathological_and_edge_inputs() {
    let edge_sizes = [
        0, 1, 2, 3, 7, 15, 31, 63, 127, 255, 256, 257, 1023, 1024, 1025,
        4095, 4096, 4097, 65535, 65536, 65537, 1_000_000, 4_194_304, 4_194_305,
    ];

    for &size in &edge_sizes {
        // Pattern 1: All zeros
        let zeros = vec![0u8; size];
        let c_zeros = dmc_compress(&zeros).expect("Compress zeros failed");
        let d_zeros = dmc_decompress(&c_zeros).expect("Decompress zeros failed");
        assert_eq!(d_zeros, zeros, "Mismatch on all-zeros at size {}", size);

        // Pattern 2: All 0xFF
        let ones = vec![0xFFu8; size];
        let c_ones = dmc_compress(&ones).expect("Compress ones failed");
        let d_ones = dmc_decompress(&c_ones).expect("Decompress ones failed");
        assert_eq!(d_ones, ones, "Mismatch on all-ones at size {}", size);

        // Pattern 3: Ramp / cycle 0..255
        let ramp: Vec<u8> = (0..size).map(|i| (i % 256) as u8).collect();
        let c_ramp = dmc_compress(&ramp).expect("Compress ramp failed");
        let d_ramp = dmc_decompress(&c_ramp).expect("Decompress ramp failed");
        assert_eq!(d_ramp, ramp, "Mismatch on ramp at size {}", size);

        // Pattern 4: Alternating bit pairs 0xAA / 0x55
        let alt: Vec<u8> = (0..size).map(|i| if i % 2 == 0 { 0xAA } else { 0x55 }).collect();
        let c_alt = dmc_compress(&alt).expect("Compress alternating failed");
        let d_alt = dmc_decompress(&c_alt).expect("Decompress alternating failed");
        assert_eq!(d_alt, alt, "Mismatch on alternating bits at size {}", size);
    }
}

#[test]
fn test_all_real_dev_files_roundtrip() {
    let manifest_path = "../manifests/manifest_dev.json";
    if !Path::new(manifest_path).exists() {
        eprintln!("Warning: manifest_dev.json not found, skipping real DEV roundtrip.");
        return;
    }

    let manifest_str = fs::read_to_string(manifest_path).unwrap();
    let mut tested_count = 0;

    for line in manifest_str.lines() {
        if line.contains("\"rel_path\":") {
            let parts: Vec<&str> = line.split('"').collect();
            if parts.len() >= 4 {
                let rel_path = parts[3];
                let full_path = format!("../{}", rel_path);
                if let Ok(raw) = fs::read(&full_path) {
                    let compressed = dmc_compress(&raw)
                        .unwrap_or_else(|e| panic!("Compression failed on {}: {}", rel_path, e));
                    let decompressed = dmc_decompress(&compressed)
                        .unwrap_or_else(|e| panic!("Decompression failed on {}: {}", rel_path, e));

                    assert_eq!(
                        decompressed, raw,
                        "CRITICAL: Exact byte reconstruction mismatch on {}",
                        rel_path
                    );
                    tested_count += 1;
                }
            }
        }
    }

    println!("Verified 100% exact byte equality across all {} real DEV files!", tested_count);
    assert!(tested_count >= 80, "Expected at least 80 DEV files tested, got {}", tested_count);
}


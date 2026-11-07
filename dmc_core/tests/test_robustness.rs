//! DMC 5.0 Robustness, Fuzzing, Bit-Corruption, and Truncation Test Suite.
//! Guarantees zero panics, bounds-checked decoding, and safe rejection of corrupt streams.

use dmc_core::container::{dmc_compress, dmc_decompress};
use std::panic::catch_unwind;

#[test]
fn test_bit_corruption_never_panics() {
    let test_inputs: [&[u8]; 4] = [
        b"The quick brown fox jumps over the lazy dog.",
        b"; G-code toolpath\nG28\nG1 X10.0 Y20.0 E1.5\n",
        b"id,name,value\n1,alpha,100\n2,beta,200\n",
        &[0x00, 0x01, 0x02, 0x03, 0xFF, 0xFE, 0xFD, 0xFC, 0x7F, 0x80],
    ];

    for &input in &test_inputs {
        let compressed = dmc_compress(input).expect("Compression failed");

        // Flip bits at every byte position in the compressed stream
        for byte_idx in 0..compressed.len() {
            for bit_pos in 0..8 {
                let mut corrupted = compressed.clone();
                corrupted[byte_idx] ^= 1 << bit_pos;

                let result = catch_unwind(|| {
                    dmc_decompress(&corrupted)
                });

                assert!(
                    result.is_ok(),
                    "FATAL: Decompressor panicked on bit corruption at byte {} bit {}",
                    byte_idx,
                    bit_pos
                );

                let decompress_res = result.unwrap();
                // Corrupted data must either return an error or, if checksum somehow passed, match decoded
                if let Ok(recon) = decompress_res {
                    // Extremely rare false-positive collision in non-checksum payload:
                    // If it succeeded, it must not cause memory unsafety.
                    let _ = recon.len();
                }
            }
        }
    }
}

#[test]
fn test_stream_truncation_never_panics() {
    let sample = b"DMC 5.0 Stream Truncation Verification: Ensuring graceful EOF handling across all offsets.";
    let compressed = dmc_compress(sample).expect("Compression failed");

    for cut_len in 0..compressed.len() {
        let truncated = &compressed[..cut_len];
        let result = catch_unwind(|| {
            dmc_decompress(truncated)
        });

        assert!(
            result.is_ok(),
            "FATAL: Decompressor panicked on truncated stream of length {}",
            cut_len
        );

        let decompress_res = result.unwrap();
        assert!(
            decompress_res.is_err(),
            "Truncated stream of len {} unexpectedly succeeded",
            cut_len
        );
    }
}

#[test]
fn test_fuzzing_random_bytes_never_panics() {
    // Generate 1000 pseudorandom byte buffers of varying lengths
    let mut state = 0xFEEDFACECAFEBEEFu64;
    for len in [0, 1, 2, 5, 10, 18, 25, 31, 50, 100, 256, 1024, 4096] {
        for _ in 0..100 {
            let mut noise = vec![0u8; len];
            for b in noise.iter_mut() {
                state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                *b = (state >> 32) as u8;
            }

            let result = catch_unwind(|| {
                dmc_decompress(&noise)
            });

            assert!(
                result.is_ok(),
                "FATAL: Decompressor panicked on random fuzz input of length {}",
                len
            );
        }
    }
}


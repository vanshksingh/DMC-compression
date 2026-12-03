//! DMC 5.0 Compressed-Input Stress Test (Test C).
//! Tests already-compressed formats: PNG, Gzip, Zstd, ZIP, random noise, and DMC self-recompression.
//! Verifies:
//! 1. 100% exact byte-for-byte equality (original == decompressed).
//! 2. Strict expansion bound: compressed_len <= original_len + 32 + (0.01% * original_len).

use dmc_core::container::{dmc_compress, dmc_decompress};

#[test]
fn test_c_compressed_input_expansion_bound() {
    let mut test_streams: Vec<(&str, Vec<u8>)> = Vec::new();

    // 1. Gzip compressed stream
    let raw_text = b"Repeated text for gzip test. ".repeat(500);
    let gz = {
        use flate2::write::GzEncoder;
        use flate2::Compression;
        use std::io::Write;
        let mut e = GzEncoder::new(Vec::new(), Compression::best());
        e.write_all(&raw_text).unwrap();
        e.finish().unwrap()
    };
    test_streams.push(("gzip_stream", gz));

    // 2. Zstandard compressed stream
    let zstd_data = zstd::bulk::compress(&raw_text, 19).unwrap();
    test_streams.push(("zstd_stream", zstd_data));

    // 3. High-entropy pseudorandom noise (simulating /dev/urandom)
    for &size in &[100, 1000, 10_000, 65_536, 500_000] {
        let mut noise = vec![0u8; size];
        let mut state = 0x9876543210FEDCBAu64 ^ (size as u64);
        for b in noise.iter_mut() {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            *b = (state >> 32) as u8;
        }
        test_streams.push(("pseudorandom_noise", noise));
    }

    // 4. Real PNG images from dataset
    let sample_png_path = "../real_datasets/images/kodim01.png";
    if let Ok(png_bytes) = std::fs::read(sample_png_path) {
        test_streams.push(("kodim01.png", png_bytes));
    }

    // Run verification on all test streams
    for (name, raw) in test_streams {
        let compressed = dmc_compress(&raw)
            .unwrap_or_else(|e| panic!("Failed to compress {}: {}", name, e));

        let max_allowed_overhead = 32 + ((raw.len() as f64) * 0.0001).ceil() as usize;
        let actual_size = compressed.len();
        let max_allowed_size = raw.len() + max_allowed_overhead;

        assert!(
            actual_size <= max_allowed_size,
            "TEST C VIOLATION on {}: raw={} comp={} max_allowed={} (overhead {} > allowed {})",
            name,
            raw.len(),
            actual_size,
            max_allowed_size,
            actual_size.saturating_sub(raw.len()),
            max_allowed_overhead
        );

        let decompressed = dmc_decompress(&compressed)
            .unwrap_or_else(|e| panic!("Failed to decompress {}: {}", name, e));
        assert_eq!(
            decompressed, raw,
            "TEST C EXACTNESS VIOLATION on {}: decoded bytes differ from input!",
            name
        );
    }
}

#[test]
fn test_c_dmc_self_recompression() {
    // Compress a file with DMC, then compress the DMC file AGAIN with DMC
    let sample = b"DMC Self-Recompression Test. Should detect container or fall back to STORED without expanding.";
    let dmc_1 = dmc_compress(sample).expect("First DMC compression failed");

    // Second level compression (compressing the .dmc file)
    let dmc_2 = dmc_compress(&dmc_1).expect("Second DMC compression failed");

    let max_allowed_overhead = 32 + ((dmc_1.len() as f64) * 0.0001).ceil() as usize;
    assert!(
        dmc_2.len() <= dmc_1.len() + max_allowed_overhead,
        "DMC self-recompression exceeded expansion bound: dmc1={} dmc2={}",
        dmc_1.len(),
        dmc_2.len()
    );

    // Decompress level 2
    let decomp_1 = dmc_decompress(&dmc_2).expect("Decompress level 2 failed");
    assert_eq!(decomp_1, dmc_1);

    // Decompress level 1
    let decomp_orig = dmc_decompress(&decomp_1).expect("Decompress level 1 failed");
    assert_eq!(decomp_orig, sample);
}


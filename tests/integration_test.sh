#!/bin/bash
set -e

echo "=== Running DMC Integration Test Suite ==="

# Build Rust release binary
cd dmc_core
cargo test
cargo build --release
cp target/release/dmc_core ../dmc
cd ..

# Verify all images in dataset
./dmc benchmark dataset/

# Explicit verification of RGBA and Grayscale
./dmc compress dataset/12_rgba_transparent_badge.png /tmp/test_badge.dmc
./dmc verify dataset/12_rgba_transparent_badge.png /tmp/test_badge.dmc
rm -f /tmp/test_badge.dmc

echo "=== All Integration Tests Passed Successfully! ==="


//! Uniform Constant Block Detection (Extreme RLE).

/// Check if all pixels in the block are identical across all channels.
/// If true, returns Some(Vec<i32>) containing the constant pixel values per channel.
pub fn check_constant_block(channels: usize, block_pixels: &[Vec<i32>]) -> Option<Vec<i32>> {
    let count = block_pixels[0].len();
    if count == 0 {
        return None;
    }

    let mut constant_val = Vec::with_capacity(channels);
    for c in 0..channels {
        let first = block_pixels[c][0];
        for i in 1..count {
            if block_pixels[c][i] != first {
                return None;
            }
        }
        constant_val.push(first);
    }

    Some(constant_val)
}


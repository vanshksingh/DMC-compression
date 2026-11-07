//! Block Palette Analysis and Index Packing for Structured/Flat Regions.

pub const MAX_PALETTE_SIZE: usize = 16;

#[derive(Clone, Debug)]
pub struct BlockPalette {
    pub colors: Vec<Vec<i32>>,
    pub indices: Vec<u8>,
}

impl BlockPalette {
    /// Attempt to build a palette for the given block.
    /// Returns Some(palette) if unique colors <= MAX_PALETTE_SIZE, else None.
    pub fn analyze(
        channels: usize,
        w: usize,
        h: usize,
        block_pixels: &[Vec<i32>],
    ) -> Option<Self> {
        let count = w * h;
        let mut unique_colors: Vec<Vec<i32>> = Vec::with_capacity(MAX_PALETTE_SIZE);
        let mut indices: Vec<u8> = Vec::with_capacity(count);

        for i in 0..count {
            let mut pixel = Vec::with_capacity(channels);
            for c in 0..channels {
                pixel.push(block_pixels[c][i]);
            }

            // Find match in unique colors
            let mut found_idx = None;
            for (idx, color) in unique_colors.iter().enumerate() {
                if color == &pixel {
                    found_idx = Some(idx);
                    break;
                }
            }

            match found_idx {
                Some(idx) => indices.push(idx as u8),
                None => {
                    if unique_colors.len() >= MAX_PALETTE_SIZE {
                        return None; // Exceeds max palette size
                    }
                    indices.push(unique_colors.len() as u8);
                    unique_colors.push(pixel);
                }
            }
        }

        Some(Self {
            colors: unique_colors,
            indices,
        })
    }
}


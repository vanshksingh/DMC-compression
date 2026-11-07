//! Reversible Unimodular Integer Color Transforms in Z_256.
//! Guarantees exact, bit-identical reconstruction of RGB/RGBA channels.

use crate::types::{ColorTransformMode, ImageBuffer};

/// Apply forward reversible color transform in-place (in Z_256)
pub fn forward_color_transform(img: &mut ImageBuffer, mode: ColorTransformMode) {
    if img.channels < 3 || mode == ColorTransformMode::None {
        return;
    }

    let size = img.width * img.height;
    match mode {
        ColorTransformMode::Gcs => {
            // Unimodular Green-Centric Subtraction in Z_256:
            // R' = (R - G) mod 256
            // G' = G
            // B' = (B - G) mod 256
            for i in 0..size {
                let r = (img.data[0][i] & 0xFF) as u8;
                let g = (img.data[1][i] & 0xFF) as u8;
                let b = (img.data[2][i] & 0xFF) as u8;

                img.data[0][i] = r.wrapping_sub(g) as i32;
                img.data[1][i] = g as i32;
                img.data[2][i] = b.wrapping_sub(g) as i32;
            }
        }
        _ => {}
    }
}

/// Apply inverse reversible color transform in-place (in Z_256)
pub fn inverse_color_transform(img: &mut ImageBuffer, mode: ColorTransformMode) {
    if img.channels < 3 || mode == ColorTransformMode::None {
        return;
    }

    let size = img.width * img.height;
    match mode {
        ColorTransformMode::Gcs => {
            // Exact Unimodular Inverse in Z_256:
            // R = (R' + G') mod 256
            // G = G'
            // B = (B' + G') mod 256
            for i in 0..size {
                let r_diff = (img.data[0][i] & 0xFF) as u8;
                let g = (img.data[1][i] & 0xFF) as u8;
                let b_diff = (img.data[2][i] & 0xFF) as u8;

                let r = r_diff.wrapping_add(g);
                let b = b_diff.wrapping_add(g);

                img.data[0][i] = r as i32;
                img.data[1][i] = g as i32;
                img.data[2][i] = b as i32;
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_gcs_unimodular_exact_inversion() {
        let mut img = ImageBuffer::new(16, 16, 3);
        for y in 0..16 {
            for x in 0..16 {
                img.set_pixel(0, x, y, ((x * 17 + y * 23) % 256) as i32);
                img.set_pixel(1, x, y, ((x * 31 + y * 13) % 256) as i32);
                img.set_pixel(2, x, y, ((x * 7 + y * 47) % 256) as i32);
            }
        }

        let original_data = img.clone();
        forward_color_transform(&mut img, ColorTransformMode::Gcs);
        inverse_color_transform(&mut img, ColorTransformMode::Gcs);

        for c in 0..3 {
            assert_eq!(original_data.data[c], img.data[c]);
        }
    }
}

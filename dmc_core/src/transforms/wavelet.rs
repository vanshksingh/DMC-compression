//! 2D Reversible Integer Wavelet Lifting Transform (S-Transform / 5-3 lifting).
//! Decomposes spatial data into multiscale coarse and detail subbands.

/// Forward 1D integer S-transform in-place
pub fn forward_s_transform_1d(line: &mut [i32]) {
    let n = line.len();
    if n < 2 {
        return;
    }
    let half = n / 2;
    let mut s = Vec::with_capacity(half);
    let mut d = Vec::with_capacity(half);

    for i in 0..half {
        let even = line[2 * i];
        let odd = line[2 * i + 1];
        let diff = odd - even;
        let avg = even + (diff >> 1);
        s.push(avg);
        d.push(diff);
    }

    // Pack: low subband in first half, high subband in second half
    line[..half].copy_from_slice(&s);
    line[half..(2 * half)].copy_from_slice(&d);
}

/// Inverse 1D integer S-transform in-place
pub fn inverse_s_transform_1d(line: &mut [i32]) {
    let n = line.len();
    if n < 2 {
        return;
    }
    let half = n / 2;
    let mut out = vec![0; 2 * half];

    for i in 0..half {
        let avg = line[i];
        let diff = line[half + i];
        let even = avg - (diff >> 1);
        let odd = even + diff;
        out[2 * i] = even;
        out[2 * i + 1] = odd;
    }

    line[..(2 * half)].copy_from_slice(&out);
}

/// Forward 2D integer S-transform on a square or rectangular block
pub fn forward_s_transform_2d(block: &mut [i32], w: usize, h: usize) {
    // Transform rows
    for y in 0..h {
        let row_start = y * w;
        forward_s_transform_1d(&mut block[row_start..row_start + w]);
    }

    // Transform columns
    let mut col = vec![0; h];
    for x in 0..w {
        for y in 0..h {
            col[y] = block[y * w + x];
        }
        forward_s_transform_1d(&mut col);
        for y in 0..h {
            block[y * w + x] = col[y];
        }
    }
}

/// Inverse 2D integer S-transform on a block
pub fn inverse_s_transform_2d(block: &mut [i32], w: usize, h: usize) {
    // Inverse transform columns
    let mut col = vec![0; h];
    for x in 0..w {
        for y in 0..h {
            col[y] = block[y * w + x];
        }
        inverse_s_transform_1d(&mut col);
        for y in 0..h {
            block[y * w + x] = col[y];
        }
    }

    // Inverse transform rows
    for y in 0..h {
        let row_start = y * w;
        inverse_s_transform_1d(&mut block[row_start..row_start + w]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_2d_wavelet_lifting_reversibility() {
        let w = 16;
        let h = 16;
        let mut original = vec![0; w * h];
        for y in 0..h {
            for x in 0..w {
                original[y * w + x] = ((x * 37 + y * 53) % 256) as i32;
            }
        }

        let mut transformed = original.clone();
        forward_s_transform_2d(&mut transformed, w, h);
        inverse_s_transform_2d(&mut transformed, w, h);

        assert_eq!(original, transformed);
    }
}


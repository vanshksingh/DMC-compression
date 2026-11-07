//! Multidimensional Spatial Predictors.
//! Implements causal directional predictors: Left, Up, Average, Paeth, MED, GAP, Clamped Linear.

use crate::types::PredictorMode;

/// Predict a single pixel given its causal neighborhood and predictor mode.
/// Causal neighbors:
///   NN   NNE
///   NW  N   NE
///   WW  W   (x, y)
#[inline(always)]
pub fn predict_pixel(
    mode: PredictorMode,
    w: i32,
    n: i32,
    nw: i32,
    ne: i32,
    nn: i32,
    ww: i32,
    nne: i32,
) -> i32 {
    match mode {
        PredictorMode::None => 0,
        PredictorMode::Left => w,
        PredictorMode::Up => n,
        PredictorMode::Average => (w + n) >> 1,
        PredictorMode::Paeth => {
            let p = w + n - nw;
            let pa = (p - w).abs();
            let pb = (p - n).abs();
            let pc = (p - nw).abs();
            if pa <= pb && pa <= pc {
                w
            } else if pb <= pc {
                n
            } else {
                nw
            }
        }
        PredictorMode::Med => {
            let max_val = w.max(n);
            let min_val = w.min(n);
            if nw >= max_val {
                min_val
            } else if nw <= min_val {
                max_val
            } else {
                w + n - nw
            }
        }
        PredictorMode::Gap => {
            let dh = (w - ww).abs() + (n - nw).abs() + (n - ne).abs();
            let dv = (w - nw).abs() + (n - nn).abs() + (ne - nne).abs();
            let diff = dv - dh;

            if diff > 80 {
                w
            } else if diff < -80 {
                n
            } else if diff > 32 {
                ((w * 3 + n) >> 2) + ((w - nw) >> 3)
            } else if diff < -32 {
                ((w + n * 3) >> 2) + ((n - nw) >> 3)
            } else if diff > 8 {
                (w * 3 + n) >> 2
            } else if diff < -8 {
                (w + n * 3) >> 2
            } else {
                (w + n) >> 1
            }
        }
        PredictorMode::ClampedLinear => {
            let lin = w + n - nw;
            let min_v = w.min(n);
            let max_v = w.max(n);
            lin.clamp(min_v, max_v)
        }
    }
}

/// Compute activity energy for context modeling from causal neighbors
#[inline(always)]
pub fn compute_activity(w: i32, n: i32, nw: i32, ne: i32) -> i32 {
    (w - nw).abs() + (n - nw).abs() + (n - ne).abs()
}


//! Context Modeling and Symbol Serialization for Residuals.
//! Implements a multi-bin hierarchical decision tree with adaptive binary context models.

use super::range_coder::{BitContext, RangeDecoder, RangeEncoder};

pub const NUM_ACTIVITY_BINS: usize = 8;

/// Context state bank for a single channel
#[derive(Clone, Debug)]
pub struct ChannelContextModel {
    /// Context for "is residual zero?"
    pub zero_ctx: [BitContext; NUM_ACTIVITY_BINS],
    /// Context for "is residual negative?"
    pub sign_ctx: [BitContext; NUM_ACTIVITY_BINS],
    /// Context for "|e| == 1?"
    pub mag1_ctx: [BitContext; NUM_ACTIVITY_BINS],
    /// Context for "|e| == 2?"
    pub mag2_ctx: [BitContext; NUM_ACTIVITY_BINS],
    /// Context for "|e| <= 4?"
    pub mag4_ctx: [BitContext; NUM_ACTIVITY_BINS],
    /// Context for "|e| <= 8?"
    pub mag8_ctx: [BitContext; NUM_ACTIVITY_BINS],
}

impl ChannelContextModel {
    pub fn new() -> Self {
        Self {
            zero_ctx: [BitContext::new(); NUM_ACTIVITY_BINS],
            sign_ctx: [BitContext::new(); NUM_ACTIVITY_BINS],
            mag1_ctx: [BitContext::new(); NUM_ACTIVITY_BINS],
            mag2_ctx: [BitContext::new(); NUM_ACTIVITY_BINS],
            mag4_ctx: [BitContext::new(); NUM_ACTIVITY_BINS],
            mag8_ctx: [BitContext::new(); NUM_ACTIVITY_BINS],
        }
    }

    /// Encode a signed residual integer under a given activity context bin [0..NUM_ACTIVITY_BINS-1]
    #[inline(always)]
    pub fn encode_residual(&mut self, enc: &mut RangeEncoder, residual: i32, bin: usize) {
        let is_zero = residual == 0;
        let zero_ctx = &mut self.zero_ctx[bin];
        enc.encode_bit(!is_zero, zero_ctx.p0 as u32);
        zero_ctx.update(!is_zero);

        if is_zero {
            return;
        }

        // Encode sign
        let is_neg = residual < 0;
        let sign_ctx = &mut self.sign_ctx[bin];
        enc.encode_bit(is_neg, sign_ctx.p0 as u32);
        sign_ctx.update(is_neg);

        let abs_val = (residual.abs() as u32) - 1; // abs_val >= 0

        // Decision: |e| == 1 (abs_val == 0)
        let is_mag1 = abs_val == 0;
        let mag1_ctx = &mut self.mag1_ctx[bin];
        enc.encode_bit(!is_mag1, mag1_ctx.p0 as u32);
        mag1_ctx.update(!is_mag1);

        if is_mag1 {
            return;
        }

        // abs_val >= 1: Decision: |e| == 2 (abs_val == 1)
        let is_mag2 = abs_val == 1;
        let mag2_ctx = &mut self.mag2_ctx[bin];
        enc.encode_bit(!is_mag2, mag2_ctx.p0 as u32);
        mag2_ctx.update(!is_mag2);

        if is_mag2 {
            return;
        }

        // abs_val >= 2: Decision: |e| <= 4 (abs_val in [2, 3])
        let is_mag4 = abs_val < 4;
        let mag4_ctx = &mut self.mag4_ctx[bin];
        enc.encode_bit(!is_mag4, mag4_ctx.p0 as u32);
        mag4_ctx.update(!is_mag4);

        if is_mag4 {
            // Encode 1 raw bit for abs_val - 2 in [0, 1]
            enc.encode_raw_bit((abs_val - 2) != 0);
            return;
        }

        // abs_val >= 4: Decision: |e| <= 8 (abs_val in [4..7])
        let is_mag8 = abs_val < 8;
        let mag8_ctx = &mut self.mag8_ctx[bin];
        enc.encode_bit(!is_mag8, mag8_ctx.p0 as u32);
        mag8_ctx.update(!is_mag8);

        if is_mag8 {
            // Encode 2 raw bits for abs_val - 4 in [0..3]
            enc.encode_bits(abs_val - 4, 2);
            return;
        }

        // abs_val >= 8: Standard Elias Gamma code for (abs_val - 8)
        let rem = abs_val - 8;
        let val_plus_1 = rem + 1;
        let bit_len = 32 - val_plus_1.leading_zeros(); // length in bits >= 1
        
        // Output (bit_len - 1) zeros followed by 1
        for _ in 0..(bit_len - 1) {
            enc.encode_raw_bit(false);
        }
        enc.encode_raw_bit(true);

        // Output remaining (bit_len - 1) bits
        if bit_len > 1 {
            let suffix = val_plus_1 & ((1 << (bit_len - 1)) - 1);
            enc.encode_bits(suffix, bit_len - 1);
        }
    }

    /// Decode a signed residual integer under a given activity context bin
    #[inline(always)]
    pub fn decode_residual(&mut self, dec: &mut RangeDecoder, bin: usize) -> i32 {
        let zero_ctx = &mut self.zero_ctx[bin];
        let not_zero = dec.decode_bit(zero_ctx.p0 as u32);
        zero_ctx.update(not_zero);

        if !not_zero {
            return 0;
        }

        let sign_ctx = &mut self.sign_ctx[bin];
        let is_neg = dec.decode_bit(sign_ctx.p0 as u32);
        sign_ctx.update(is_neg);

        let mag1_ctx = &mut self.mag1_ctx[bin];
        let not_mag1 = dec.decode_bit(mag1_ctx.p0 as u32);
        mag1_ctx.update(not_mag1);

        let abs_val = if !not_mag1 {
            0
        } else {
            let mag2_ctx = &mut self.mag2_ctx[bin];
            let not_mag2 = dec.decode_bit(mag2_ctx.p0 as u32);
            mag2_ctx.update(not_mag2);

            if !not_mag2 {
                1
            } else {
                let mag4_ctx = &mut self.mag4_ctx[bin];
                let not_mag4 = dec.decode_bit(mag4_ctx.p0 as u32);
                mag4_ctx.update(not_mag4);

                if !not_mag4 {
                    let bit = dec.decode_raw_bit();
                    2 + (if bit { 1 } else { 0 })
                } else {
                    let mag8_ctx = &mut self.mag8_ctx[bin];
                    let not_mag8 = dec.decode_bit(mag8_ctx.p0 as u32);
                    mag8_ctx.update(not_mag8);

                    if !not_mag8 {
                        4 + dec.decode_bits(2)
                    } else {
                        // Standard Elias Gamma decode
                        let mut num_zeros = 0;
                        while !dec.decode_raw_bit() {
                            num_zeros += 1;
                        }
                        let rem = if num_zeros > 0 {
                            let suffix = dec.decode_bits(num_zeros);
                            (1 << num_zeros) + suffix - 1
                        } else {
                            0
                        };
                        8 + rem
                    }
                }
            }
        };

        let magnitude = (abs_val + 1) as i32;
        if is_neg {
            -magnitude
        } else {
            magnitude
        }
    }
}

/// Quantizes causal neighborhood activity energy into one of NUM_ACTIVITY_BINS contexts
#[inline(always)]
pub fn quantize_activity(act: i32) -> usize {
    if act == 0 {
        0
    } else if act <= 2 {
        1
    } else if act <= 6 {
        2
    } else if act <= 14 {
        3
    } else if act <= 30 {
        4
    } else if act <= 62 {
        5
    } else if act <= 126 {
        6
    } else {
        7
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_residual_codec_exactness() {
        let test_residuals = vec![
            0, 0, 0, 1, -1, 0, 2, -2, 0, 3, -4, 0, 0, 15, -20, 120, -255, 255, 0, 1, -1,
            500, -500, 1000, -1000, 7, -8, 9, -9
        ];

        let mut enc = RangeEncoder::new();
        let mut model_enc = ChannelContextModel::new();

        for (i, &r) in test_residuals.iter().enumerate() {
            let bin = quantize_activity((i as i32) % 40);
            model_enc.encode_residual(&mut enc, r, bin);
        }

        let compressed = enc.finish();

        let mut dec = RangeDecoder::new(&compressed);
        let mut model_dec = ChannelContextModel::new();
        let mut decoded = Vec::new();

        for (i, _) in test_residuals.iter().enumerate() {
            let bin = quantize_activity((i as i32) % 40);
            let r = model_dec.decode_residual(&mut dec, bin);
            decoded.push(r);
        }

        assert_eq!(test_residuals, decoded);
    }
}
    #[test]
    fn test_large_random_stream() {
        let mut rng_state: u64 = 0x123456789ABCDEF0;
        let mut next_rand = || -> u32 {
            rng_state = rng_state.wrapping_mul(6364136223846793005).wrapping_add(1);
            (rng_state >> 32) as u32
        };

        let count = 50_000;
        let mut residuals = Vec::with_capacity(count);
        let mut bins = Vec::with_capacity(count);

        for _ in 0..count {
            let r_type = next_rand() % 100;
            let val: i32 = if r_type < 70 {
                0
            } else if r_type < 85 {
                if (next_rand() & 1) == 0 { 1 } else { -1 }
            } else if r_type < 95 {
                let v = (next_rand() % 6 + 2) as i32;
                if (next_rand() & 1) == 0 { v } else { -v }
            } else {
                let v = (next_rand() % 500) as i32;
                if (next_rand() & 1) == 0 { v } else { -v }
            };
            let bin = (next_rand() % 8) as usize;
            residuals.push(val);
            bins.push(bin);
        }

        let mut enc = RangeEncoder::new();
        let mut model_enc = ChannelContextModel::new();
        for i in 0..count {
            model_enc.encode_residual(&mut enc, residuals[i], bins[i]);
        }
        let compressed = enc.finish();

        let mut dec = RangeDecoder::new(&compressed);
        let mut model_dec = ChannelContextModel::new();
        let mut decoded = Vec::with_capacity(count);
        for i in 0..count {
            decoded.push(model_dec.decode_residual(&mut dec, bins[i]));
        }

        assert_eq!(residuals, decoded);
    }

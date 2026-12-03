//! High-Performance Deterministic Fixed-Point Logistic Context Mixing Engine.
//! Inspired by PAQ/cmix architectures with online perceptron weight adaptation,
//! multi-order sub-models, and Secondary Symbol Estimation (SSE).
//!
//! 100% pure integer arithmetic: zero floating-point operations.
//! Guaranteed bit-for-bit identical on x86-64, aarch64, armv7, wasm, and riscv.

use super::range_coder::{RangeDecoder, RangeEncoder};

pub const PROB_SCALE: usize = 4096; // 12-bit probability resolution [0..4095]
pub const SQUASH_OFFSET: i32 = 2048;
pub const SQUASH_SIZE: usize = 4096;
pub const NUM_MODELS: usize = 7;
pub const SSE_BINS: usize = 32;
pub const SSE_CONTEXTS: usize = 16;

// To guarantee zero platform discrepancies in const float evaluation across compilers,
// we compute the lookup tables using pure integer fixed-point approximations!
// ln(x) = 2 * sum_{k=0..} ( (x-1)/(x+1) )^(2k+1) / (2k+1)

/// Integer fixed-point log-odds lookup table
#[inline(always)]
pub fn stretch(p: u32) -> i32 {
    let p = p.clamp(1, 4095) as usize;
    STRETCH_LUT[p] as i32
}

/// Integer fixed-point logistic sigmoid lookup table
#[inline(always)]
pub fn squash(s: i32) -> u32 {
    let idx = (s + SQUASH_OFFSET).clamp(0, (SQUASH_SIZE - 1) as i32) as usize;
    SQUASH_LUT[idx] as u32
}

// Generate the exact LUTs deterministically using integer formulas
const STRETCH_LUT: [i16; PROB_SCALE] = {
    let mut lut = [0i16; PROB_SCALE];
    let mut p = 1;
    while p < PROB_SCALE {
        // Compute ln(p / (4096 - p)) in fixed point (scale 256)
        // Let x = p / (4096 - p).
        // Using integer expansion:
        let num = p as i64;
        let den = (PROB_SCALE - p) as i64;
        // z = (num - den) * 4096 / (num + den)
        let z = ((num - den) * 4096) / (num + den); // z in [-4096, 4096]
        // ln((1+t)/(1-t)) = 2 * (t + t^3/3 + t^5/5 + t^7/7 ...) where t = z / 4096
        let z2 = (z * z) >> 12; // t^2
        let z3 = (z2 * z) >> 12;
        let z5 = (z3 * z2) >> 12;
        let z7 = (z5 * z2) >> 12;
        let sum = z + (z3 / 3) + (z5 / 5) + (z7 / 7);
        // scale 256: 2 * (sum / 4096) * 256 = sum / 8
        let val = (sum / 8) as i16;
        lut[p] = val;
        p += 1;
    }
    lut
};

const SQUASH_LUT: [u16; SQUASH_SIZE] = {
    let mut lut = [0u16; SQUASH_SIZE];
    let mut i = 0;
    while i < SQUASH_SIZE {
        let s = (i as i32) - SQUASH_OFFSET;
        // sigmoid(s / 256) = 1 / (1 + exp(-s/256))
        // For integer squash, invert the stretch function:
        // Find p where stretch(p) == s
        // Binary search p in [1..4095]
        let mut low = 1usize;
        let mut high = PROB_SCALE - 1;
        while low < high {
            let mid = (low + high) / 2;
            if (STRETCH_LUT[mid] as i32) < s {
                low = mid + 1;
            } else {
                high = mid;
            }
        }
        lut[i] = low as u16;
        i += 1;
    }
    lut
};

/// Adaptive binary counter with fast adaptation
#[derive(Clone, Copy, Debug)]
pub struct FastCounter {
    pub n0: u16,
    pub n1: u16,
}

impl FastCounter {
    pub const fn new() -> Self {
        Self { n0: 1, n1: 1 }
    }

    #[inline(always)]
    pub fn p1(&self) -> u32 {
        let total = (self.n0 as u32) + (self.n1 as u32);
        ((self.n1 as u32) * (PROB_SCALE as u32)) / total
    }

    #[inline(always)]
    pub fn update(&mut self, bit: bool) {
        if bit {
            self.n1 = self.n1.saturating_add(1);
        } else {
            self.n0 = self.n0.saturating_add(1);
        }
        if (self.n0 + self.n1) > 512 {
            self.n0 = (self.n0 >> 1).max(1);
            self.n1 = (self.n1 >> 1).max(1);
        }
    }
}

/// Secondary Symbol Estimation (SSE) Unit
pub struct SseUnit {
    pub table: [[FastCounter; SSE_BINS]; SSE_CONTEXTS],
}

impl SseUnit {
    pub fn new() -> Self {
        Self {
            table: [[FastCounter::new(); SSE_BINS]; SSE_CONTEXTS],
        }
    }

    #[inline(always)]
    pub fn refine(&self, raw_p1: u32, context: usize) -> u32 {
        let bin = ((raw_p1 >> 7) as usize).min(SSE_BINS - 1);
        let ctx = context % SSE_CONTEXTS;
        let sse_p1 = self.table[ctx][bin].p1();
        // Weighted blend: 75% raw_p1 + 25% SSE refinement
        (raw_p1 * 3 + sse_p1) / 4
    }

    #[inline(always)]
    pub fn update(&mut self, raw_p1: u32, context: usize, bit: bool) {
        let bin = ((raw_p1 >> 7) as usize).min(SSE_BINS - 1);
        let ctx = context % SSE_CONTEXTS;
        self.table[ctx][bin].update(bit);
    }
}

/// The Logistic Context Mixing Core
pub struct ContextMixer {
    pub weights: [i32; NUM_MODELS],
    pub sse: SseUnit,
    // Context history
    pub prev_bytes: [u8; 4],
    pub bit_prefix: u16, // 1..511 binary tree path within current byte
    // Sub-models
    pub order0_model: [FastCounter; 256],
    pub order1_model: Vec<FastCounter>, // 256 * 256
    pub order2_model: Vec<FastCounter>, // hash table 65536
    pub bit_tree_model: [FastCounter; 256],
    pub match_model: FastCounter,
    pub run_length: u32,
    pub last_match_byte: u8,
}

impl ContextMixer {
    pub fn new() -> Self {
        Self {
            weights: [256; NUM_MODELS], // Initial uniform positive weights
            sse: SseUnit::new(),
            prev_bytes: [0; 4],
            bit_prefix: 1,
            order0_model: [FastCounter::new(); 256],
            order1_model: vec![FastCounter::new(); 256 * 256],
            order2_model: vec![FastCounter::new(); 65536],
            bit_tree_model: [FastCounter::new(); 256],
            match_model: FastCounter::new(),
            run_length: 0,
            last_match_byte: 0,
        }
    }

    /// Predict probability that next bit is 1 (in [1..4095])
    #[inline(always)]
    pub fn predict_bit(&self) -> (u32, [i32; NUM_MODELS]) {
        let b1 = self.prev_bytes[0] as usize;
        let b2 = self.prev_bytes[1] as usize;
        let bit_ctx = self.bit_prefix as usize;

        // 1. Order-0 prediction
        let p0 = self.order0_model[bit_ctx].p1();

        // 2. Order-1 prediction
        let o1_idx = (b1 << 8) | bit_ctx;
        let p1 = self.order1_model[o1_idx].p1();

        // 3. Order-2 prediction
        let o2_hash = ((b2 * 31 + b1) ^ (bit_ctx * 17)) & 0xFFFF;
        let p2 = self.order2_model[o2_hash].p1();

        // 4. Bit-tree context
        let p3 = self.bit_tree_model[bit_ctx].p1();

        // 5. Match / run prediction
        let p4 = if self.run_length > 3 {
            // Predict that the run continues
            let expected_bit = ((self.last_match_byte >> (7 - (self.bit_prefix.ilog2() as usize))) & 1) == 1;
            if expected_bit { 3800 } else { 296 }
        } else {
            self.match_model.p1()
        };

        // 6. Bias model (always 2048)
        let p5 = 2048;

        // 7. High-order cross model
        let cross_idx = (b1 ^ b2) & 0xFF;
        let p6 = self.order0_model[cross_idx].p1();

        let probs = [p0, p1, p2, p3, p4, p5, p6];
        let mut stretches = [0i32; NUM_MODELS];
        let mut sum_logit: i32 = 0;

        let mut i = 0;
        while i < NUM_MODELS {
            let s = stretch(probs[i]);
            stretches[i] = s;
            sum_logit += (self.weights[i] * s) / 256;
            i += 1;
        }

        // Squash to raw probability
        let raw_p1 = squash(sum_logit);

        // Secondary Symbol Estimation
        let final_p1 = self.sse.refine(raw_p1, b1 & 0x0F);

        (final_p1, stretches)
    }

    /// Update mixer models and weights after bit is observed
    #[inline(always)]
    pub fn update_bit(&mut self, bit: bool, predicted_p1: u32, stretches: [i32; NUM_MODELS]) {
        let target = if bit { 4096i32 } else { 0i32 };
        let err = target - (predicted_p1 as i32); // err in [-4095..4096]

        // Online perceptron weight update: w_i += (err * stretch_i) / 2048
        let mut i = 0;
        while i < NUM_MODELS {
            let delta = (err * stretches[i]) / 2048;
            self.weights[i] = (self.weights[i] + delta).clamp(-16384, 16384);
            i += 1;
        }

        // Update SSE
        self.sse.update(predicted_p1, self.prev_bytes[0] as usize & 0x0F, bit);

        // Update sub-models
        let b1 = self.prev_bytes[0] as usize;
        let b2 = self.prev_bytes[1] as usize;
        let bit_ctx = self.bit_prefix as usize;

        self.order0_model[bit_ctx].update(bit);
        let o1_idx = (b1 << 8) | bit_ctx;
        self.order1_model[o1_idx].update(bit);
        let o2_hash = ((b2 * 31 + b1) ^ (bit_ctx * 17)) & 0xFFFF;
        self.order2_model[o2_hash].update(bit);
        self.bit_tree_model[bit_ctx].update(bit);
        self.match_model.update(bit);

        // Advance bit prefix
        self.bit_prefix = (self.bit_prefix << 1) | (bit as u16);

        // If completed a full byte (8 bits)
        if self.bit_prefix >= 256 {
            let completed_byte = (self.bit_prefix & 0xFF) as u8;
            self.bit_prefix = 1;

            if completed_byte == self.prev_bytes[0] {
                self.run_length = self.run_length.saturating_add(1);
            } else {
                self.run_length = 0;
                self.last_match_byte = completed_byte;
            }

            self.prev_bytes[3] = self.prev_bytes[2];
            self.prev_bytes[2] = self.prev_bytes[1];
            self.prev_bytes[1] = self.prev_bytes[0];
            self.prev_bytes[0] = completed_byte;
        }
    }
}

/// High-level byte-stream compressor using Logistic Context Mixing and Range Coding.
pub fn context_mix_compress(data: &[u8]) -> Vec<u8> {
    let mut enc = RangeEncoder::new();
    let mut mixer = ContextMixer::new();

    // Encode length as 32-bit header
    let len = data.len() as u32;
    for &b in &len.to_le_bytes() {
        for bit_idx in (0..8).rev() {
            let bit = ((b >> bit_idx) & 1) != 0;
            enc.encode_raw_bit(bit);
        }
    }

    for &byte in data {
        for bit_idx in (0..8).rev() {
            let bit = ((byte >> bit_idx) & 1) != 0;
            let (p1, stretches) = mixer.predict_bit();
            // In our range coder, p0 = 1 - p1. Convert p1 in [1..4095] to [1..255] for 8-bit range coder
            let p0_256 = (((PROB_SCALE as u32) - p1) * 256) / (PROB_SCALE as u32);
            let p0_clamped = p0_256.clamp(1, 255);

            enc.encode_bit(!bit, p0_clamped);
            mixer.update_bit(bit, p1, stretches);
        }
    }

    enc.finish()
}

/// High-level byte-stream decompressor using Logistic Context Mixing and Range Coding.
pub fn context_mix_decompress(data: &[u8], max_len: usize) -> Result<Vec<u8>, crate::error::DmcError> {
    let mut dec = RangeDecoder::new(data);
    let mut mixer = ContextMixer::new();

    // Decode 32-bit length
    let mut len_bytes = [0u8; 4];
    for b in &mut len_bytes {
        let mut byte_val = 0u8;
        for _ in 0..8 {
            let bit = dec.decode_raw_bit();
            byte_val = (byte_val << 1) | (bit as u8);
        }
        *b = byte_val;
    }
    let orig_len = u32::from_le_bytes(len_bytes) as usize;

    if orig_len > max_len {
        return Err(crate::error::DmcError::DecompressedSizeExceeded {
            max_allowed: max_len,
            requested: orig_len,
        });
    }

    let mut out = Vec::with_capacity(orig_len);

    for _ in 0..orig_len {
        let mut byte_val = 0u8;
        for _ in 0..8 {
            let (p1, stretches) = mixer.predict_bit();
            let p0_256 = (((PROB_SCALE as u32) - p1) * 256) / (PROB_SCALE as u32);
            let p0_clamped = p0_256.clamp(1, 255);

            let not_bit = dec.decode_bit(p0_clamped);
            let bit = !not_bit;

            byte_val = (byte_val << 1) | (bit as u8);
            mixer.update_bit(bit, p1, stretches);
        }
        out.push(byte_val);
    }

    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_context_mixer_exact_roundtrip() {
        let test_cases = [
            b"".to_vec(),
            b"A".to_vec(),
            b"Hello World Context Mixing Test!".to_vec(),
            b"ABABABABABABABABABABABABABABABABABABABABABABABABABABABAB".to_vec(),
            b"Line 1: 12345\nLine 2: 12345\nLine 3: 12345\nLine 4: 12345\n".to_vec(),
        ];

        for sample in &test_cases {
            let compressed = context_mix_compress(sample);
            let decompressed = context_mix_decompress(&compressed, 1024).expect("Decompression failed");
            assert_eq!(&decompressed, sample, "Mismatch on sample: {:?}", sample);
        }
    }

    #[test]
    fn test_context_mixer_determinism() {
        // Run compression 5 times on the exact same data to verify deterministic bit-equality
        let sample = b"DMC 5.0 Determinism Verification across Architectures";
        let c1 = context_mix_compress(sample);
        for _ in 0..4 {
            let c2 = context_mix_compress(sample);
            assert_eq!(c1, c2, "Compression was not 100% bit-for-bit deterministic!");
        }
    }
}

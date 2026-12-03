//! High-performance Schindler Carryless Range Coder with Adaptive Binary Context Models.
//! Reversible, mathematically exact entropy coding engine.

pub const TOP: u64 = 1 << 24;

pub struct RangeEncoder {
    low: u64,
    range: u64,
    cache: u8,
    cache_size: usize,
    buffer: Vec<u8>,
    first: bool,
}

impl RangeEncoder {
    pub fn new() -> Self {
        Self {
            low: 0,
            range: 0xFFFF_FFFF,
            cache: 0,
            cache_size: 0,
            buffer: Vec::with_capacity(4096),
            first: true,
        }
    }

    /// Encode a single bit with a given probability p0 = Prob(bit == 0) in [1, 255] out of 256.
    #[inline(always)]
    pub fn encode_bit(&mut self, bit: bool, p0: u32) {
        let bound = (self.range >> 8) * (p0 as u64);
        if !bit {
            // Bit is 0
            self.range = bound;
        } else {
            // Bit is 1
            self.low += bound;
            self.range -= bound;
        }

        // Renormalization with carry handling
        while self.range < TOP {
            let next_cache = (self.low >> 24) as u8;
            if self.low < 0xFF00_0000 {
                if !self.first {
                    self.buffer.push(self.cache);
                    for _ in 0..self.cache_size {
                        self.buffer.push(0xFF);
                    }
                } else {
                    self.first = false;
                }
                self.cache = next_cache;
                self.cache_size = 0;
            } else if self.low >= 0x1_0000_0000 {
                self.buffer.push(self.cache.wrapping_add(1));
                for _ in 0..self.cache_size {
                    self.buffer.push(0x00);
                }
                self.cache = next_cache;
                self.cache_size = 0;
            } else {
                self.cache_size += 1;
            }
            self.low = (self.low << 8) & 0xFFFF_FFFF;
            self.range <<= 8;
        }
    }



    /// Encode an equiprobable raw bit (p = 0.5)
    #[inline(always)]
    pub fn encode_raw_bit(&mut self, bit: bool) {
        self.encode_bit(bit, 128);
    }

    /// Encode an unsigned integer directly with n bits (MSB first)
    pub fn encode_bits(&mut self, val: u32, num_bits: u32) {
        for i in (0..num_bits).rev() {
            self.encode_raw_bit(((val >> i) & 1) != 0);
        }
    }

    /// Flushes remaining bits into the output buffer
    pub fn finish(mut self) -> Vec<u8> {
        let next_cache = (self.low >> 24) as u8;
        if self.low < 0xFF00_0000 {
            if !self.first {
                self.buffer.push(self.cache);
                for _ in 0..self.cache_size {
                    self.buffer.push(0xFF);
                }
            }
            self.cache = next_cache;
            self.cache_size = 0;
        } else if self.low >= 0x1_0000_0000 {
            self.buffer.push(self.cache.wrapping_add(1));
            for _ in 0..self.cache_size {
                self.buffer.push(0x00);
            }
            self.cache = next_cache;
            self.cache_size = 0;
        }
        self.buffer.push(self.cache);

        // Output remaining 3 bytes of low
        self.buffer.push((self.low >> 16) as u8);
        self.buffer.push((self.low >> 8) as u8);
        self.buffer.push(self.low as u8);

        self.buffer
    }
}

pub struct RangeDecoder<'a> {
    code: u64,
    range: u64,
    input: &'a [u8],
    pos: usize,
}

impl<'a> RangeDecoder<'a> {
    pub fn new(input: &'a [u8]) -> Self {
        let mut decoder = Self {
            code: 0,
            range: 0xFFFF_FFFF,
            input,
            pos: 0,
        };
        // Load initial 4 bytes into code
        for _ in 0..4 {
            let byte = decoder.read_byte() as u64;
            decoder.code = (decoder.code << 8) | byte;
        }
        decoder
    }

    #[inline(always)]
    fn read_byte(&mut self) -> u8 {
        if self.pos < self.input.len() {
            let b = self.input[self.pos];
            self.pos += 1;
            b
        } else {
            0
        }
    }

    /// Decode a single bit with probability p0 = Prob(bit == 0) in [1, 255] out of 256
    #[inline(always)]
    pub fn decode_bit(&mut self, p0: u32) -> bool {
        let bound = (self.range >> 8) * (p0 as u64);
        let bit = self.code >= bound;
        if !bit {
            self.range = bound;
        } else {
            self.code -= bound;
            self.range -= bound;
        }

        while self.range < TOP {
            let b = self.read_byte() as u64;
            self.code = ((self.code << 8) | b) & 0xFFFF_FFFF;
            self.range <<= 8;
        }
        bit
    }

    /// Decode an equiprobable raw bit
    #[inline(always)]
    pub fn decode_raw_bit(&mut self) -> bool {
        self.decode_bit(128)
    }

    /// Decode an unsigned integer with n bits (MSB first)
    pub fn decode_bits(&mut self, num_bits: u32) -> u32 {
        let mut val = 0;
        for _ in 0..num_bits {
            val = (val << 1) | (self.decode_raw_bit() as u32);
        }
        val
    }
}

/// Adaptive binary context state that tracks probability of 0 with fast shifting updates.
#[derive(Clone, Copy, Debug)]
pub struct BitContext {
    /// Probability of bit == 0, scaled to [1, 255]
    pub p0: u16,
}

impl BitContext {
    pub const fn new() -> Self {
        Self { p0: 128 }
    }

    /// Updates probability after observing bit (false = 0, true = 1).
    #[inline(always)]
    pub fn update(&mut self, bit: bool) {
        if !bit {
            // Observed 0 -> increase p0 towards 255
            self.p0 += (256 - self.p0) >> 4;
            if self.p0 > 254 {
                self.p0 = 254;
            }
        } else {
            // Observed 1 -> decrease p0 towards 1
            self.p0 -= self.p0 >> 4;
            if self.p0 < 2 {
                self.p0 = 2;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_range_coder_roundtrip() {
        let bits = vec![
            false, false, true, false, true, true, false, true, false, false, false, true,
            true, true, true, false, true, false, false, true, false, true, true, false
        ];
        let mut enc = RangeEncoder::new();
        let mut ctx = BitContext::new();

        for &b in &bits {
            enc.encode_bit(b, ctx.p0 as u32);
            ctx.update(b);
        }

        let compressed = enc.finish();
        assert!(!compressed.is_empty());

        let mut dec = RangeDecoder::new(&compressed);
        let mut dec_ctx = BitContext::new();
        let mut decoded = Vec::new();

        for _ in 0..bits.len() {
            let b = dec.decode_bit(dec_ctx.p0 as u32);
            dec_ctx.update(b);
            decoded.push(b);
        }

        assert_eq!(bits, decoded);
    }

    #[test]
    fn test_raw_bits_roundtrip() {
        let mut enc = RangeEncoder::new();
        enc.encode_bits(42, 8);
        enc.encode_bits(12345, 16);
        enc.encode_bits(7, 4);
        let compressed = enc.finish();

        let mut dec = RangeDecoder::new(&compressed);
        let v1 = dec.decode_bits(8);
        let v2 = dec.decode_bits(16);
        let v3 = dec.decode_bits(4);
        assert_eq!(v1, 42);
        assert_eq!(v2, 12345);
        assert_eq!(v3, 7);
    }
}

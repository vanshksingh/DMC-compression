//! High-speed Streaming Byte-oriented rANS (Asymmetric Numeral Systems) Symbol Entropy Coder.
//! Pure integer, mathematically exact, and deterministic.

pub const RANS_SCALE_BITS: usize = 12;
pub const RANS_SCALE: u32 = 1 << RANS_SCALE_BITS; // 4096
pub const RANS_L: u32 = 1 << 16; // lower bound for 32-bit state

/// Cumulative frequency table for 256 symbols
#[derive(Clone, Debug)]
pub struct RansFreqTable {
    pub freq: [u32; 256],
    pub cum: [u32; 257],
    pub symbol_map: [u8; RANS_SCALE as usize],
}

impl RansFreqTable {
    /// Build frequency table from raw byte slice, normalized to sum = RANS_SCALE (4096)
    pub fn build(data: &[u8]) -> Self {
        let mut raw_counts = [0u64; 256];
        for &b in data {
            raw_counts[b as usize] += 1;
        }

        let total = data.len() as u64;
        let mut freq = [0u32; 256];

        if total == 0 {
            for i in 0..256 {
                freq[i] = RANS_SCALE / 256;
            }
        } else {
            let mut sum_freq = 0u32;
            for i in 0..256 {
                if raw_counts[i] > 0 {
                    let f = ((raw_counts[i] * (RANS_SCALE as u64)) / total).max(1) as u32;
                    freq[i] = f;
                    sum_freq += f;
                }
            }

            // Adjust sum to exactly RANS_SCALE
            while sum_freq > RANS_SCALE {
                for i in 0..256 {
                    if sum_freq <= RANS_SCALE {
                        break;
                    }
                    if freq[i] > 1 {
                        freq[i] -= 1;
                        sum_freq -= 1;
                    }
                }
            }
            while sum_freq < RANS_SCALE {
                for i in 0..256 {
                    if sum_freq >= RANS_SCALE {
                        break;
                    }
                    if freq[i] > 0 {
                        freq[i] += 1;
                        sum_freq += 1;
                    }
                }
            }
        }

        let mut cum = [0u32; 257];
        let mut running = 0u32;
        for i in 0..256 {
            cum[i] = running;
            running += freq[i];
        }
        cum[256] = RANS_SCALE;

        // Build inverse lookup map for fast decoding
        let mut symbol_map = [0u8; RANS_SCALE as usize];
        for sym in 0..256 {
            let start = cum[sym] as usize;
            let end = cum[sym + 1] as usize;
            for slot in start..end {
                symbol_map[slot] = sym as u8;
            }
        }

        Self {
            freq,
            cum,
            symbol_map,
        }
    }
}

/// Compress a byte sequence using byte-oriented rANS
pub fn rans_compress(data: &[u8]) -> Vec<u8> {
    if data.is_empty() {
        return Vec::new();
    }

    let table = RansFreqTable::build(data);
    let mut out = Vec::new();

    // 1. Serialize frequencies
    let mut non_zeros: Vec<(u8, u16)> = Vec::new();
    for i in 0..256 {
        if table.freq[i] > 0 {
            non_zeros.push((i as u8, table.freq[i] as u16));
        }
    }
    out.push(non_zeros.len() as u8); // 0 means 256
    for &(sym, f) in &non_zeros {
        out.push(sym);
        out.extend_from_slice(&f.to_le_bytes());
    }

    // 2. Compress data in reverse (rANS is a stack-like LIFO)
    let mut state = RANS_L;
    let mut stream_bytes = Vec::new();

    for &b in data.iter().rev() {
        let sym = b as usize;
        let f = table.freq[sym];
        let c = table.cum[sym];

        // Renormalization: state < ((RANS_L >> RANS_SCALE_BITS) << 8) * f
        let max_state = ((RANS_L >> RANS_SCALE_BITS) << 8) * f;
        while state >= max_state {
            stream_bytes.push((state & 0xFF) as u8);
            state >>= 8;
        }

        // State update
        let q = state / f;
        let r = state % f;
        state = (q << RANS_SCALE_BITS) + c + r;
    }

    // Emit final 32-bit state
    out.extend_from_slice(&state.to_le_bytes());

    // Emit stream bytes in reverse (so decoder reads them FIFO)
    out.extend_from_slice(&(stream_bytes.len() as u32).to_le_bytes());
    for &b in stream_bytes.iter().rev() {
        out.push(b);
    }

    out
}

/// Decompress a byte sequence using byte-oriented rANS
pub fn rans_decompress(data: &[u8], orig_len: usize) -> Result<Vec<u8>, crate::error::DmcError> {
    if orig_len == 0 {
        return Ok(Vec::new());
    }
    if data.is_empty() {
        return Err(crate::error::DmcError::UnexpectedEof {
            expected: 1,
            available: 0,
        });
    }

    let mut offset = 0;
    let non_zero_len = data[offset] as usize;
    let count = if non_zero_len == 0 { 256 } else { non_zero_len };
    offset += 1;

    let mut freq = [0u32; 256];
    for _ in 0..count {
        if offset + 3 > data.len() {
            return Err(crate::error::DmcError::UnexpectedEof {
                expected: offset + 3,
                available: data.len(),
            });
        }
        let sym = data[offset] as usize;
        let f = u16::from_le_bytes([data[offset + 1], data[offset + 2]]) as u32;
        offset += 3;
        freq[sym] = f;
    }

    // Build cumulative frequencies and symbol map
    let mut cum = [0u32; 257];
    let mut running = 0u32;
    for i in 0..256 {
        cum[i] = running;
        running += freq[i];
    }
    cum[256] = RANS_SCALE;

    let mut symbol_map = [0u8; RANS_SCALE as usize];
    for sym in 0..256 {
        let start = cum[sym] as usize;
        let end = cum[sym + 1] as usize;
        for slot in start..end {
            symbol_map[slot] = sym as u8;
        }
    }

    // Read initial 32-bit state
    if offset + 4 > data.len() {
        return Err(crate::error::DmcError::UnexpectedEof {
            expected: offset + 4,
            available: data.len(),
        });
    }
    let mut state = u32::from_le_bytes([
        data[offset],
        data[offset + 1],
        data[offset + 2],
        data[offset + 3],
    ]);
    offset += 4;

    // Read stream bytes
    if offset + 4 > data.len() {
        return Err(crate::error::DmcError::UnexpectedEof {
            expected: offset + 4,
            available: data.len(),
        });
    }
    let num_bytes = u32::from_le_bytes([
        data[offset],
        data[offset + 1],
        data[offset + 2],
        data[offset + 3],
    ]) as usize;
    offset += 4;

    if offset + num_bytes > data.len() {
        return Err(crate::error::DmcError::UnexpectedEof {
            expected: offset + num_bytes,
            available: data.len(),
        });
    }

    let stream = &data[offset..offset + num_bytes];
    let mut stream_idx = 0;
    let mut out = Vec::with_capacity(orig_len);

    for _ in 0..orig_len {
        let slot = (state & (RANS_SCALE - 1)) as usize;
        let sym = symbol_map[slot];
        out.push(sym);

        let f = freq[sym as usize];
        let c = cum[sym as usize];

        // State update
        state = f * (state >> RANS_SCALE_BITS) + (slot as u32) - c;

        // Renormalization
        while state < RANS_L && stream_idx < stream.len() {
            let b = stream[stream_idx] as u32;
            stream_idx += 1;
            state = (state << 8) | b;
        }
    }

    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rans_exact_roundtrip() {
        let test_cases = [
            b"Hello World rANS test".to_vec(),
            vec![42u8; 1000],
            (0..=255).collect::<Vec<u8>>(),
            b"The quick brown fox jumps over the lazy dog".to_vec(),
        ];

        for sample in &test_cases {
            let compressed = rans_compress(sample);
            let decompressed = rans_decompress(&compressed, sample.len()).expect("rANS decompression failed");
            assert_eq!(&decompressed, sample);
        }
    }
}

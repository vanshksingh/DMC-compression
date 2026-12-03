pub mod encoder;
pub mod decoder;

#[cfg(test)]
mod tests {
    use super::decoder::DmcDecoder;
    use super::encoder::DmcEncoder;
    use crate::types::ImageBuffer;

    #[test]
    fn test_codec_palette_mode_roundtrip() {
        let w = 64;
        let h = 64;
        let mut img = ImageBuffer::new(w, h, 3);
        // 4 discrete colors (qualifies for Palette mode)
        let colors = [[255, 0, 0], [0, 255, 0], [0, 0, 255], [255, 255, 0]];
        for y in 0..h {
            for x in 0..w {
                let c = colors[(x / 8 + y / 8) % 4];
                img.set_pixel(0, x, y, c[0]);
                img.set_pixel(1, x, y, c[1]);
                img.set_pixel(2, x, y, c[2]);
            }
        }

        let encoder = DmcEncoder::new();
        let compressed = encoder.encode(img.clone());

        let decoder = DmcDecoder::new();
        let recon = decoder.decode(&compressed).expect("Decoding failed");

        assert_eq!(img.width, recon.width);
        assert_eq!(img.height, recon.height);
        assert_eq!(img.channels, recon.channels);

        for c in 0..3 {
            assert_eq!(img.data[c], recon.data[c]);
        }
    }

    #[test]
    fn test_codec_continuous_gradient_roundtrip() {
        let w = 64;
        let h = 64;
        let mut img = ImageBuffer::new(w, h, 3);
        for y in 0..h {
            for x in 0..w {
                img.set_pixel(0, x, y, ((x * 4 + y * 2) % 256) as i32);
                img.set_pixel(1, x, y, ((x * 3 + y * 5) % 256) as i32);
                img.set_pixel(2, x, y, ((x * 7 + y * 1) % 256) as i32);
            }
        }

        let encoder = DmcEncoder::new();
        let compressed = encoder.encode(img.clone());

        let decoder = DmcDecoder::new();
        let recon = decoder.decode(&compressed).expect("Decoding failed");

        for c in 0..3 {
            assert_eq!(img.data[c], recon.data[c]);
        }
    }

    #[test]
    fn test_codec_grayscale_and_rgba_roundtrip() {
        // Grayscale (1 channel)
        let w = 32;
        let h = 32;
        let mut gray = ImageBuffer::new(w, h, 1);
        for y in 0..h {
            for x in 0..w {
                gray.set_pixel(0, x, y, ((x * 8 + y * 8) % 256) as i32);
            }
        }
        let enc = DmcEncoder::new();
        let comp_gray = enc.encode(gray.clone());
        let dec = DmcDecoder::new();
        let recon_gray = dec.decode(&comp_gray).unwrap();
        assert_eq!(gray.data[0], recon_gray.data[0]);

        // RGBA (4 channels)
        let mut rgba = ImageBuffer::new(w, h, 4);
        for y in 0..h {
            for x in 0..w {
                rgba.set_pixel(0, x, y, (x * 7) as i32 % 256);
                rgba.set_pixel(1, x, y, (y * 5) as i32 % 256);
                rgba.set_pixel(2, x, y, ((x + y) * 3) as i32 % 256);
                rgba.set_pixel(3, x, y, 200); // Alpha
            }
        }
        let comp_rgba = enc.encode(rgba.clone());
        let recon_rgba = dec.decode(&comp_rgba).unwrap();
        for c in 0..4 {
            assert_eq!(rgba.data[c], recon_rgba.data[c]);
        }
    }

    #[test]
    fn test_codec_nlsd_repeating_tiles_roundtrip() {
        let w = 64;
        let h = 64;
        let mut img = ImageBuffer::new(w, h, 3);
        // Repeated 8x8 block across grid
        for by in 0..8 {
            for bx in 0..8 {
                for y in 0..8 {
                    for x in 0..8 {
                        let px = bx * 8 + x;
                        let py = by * 8 + y;
                        img.set_pixel(0, px, py, ((x * 30) % 256) as i32);
                        img.set_pixel(1, px, py, ((y * 30) % 256) as i32);
                        img.set_pixel(2, px, py, (((x + y) * 20) % 256) as i32);
                    }
                }
            }
        }
        let enc = DmcEncoder::new();
        let comp = enc.encode(img.clone());
        let dec = DmcDecoder::new();
        let recon = dec.decode(&comp).unwrap();
        for c in 0..3 {
            assert_eq!(img.data[c], recon.data[c], "NLSD tile mismatch on channel {}", c);
        }
    }

    #[test]
    fn test_codec_rras_periodic_roundtrip() {
        let w = 64;
        let h = 64;
        let mut img = ImageBuffer::new(w, h, 1);
        for y in 0..h {
            for x in 0..w {
                // High frequency oscillatory sawtooth pattern
                let v = ((x * 13 + y * 7) % 256) as i32;
                img.set_pixel(0, x, y, v);
            }
        }
        let enc = DmcEncoder::new();
        let comp = enc.encode(img.clone());
        let dec = DmcDecoder::new();
        let recon = dec.decode(&comp).unwrap();
        assert_eq!(img.data[0], recon.data[0], "RRAS mismatch on grayscale");
    }

    #[test]
    fn test_codec_bitpacked_palette_roundtrip() {
        let w = 32;
        let h = 32;
        let mut img = ImageBuffer::new(w, h, 3);
        // Exactly 2 colors (1-bit packed)
        for y in 0..h {
            for x in 0..w {
                if (x + y) % 2 == 0 {
                    img.set_pixel(0, x, y, 255);
                    img.set_pixel(1, x, y, 255);
                    img.set_pixel(2, x, y, 255);
                } else {
                    img.set_pixel(0, x, y, 0);
                    img.set_pixel(1, x, y, 0);
                    img.set_pixel(2, x, y, 0);
                }
            }
        }
        let enc = DmcEncoder::new();
        let comp = enc.encode(img.clone());
        let dec = DmcDecoder::new();
        let recon = dec.decode(&comp).unwrap();
        for c in 0..3 {
            assert_eq!(img.data[c], recon.data[c], "BitPacked mismatch on channel {}", c);
        }
    }

    #[test]
    fn test_codec_compact_nlsd_roundtrip() {
        let w = 64;
        let h = 64;
        let mut img = ImageBuffer::new(w, h, 3);
        // Create 4 distinct 16x16 blocks repeating across a 4x4 block grid (many unique colors so Palette mode is ineligible)
        for by in 0..4 {
            for bx in 0..4 {
                let blk_id = (bx + by) % 4;
                for y in 0..16 {
                    for x in 0..16 {
                        let px = bx * 16 + x;
                        let py = by * 16 + y;
                        // Use varied continuous values so total color count > 256
                        img.set_pixel(0, px, py, ((blk_id * 50 + x * 3 + y * 2) % 256) as i32);
                        img.set_pixel(1, px, py, ((blk_id * 30 + x * 5 + y * 7) % 256) as i32);
                        img.set_pixel(2, px, py, ((blk_id * 70 + (x ^ y) * 4) % 256) as i32);
                    }
                }
            }
        }
        let enc = DmcEncoder::new();
        let comp = enc.encode(img.clone());
        let dec = DmcDecoder::new();
        let recon = dec.decode(&comp).unwrap();
        for c in 0..3 {
            assert_eq!(img.data[c], recon.data[c], "Compact NLSD mismatch on channel {}", c);
        }
    }
}

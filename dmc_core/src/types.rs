//! Core Data Structures and Image Representations for DMC.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorTransformMode {
    None = 0,
    Gcs = 1,
    YCoCgR = 2,
}

impl ColorTransformMode {
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => ColorTransformMode::Gcs,
            2 => ColorTransformMode::YCoCgR,
            _ => ColorTransformMode::None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PredictorMode {
    None = 0,
    Left = 1,
    Up = 2,
    Average = 3,
    Paeth = 4,
    Med = 5,
    Gap = 6,
    ClampedLinear = 7,
}

impl PredictorMode {
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => PredictorMode::Left,
            2 => PredictorMode::Up,
            3 => PredictorMode::Average,
            4 => PredictorMode::Paeth,
            5 => PredictorMode::Med,
            6 => PredictorMode::Gap,
            7 => PredictorMode::ClampedLinear,
            _ => PredictorMode::None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockMode {
    Constant = 0,
    Palette = 1,
    Predictive = 2,
}

/// Dynamic 32-bit signed integer image buffer supporting 1, 3, or 4 channels.
/// Using i32 internally allows all reversible transforms and differences without clamping or truncation.
#[derive(Clone, Debug)]
pub struct ImageBuffer {
    pub width: usize,
    pub height: usize,
    pub channels: usize,
    /// Channel-planar data: [ch0_pixels, ch1_pixels, ...]
    pub data: Vec<Vec<i32>>,
}

impl ImageBuffer {
    pub fn new(width: usize, height: usize, channels: usize) -> Self {
        let size = width * height;
        let mut data = Vec::with_capacity(channels);
        for _ in 0..channels {
            data.push(vec![0; size]);
        }
        Self {
            width,
            height,
            channels,
            data,
        }
    }

    #[inline(always)]
    pub fn get_pixel(&self, ch: usize, x: usize, y: usize) -> i32 {
        self.data[ch][y * self.width + x]
    }

    #[inline(always)]
    pub fn set_pixel(&mut self, ch: usize, x: usize, y: usize, val: i32) {
        self.data[ch][y * self.width + x] = val;
    }

    /// Converts raw 8-bit interleaved bytes (e.g. from PNG) to planar ImageBuffer
    pub fn from_raw_bytes(width: usize, height: usize, channels: usize, bytes: &[u8]) -> Self {
        let mut img = Self::new(width, height, channels);
        for y in 0..height {
            for x in 0..width {
                let idx = (y * width + x) * channels;
                for c in 0..channels {
                    img.set_pixel(c, x, y, bytes[idx + c] as i32);
                }
            }
        }
        img
    }

    /// Converts planar ImageBuffer back to raw 8-bit interleaved bytes
    pub fn to_raw_bytes(&self) -> Vec<u8> {
        let mut bytes = vec![0u8; self.width * self.height * self.channels];
        for y in 0..self.height {
            for x in 0..self.width {
                let idx = (y * self.width + x) * self.channels;
                for c in 0..self.channels {
                    let val = self.get_pixel(c, x, y);
                    bytes[idx + c] = val.clamp(0, 255) as u8;
                }
            }
        }
        bytes
    }
}


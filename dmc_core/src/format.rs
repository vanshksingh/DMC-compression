//! Binary Container and File Format Specification for DMC 5.0 and Legacy DMC Versions.

use crate::checksum::crc16_ccitt;
use crate::error::DmcError;

pub const DMC2_MAGIC: [u8; 4] = *b"DMC2";
pub const DMC3_MAGIC: [u8; 4] = *b"DMC3";
pub const DMC4_MAGIC: [u8; 4] = *b"DMC4";
pub const DMC5_MAGIC: [u8; 4] = *b"DMC5";
pub const DMC_MAGIC: [u8; 4] = DMC5_MAGIC;

pub const HEADER_SIZE: usize = 20; // Legacy DMC2-4 header size
pub const DMC5_FILE_HEADER_SIZE: usize = 18;
pub const DMC5_CHUNK_HEADER_SIZE: usize = 13;

// DMC 5.0 Codec Identifiers
pub const CODEC_STORED: u8 = 0;
pub const CODEC_FALLBACK_ZSTD: u8 = 1;
pub const CODEC_FALLBACK_MIXING: u8 = 2;
pub const CODEC_IMAGE_SPEC: u8 = 3;
pub const CODEC_MESH_SPEC: u8 = 4;
pub const CODEC_GCODE_SPEC: u8 = 5;
pub const CODEC_AUDIO_SPEC: u8 = 6;
pub const CODEC_TABULAR_SPEC: u8 = 7;
pub const CODEC_TENSOR_SPEC: u8 = 8;
pub const CODEC_NUMERIC_SPEC: u8 = 8;
pub const CODEC_POINTCLOUD_SPEC: u8 = 9;
pub const CODEC_TEXT_SPEC: u8 = 10;
pub const CODEC_FALLBACK_BZIP2: u8 = 11;
pub const CODEC_FALLBACK_BROTLI: u8 = 12;
pub const CODEC_CONTAINER_SPEC: u8 = 13;
pub const CODEC_DMC6_PAQ: u8 = 0x20;

/// File header for DMC 5.0 container format.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dmc5Header {
    pub magic: [u8; 4],
    pub version: u8,
    pub flags: u8,
    pub original_len: u64,
    pub chunk_count: u16,
    pub header_crc16: u16,
}

impl Dmc5Header {
    pub fn new(original_len: u64, chunk_count: u16, flags: u8) -> Self {
        let mut header = Self {
            magic: DMC5_MAGIC,
            version: 5,
            flags,
            original_len,
            chunk_count,
            header_crc16: 0,
        };
        let mut buf = [0u8; 16];
        buf[0..4].copy_from_slice(&header.magic);
        buf[4] = header.version;
        buf[5] = header.flags;
        buf[6..14].copy_from_slice(&header.original_len.to_le_bytes());
        buf[14..16].copy_from_slice(&header.chunk_count.to_le_bytes());
        header.header_crc16 = crc16_ccitt(&buf);
        header
    }

    pub fn to_bytes(&self) -> [u8; DMC5_FILE_HEADER_SIZE] {
        let mut buf = [0u8; DMC5_FILE_HEADER_SIZE];
        buf[0..4].copy_from_slice(&self.magic);
        buf[4] = self.version;
        buf[5] = self.flags;
        buf[6..14].copy_from_slice(&self.original_len.to_le_bytes());
        buf[14..16].copy_from_slice(&self.chunk_count.to_le_bytes());
        buf[16..18].copy_from_slice(&self.header_crc16.to_le_bytes());
        buf
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, DmcError> {
        if bytes.len() < DMC5_FILE_HEADER_SIZE {
            return Err(DmcError::UnexpectedEof {
                expected: DMC5_FILE_HEADER_SIZE,
                available: bytes.len(),
            });
        }
        let mut magic = [0u8; 4];
        magic.copy_from_slice(&bytes[0..4]);
        if magic != DMC5_MAGIC {
            return Err(DmcError::InvalidMagic(magic));
        }
        let version = bytes[4];
        if version != 5 {
            return Err(DmcError::UnsupportedVersion(version));
        }
        let flags = bytes[5];
        let original_len = u64::from_le_bytes([
            bytes[6], bytes[7], bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13],
        ]);
        let chunk_count = u16::from_le_bytes([bytes[14], bytes[15]]);
        let header_crc16 = u16::from_le_bytes([bytes[16], bytes[17]]);

        let calculated_crc = crc16_ccitt(&bytes[0..16]);
        if calculated_crc != header_crc16 {
            return Err(DmcError::HeaderChecksumMismatch {
                expected: header_crc16,
                found: calculated_crc,
            });
        }

        Ok(Self {
            magic,
            version,
            flags,
            original_len,
            chunk_count,
            header_crc16,
        })
    }
}

/// Chunk header for DMC 5.0 container.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dmc5ChunkHeader {
    pub codec_id: u8,
    pub uncompressed_len: u32,
    pub compressed_len: u32,
    pub chunk_crc32c: u32,
}

impl Dmc5ChunkHeader {
    pub fn new(codec_id: u8, uncompressed_len: u32, compressed_len: u32, chunk_crc32c: u32) -> Self {
        Self {
            codec_id,
            uncompressed_len,
            compressed_len,
            chunk_crc32c,
        }
    }

    pub fn to_bytes(&self) -> [u8; DMC5_CHUNK_HEADER_SIZE] {
        let mut buf = [0u8; DMC5_CHUNK_HEADER_SIZE];
        buf[0] = self.codec_id;
        buf[1..5].copy_from_slice(&self.uncompressed_len.to_le_bytes());
        buf[5..9].copy_from_slice(&self.compressed_len.to_le_bytes());
        buf[9..13].copy_from_slice(&self.chunk_crc32c.to_le_bytes());
        buf
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, DmcError> {
        if bytes.len() < DMC5_CHUNK_HEADER_SIZE {
            return Err(DmcError::UnexpectedEof {
                expected: DMC5_CHUNK_HEADER_SIZE,
                available: bytes.len(),
            });
        }
        let codec_id = bytes[0];
        let uncompressed_len = u32::from_le_bytes([bytes[1], bytes[2], bytes[3], bytes[4]]);
        let compressed_len = u32::from_le_bytes([bytes[5], bytes[6], bytes[7], bytes[8]]);
        let chunk_crc32c = u32::from_le_bytes([bytes[9], bytes[10], bytes[11], bytes[12]]);

        Ok(Self {
            codec_id,
            uncompressed_len,
            compressed_len,
            chunk_crc32c,
        })
    }
}

// -----------------------------------------------------------------------------
// Legacy DMC 2/3/4 Formats (Preserved for compatibility and fallback)
// -----------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PipelineMode {
    Palette = 0,
    Continuous2D = 1,
    RecursiveResidual = 2,
    NonLocalDictionary = 3,
    MeshSTL = 4,
    MeshPLY = 5,
    GCode = 6,
    PlanarSpectral = 7,
}

impl PipelineMode {
    pub fn from_u8(v: u8) -> Self {
        match v {
            0 => PipelineMode::Palette,
            1 => PipelineMode::Continuous2D,
            2 => PipelineMode::RecursiveResidual,
            3 => PipelineMode::NonLocalDictionary,
            4 => PipelineMode::MeshSTL,
            5 => PipelineMode::MeshPLY,
            6 => PipelineMode::GCode,
            7 => PipelineMode::PlanarSpectral,
            _ => PipelineMode::Continuous2D,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntropyStrategy {
    Default = 0,
    Filtered = 1,
    BitPacked = 2,
}

impl EntropyStrategy {
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => EntropyStrategy::Filtered,
            2 => EntropyStrategy::BitPacked,
            _ => EntropyStrategy::Default,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DmcHeader {
    pub magic: [u8; 4],
    pub width: u32,
    pub height: u32,
    pub channels: u8,
    pub pipeline_mode: PipelineMode,
    pub submode: u8,
    pub entropy_strategy: EntropyStrategy,
    pub payload_size: u32,
}

impl DmcHeader {
    pub fn new(
        width: u32,
        height: u32,
        channels: u8,
        pipeline_mode: PipelineMode,
        submode: u8,
        entropy_strategy: EntropyStrategy,
        payload_size: u32,
    ) -> Self {
        Self {
            magic: DMC4_MAGIC,
            width,
            height,
            channels,
            pipeline_mode,
            submode,
            entropy_strategy,
            payload_size,
        }
    }

    pub fn to_bytes(&self) -> [u8; HEADER_SIZE] {
        let mut buf = [0u8; HEADER_SIZE];
        buf[0..4].copy_from_slice(&self.magic);
        buf[4..8].copy_from_slice(&self.width.to_le_bytes());
        buf[8..12].copy_from_slice(&self.height.to_le_bytes());
        buf[12] = self.channels;
        buf[13] = self.pipeline_mode as u8;
        buf[14] = self.submode;
        buf[15] = self.entropy_strategy as u8;
        buf[16..20].copy_from_slice(&self.payload_size.to_le_bytes());
        buf
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() < HEADER_SIZE {
            return Err("Input too short for DMC header".to_string());
        }
        if &bytes[0..4] != DMC2_MAGIC && &bytes[0..4] != DMC3_MAGIC && &bytes[0..4] != DMC4_MAGIC {
            return Err("Invalid DMC signature (expected DMC2, DMC3, or DMC4)".to_string());
        }

        let mut magic = [0u8; 4];
        magic.copy_from_slice(&bytes[0..4]);

        let width = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
        let height = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
        let channels = bytes[12];
        let pipeline_mode = PipelineMode::from_u8(bytes[13]);
        let submode = bytes[14];
        let entropy_strategy = EntropyStrategy::from_u8(bytes[15]);
        let payload_size = u32::from_le_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);

        if pipeline_mode != PipelineMode::MeshSTL
            && pipeline_mode != PipelineMode::MeshPLY
            && pipeline_mode != PipelineMode::GCode
            && channels != 1 && channels != 3 && channels != 4
        {
            return Err(format!("Unsupported channel count: {}", channels));
        }

        Ok(Self {
            magic,
            width,
            height,
            channels,
            pipeline_mode,
            submode,
            entropy_strategy,
            payload_size,
        })
    }
}

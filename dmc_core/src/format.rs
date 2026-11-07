//! Binary Container and File Format Specification for DMC v4.

pub const DMC2_MAGIC: [u8; 4] = *b"DMC2";
pub const DMC3_MAGIC: [u8; 4] = *b"DMC3";
pub const DMC4_MAGIC: [u8; 4] = *b"DMC4";
pub const DMC_MAGIC: [u8; 4] = DMC4_MAGIC;
pub const HEADER_SIZE: usize = 20;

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
    pub submode: u8, // Palette size K or ColorTransformMode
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
            magic: DMC_MAGIC,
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

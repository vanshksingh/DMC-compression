//! Hardened Error Handling for DMC 5.0.

use std::fmt;

#[derive(Debug)]
pub enum DmcError {
    InvalidMagic([u8; 4]),
    UnsupportedVersion(u8),
    HeaderChecksumMismatch { expected: u16, found: u16 },
    ChunkChecksumMismatch { chunk_index: usize, expected: u32, found: u32 },
    DecompressedSizeExceeded { max_allowed: usize, requested: usize },
    DecompressedSizeMismatch { expected: usize, actual: usize },
    UnexpectedEof { expected: usize, available: usize },
    InvalidCodec(u8),
    CorruptPayload(String),
    VerificationFailed(String),
    Io(std::io::Error),
}

impl fmt::Display for DmcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DmcError::InvalidMagic(m) => write!(f, "Invalid DMC magic: {:?}", m),
            DmcError::UnsupportedVersion(v) => write!(f, "Unsupported DMC version: {}", v),
            DmcError::HeaderChecksumMismatch { expected, found } => {
                write!(f, "Header CRC16 mismatch: expected 0x{:04X}, found 0x{:04X}", expected, found)
            }
            DmcError::ChunkChecksumMismatch { chunk_index, expected, found } => {
                write!(
                    f,
                    "Chunk {} CRC32C mismatch: expected 0x{:08X}, found 0x{:08X}",
                    chunk_index, expected, found
                )
            }
            DmcError::DecompressedSizeExceeded { max_allowed, requested } => {
                write!(
                    f,
                    "Decompressed size cap exceeded: requested {} bytes, max allowed is {}",
                    requested, max_allowed
                )
            }
            DmcError::DecompressedSizeMismatch { expected, actual } => {
                write!(
                    f,
                    "Decompressed size mismatch: expected {} bytes, decoded {}",
                    expected, actual
                )
            }
            DmcError::UnexpectedEof { expected, available } => {
                write!(
                    f,
                    "Unexpected EOF in DMC stream: needed {} bytes, only {} bytes available",
                    expected, available
                )
            }
            DmcError::InvalidCodec(c) => write!(f, "Invalid or unknown codec ID: {}", c),
            DmcError::CorruptPayload(msg) => write!(f, "Corrupted DMC payload: {}", msg),
            DmcError::VerificationFailed(msg) => write!(f, "Self-verification failed: {}", msg),
            DmcError::Io(err) => write!(f, "I/O error: {}", err),
        }
    }
}

impl std::error::Error for DmcError {}

impl From<std::io::Error> for DmcError {
    fn from(err: std::io::Error) -> Self {
        DmcError::Io(err)
    }
}


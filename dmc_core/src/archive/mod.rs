//! DMC 7.0 Multi-File Solid Archive Architecture.
//! Features:
//! - Container Opening (ZIP, DOCX, XLSX, PPTX, GZ, PNG, PDF)
//! - Solid Similarity Sorting
//! - Content-Defined Deduplication
//! - High-Order Context Mixing and Tuned Multi-Strategy Backend
//! - 100% Bit-Exact Round-Trip Verification

pub mod container_opener;
pub mod pdf;
pub mod solid;

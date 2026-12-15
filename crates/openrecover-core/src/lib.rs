use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum OpenRecoverError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid input: {0}")]
    InvalidInput(String),
    #[error("external tool failed: {0}")]
    ExternalTool(String),
}

pub type Result<T> = std::result::Result<T, OpenRecoverError>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaType {
    Jpeg,
    Png,
    Mp4,
    Heic,
}

impl std::str::FromStr for MediaType {
    type Err = OpenRecoverError;
    fn from_str(value: &str) -> Result<Self> {
        match value.to_ascii_lowercase().as_str() {
            "jpg" | "jpeg" => Ok(Self::Jpeg),
            "png" => Ok(Self::Png),
            "mp4" => Ok(Self::Mp4),
            "heic" | "heif" => Ok(Self::Heic),
            _ => Err(OpenRecoverError::InvalidInput(format!(
                "unsupported media type: {value}"
            ))),
        }
    }
}

impl MediaType {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Jpeg => "jpg",
            Self::Png => "png",
            Self::Mp4 => "mp4",
            Self::Heic => "heic",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum RecoveryConfidence {
    High,
    Medium,
    Low,
    Unrecoverable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecoveryStatus {
    Complete,
    Partial,
    SignatureOnly,
    Unrecoverable,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileSignature {
    pub media_type: MediaType,
    pub offset: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecoveryCandidate {
    pub signature: FileSignature,
    pub estimated_length: Option<u64>,
    pub provenance: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValidationResult {
    pub structurally_valid: bool,
    pub complete: bool,
    pub decodable: Option<bool>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub duration_seconds: Option<f64>,
    pub messages: Vec<String>,
    pub confidence: RecoveryConfidence,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecoveredFile {
    pub path: PathBuf,
    /// Location read during recovery, distinct from the exported copy.
    #[serde(default)]
    pub source_path: Option<String>,
    /// Original file location when directory or trash metadata preserves it.
    /// Carved signatures do not establish an original filename or folder.
    #[serde(default)]
    pub original_path: Option<String>,
    pub source_offset: u64,
    pub length: u64,
    pub media_type: MediaType,
    pub status: RecoveryStatus,
    pub confidence: RecoveryConfidence,
    pub sha256: String,
    pub provenance: String,
    pub validation: ValidationResult,
}

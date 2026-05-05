use serde::{Deserialize, Serialize};
use std::error::Error;

/// Shared error type for blocking conversion and probing work.
pub type DynError = Box<dyn Error + Send + Sync + 'static>;

/// Media kind is shared across file discovery, UI metadata, and conversion routing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MediaKind {
    /// Apple HEIC still image.
    Heic,
    /// Apple MOV video.
    Mov,
    /// Unsupported or unknown media type.
    Unknown,
}

/// File metadata surfaced to the UI for each selected source file.
#[derive(Serialize)]
pub struct MediaFileInfo {
    /// Absolute input path selected by the user.
    pub full_path: String,
    /// Display name shown in the file table.
    pub name: String,
    /// File size in bytes.
    pub size_bytes: u64,
    /// Resolved pixel dimensions for supported files.
    pub resolution: (u32, u32),
    /// Media kind detected from the file extension.
    pub media_kind: MediaKind,
}

/// A single input/output pair passed to the converter.
#[derive(Deserialize)]
pub struct ConversionPair {
    /// Absolute source file path.
    pub input_path: String,
    /// Final output file path to write.
    pub output_path: String,
}

/// Conversion job payload sent from the frontend.
#[derive(Deserialize)]
pub struct ConversionBundle {
    /// All file pairs queued for conversion.
    pub file_names: Vec<ConversionPair>,
    /// JPEG quality, used for HEIC/HEIF conversions.
    pub quality: u32,
    /// Maximum number of concurrent blocking jobs.
    pub n_jobs: usize,
}

/// Progress state reported to the frontend for each file.
#[derive(Clone, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ConversionStatus {
    /// Conversion has started.
    Started,
    /// Conversion completed successfully.
    Completed,
    /// Conversion failed.
    Error,
}

/// Progress event payload emitted over the Tauri event bus.
#[derive(Clone, Serialize)]
pub struct ProgressUpdate {
    /// File name associated with the progress event.
    pub filename: String,
    /// Current conversion status.
    pub status: ConversionStatus,
}

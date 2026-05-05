use serde::{Deserialize, Serialize};
use std::error::Error;

pub type DynError = Box<dyn Error + Send + Sync + 'static>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MediaKind {
    Heic,
    Mov,
    Unknown,
}

#[derive(Serialize)]
pub struct MediaFileInfo {
    pub full_path: String,
    pub name: String,
    pub size_bytes: u64,
    pub resolution: (u32, u32),
    pub media_kind: MediaKind,
}

#[derive(Deserialize)]
pub struct ConversionPair {
    pub input_path: String,
    pub output_path: String,
}

#[derive(Deserialize)]
pub struct ConversionBundle {
    pub file_names: Vec<ConversionPair>,
    pub quality: u32,
    pub n_jobs: usize,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ConversionStatus {
    Started,
    Completed,
    Error,
}

#[derive(Clone, Serialize)]
pub struct ProgressUpdate {
    pub filename: String,
    pub status: ConversionStatus,
}

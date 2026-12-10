use std::error::Error;
use std::path::{Path, PathBuf};

pub type DynError = Box<dyn Error + Send + Sync + 'static>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaKind {
    Heic,
    Mov,
    Unknown,
}

#[derive(Debug)]
pub struct MediaFileInfo {
    pub full_path: String,
    pub name: String,
    pub size_bytes: u64,
    pub duration_secs: Option<f64>,
    pub resolution: (u32, u32),
    pub media_kind: MediaKind,
}

#[derive(Clone, Debug)]
pub struct ConversionPair {
    pub input_path: String,
    pub output_path: String,
}

pub struct ConversionBundle {
    pub file_names: Vec<ConversionPair>,
    pub quality: u32,
    pub n_jobs: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum ConversionStatus {
    #[default]
    Idle,
    Started,
    Completed,
    Error,
}

#[derive(Debug)]
pub struct ProgressUpdate {
    pub filename: String,
    pub status: ConversionStatus,
    pub error: Option<String>,
}

#[derive(Clone, Debug)]
pub struct ConversionSettings {
    pub output_dir: Option<PathBuf>,
    pub quality: u32,
    pub n_jobs: usize,
}

impl Default for ConversionSettings {
    fn default() -> Self {
        let max = max_jobs();
        Self {
            output_dir: None,
            quality: 75,
            n_jobs: (max * 9).div_ceil(10).clamp(1, max),
        }
    }
}

impl ConversionSettings {
    pub fn normalize(&mut self) {
        self.quality = self.quality.clamp(1, 100);
        self.n_jobs = self.n_jobs.clamp(1, max_jobs());
    }
}

pub fn max_jobs() -> usize {
    num_cpus::get_physical().max(1)
}

pub fn output_path(input: &Path, kind: MediaKind, output_dir: Option<&Path>) -> PathBuf {
    let name = input.with_extension(if kind == MediaKind::Mov { "mp4" } else { "jpg" });
    match output_dir {
        Some(dir) => dir.join(name.file_name().expect("source file has a name")),
        None => name,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn output_paths_keep_stems_and_route_formats() {
        assert_eq!(
            output_path(Path::new("photos/a.b.HEIF"), MediaKind::Heic, None),
            PathBuf::from("photos/a.b.jpg")
        );
        assert_eq!(
            output_path(
                Path::new("videos/a.MOV"),
                MediaKind::Mov,
                Some(Path::new("out"))
            ),
            PathBuf::from("out/a.mp4")
        );
    }
    #[test]
    fn settings_stay_in_supported_bounds() {
        let mut settings = ConversionSettings {
            quality: 0,
            n_jobs: 0,
            output_dir: None,
        };
        settings.normalize();
        assert_eq!((settings.quality, settings.n_jobs), (1, 1));
        settings.quality = u32::MAX;
        settings.n_jobs = usize::MAX;
        settings.normalize();
        assert_eq!((settings.quality, settings.n_jobs), (100, max_jobs()));
        let defaults = ConversionSettings::default();
        assert!((1..=max_jobs()).contains(&defaults.n_jobs));
    }
}

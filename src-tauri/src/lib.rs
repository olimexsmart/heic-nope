use futures::stream::{self, StreamExt};
use image::{ImageBuffer, RgbImage};
use libheif_rs::{ColorSpace, HeifContext, LibHeif, RgbChroma};
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::path::Path;
use tauri::{async_runtime, AppHandle, Emitter};

#[derive(Serialize)]
pub struct HeicFileInfo {
    pub full_path: String,
    pub name: String,
    pub size_bytes: u64,
    pub resolution: (u32, u32),

}

#[tauri::command]
fn get_heic_file_infos(paths: Vec<String>) -> Vec<HeicFileInfo> {
    let mut infos = Vec::new();

    for path_str in paths {
        let path = Path::new(&path_str);
        // File name
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("unknown")
            .to_string();
        // File size
        let size_bytes = fs::metadata(path).unwrap().len();
        // Open HEIC and get resolution
        let ctx = HeifContext::read_from_file(&path_str);
        let resolution = match ctx {
            Ok(c) => match c.primary_image_handle() {
                Ok(h) => (h.width(), h.height()),
                Err(_) => (0, 0),
            },
            Err(_) => (0, 0),
        };

        infos.push(HeicFileInfo {
            full_path: path_str,
            name: name,
            size_bytes: size_bytes,
            resolution: resolution,
        });
    }

    infos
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
enum ConversionStatus {
    Idle,
    Started,
    Completed,
    Error,
}

#[derive(Clone, Serialize)]
struct ProgressUpdate {
    filename: String,
    status: ConversionStatus,
}

#[tauri::command]
async fn convert_image_task(
    app_handle: AppHandle,
    to_convert: ConversionBundle,
) -> Result<String, String> {
    let total = to_convert.file_names.len();
    let quality = to_convert.quality.clamp(1, 100) as u8;
    let n_jobs = to_convert.n_jobs.max(1);

    let mut success_count = 0usize;
    let mut error_count = 0usize;

    let mut stream = stream::iter(to_convert.file_names.into_iter().map(move |pair| {
        let app = app_handle.clone();
        let q = quality;
        let input_filename = pair.input_path.clone();

        async move {
            // Emit "started" status
            let _ = app.emit(
                "conversion-progress",
                ProgressUpdate {
                    filename: input_filename.clone(),
                    status: ConversionStatus::Started,
                },
            );

            let result = async_runtime::spawn_blocking(
                move || -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
                    let ctx = HeifContext::read_from_file(&pair.input_path)?;
                    let handle = ctx.primary_image_handle()?;

                    let lib_heif = LibHeif::new();
                    let image = lib_heif.decode(&handle, ColorSpace::Rgb(RgbChroma::Rgb), None)?;

                    let planes = image.planes();
                    let interleaved = planes
                        .interleaved
                        .as_ref()
                        .ok_or("Expected interleaved RGB data, but found none")?;

                    let width = interleaved.width as u32;
                    let height = interleaved.height as u32;
                    let data = interleaved.data.to_vec();

                    let buffer: RgbImage = ImageBuffer::from_raw(width, height, data)
                        .ok_or("Failed to convert raw interleaved data into ImageBuffer")?;

                    let file = File::create(&pair.output_path)?;
                    image::codecs::jpeg::JpegEncoder::new_with_quality(file, q)
                        .encode_image(&buffer)?;

                    Ok(())
                },
            )
            .await;

            // Emit final status (completed or error)
            let status = match result {
                Ok(Ok(())) => ConversionStatus::Completed,
                Ok(Err(_)) | Err(_) => ConversionStatus::Error,
            };

            let _ = app.emit(
                "conversion-progress",
                ProgressUpdate {
                    filename: input_filename.clone(),
                    status: status.clone(),
                },
            );

            (input_filename, status)
        }
    }))
    .buffer_unordered(n_jobs);

    while let Some((_filename, status)) = stream.next().await {
        match status {
            ConversionStatus::Completed => success_count += 1,
            ConversionStatus::Error => error_count += 1,
            _ => {}
        }
    }

    if error_count == 0 {
        Ok(format!("Successfully converted all {} files", total))
    } else {
        Ok(format!(
            "Converted {}/{} files. {} failed",
            success_count, total, error_count
        ))
    }
}

#[tauri::command]
async fn get_n_cpus() -> usize {
    num_cpus::get_physical()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            get_heic_file_infos,
            convert_image_task,
            get_n_cpus
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

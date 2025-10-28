use image::{ImageBuffer, RgbImage};
use libheif_rs::{ColorSpace, HeifContext, LibHeif, RgbChroma};
use serde::{Serialize, Deserialize};
use std::fs;
use std::fs::File;
use std::path::Path;
use tauri::{AppHandle, Emitter, async_runtime};
use futures::{FutureExt, stream::{self, StreamExt}}; 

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

#[derive(Serialize, Clone)]
struct ProgressUpdate {
    file: String,
    success: bool,
    message: String,
    completed: usize,
    total: usize,
}

#[tauri::command]
async fn convert_image_task(app_handle: AppHandle, to_convert: ConversionBundle) -> Result<String, String> {
    let total = to_convert.file_names.len();
    let quality = to_convert.quality.clamp(1, 100) as u8;
    let n_jobs = to_convert.n_jobs.max(1);
    let app_for_final = app_handle.clone();
    let mut completed = 0usize;
    
    let results = stream::iter(to_convert.file_names.into_iter().map(move |pair| {
        let app = app_handle.clone();
        let q = quality;
        let input_path = pair.input_path.clone();
        async_runtime::spawn_blocking(move || -> Result<String, Box<dyn std::error::Error + Send + Sync>> {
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

            Ok(format!("✅ Converted {} → {}", pair.input_path, pair.output_path))
        })
        .then(move |res| {
            // Send event for progress
            async move {
                let (success, msg) = match res {
                    Ok(Ok(msg)) => (true, msg),
                    Ok(Err(e)) => (false, format!("❌ {}", e)),
                    Err(e) => (false, format!("❌ Join error: {}", e)),
                };

                // Emit progress event
                let _ = app.emit(
                    "conversion-progress",
                    ProgressUpdate {
                        file: input_path,
                        success,
                        message: msg.clone(),
                        completed: 0, // we’ll update later
                        total: 0,
                    },
                );

                (success, msg)
            }
        })
    }))
    .buffer_unordered(n_jobs)
    .collect::<Vec<_>>()
    .await;

    // Send final completion event
    for (_i, (_success, msg)) in results.iter().enumerate() {
        completed += 1;
        let _ = app_for_final.emit(
            "conversion-progress",
            ProgressUpdate {
                file: format!("{} of {}", completed, total),
                success: true,
                message: msg.clone(),
                completed,
                total,
            },
        );
    }

    Ok(format!("✅ Completed conversion of {} files", total))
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

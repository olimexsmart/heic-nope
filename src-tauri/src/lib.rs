use image::{ImageBuffer, RgbImage};
use libheif_rs::{ColorSpace, HeifContext, LibHeif, RgbChroma};
use std::fs;
use std::fs::File;
use std::path::Path;
use tauri::async_runtime;

#[derive(serde::Serialize)]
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
        // let handle = ctx.unwrap().primary_image_handle();
        // let width = handle.width();
        // let height = handle.height();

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

#[derive(serde::Deserialize)]
pub struct ConversionBundle {
    pub input_path: String,
    pub output_path: String,
    pub quality: u32,
}

#[tauri::command]
async fn convert_image_task(to_convert: ConversionBundle) -> Result<String, String> {
    print!("bomber");
    let result = async_runtime::spawn_blocking(
        move || -> Result<String, Box<dyn std::error::Error + Send + Sync>> {
            let ctx = HeifContext::read_from_file(&to_convert.input_path)?;
            let handle = ctx.primary_image_handle()?;

            let lib_heif = LibHeif::new();
            let image = lib_heif.decode(&handle, ColorSpace::Rgb(RgbChroma::Rgb), None)?;

            // Extract interleaved RGB pixel data
            let planes = image.planes();
            let interleaved = planes
                .interleaved
                .as_ref()
                .ok_or("Expected interleaved RGB data, but found none")?;

            let width = interleaved.width as u32;
            let height = interleaved.height as u32;
            let data: Vec<u8> = interleaved.data.to_vec();

            // Create ImageBuffer
            let buffer: RgbImage = ImageBuffer::from_raw(width, height, data)
                .ok_or("Failed to convert raw interleaved data into ImageBuffer")?;

            // Save as JPEG
            let file = File::create(&to_convert.output_path)?;
            let quality = to_convert.quality.clamp(1, 100) as u8;
            image::codecs::jpeg::JpegEncoder::new_with_quality(file, quality)
                .encode_image(&buffer)?;

            Ok(format!(
                "✅ Converted {} → {}",
                to_convert.input_path, to_convert.output_path
            ))
        },
    )
    .await
    .map_err(|e| e.to_string())?; // Join error from spawn_blocking

    // Map inner result error to string for Tauri
    result.map_err(|e| e.to_string())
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

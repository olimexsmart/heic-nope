mod conversion;
mod image_conversion;
mod ffmpeg;
mod media;
mod types;

// Keep the Tauri entrypoint thin and delegate the real work to focused modules.
pub use conversion::{convert_media_task, get_n_cpus};
pub use media::get_media_file_infos;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Register the commands that the frontend invokes through Tauri.
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            get_media_file_infos,
            convert_media_task,
            get_n_cpus
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

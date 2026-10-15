mod conversion;
mod ffmpeg;
mod image_conversion;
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
        .setup(|app| {
            tauri::WebviewWindowBuilder::from_config(app, &app.config().app.windows[0])?
                .on_navigation(|url| {
                    let bundled = (url.scheme() == "tauri" && url.host_str() == Some("localhost"))
                        || (matches!(url.scheme(), "http" | "https")
                            && url.host_str() == Some("tauri.localhost")
                            && url.port().is_none());
                    let development = cfg!(debug_assertions)
                        && url.scheme() == "http"
                        && url.host_str() == Some("localhost")
                        && url.port() == Some(1420);
                    bundled || development
                })
                .on_new_window(|_, _| tauri::webview::NewWindowResponse::Deny)
                .build()?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_media_file_infos,
            convert_media_task,
            get_n_cpus
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

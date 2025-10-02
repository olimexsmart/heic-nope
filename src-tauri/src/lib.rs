use libheif_rs::HeifContext;
use std::fs;
use std::path::Path;

#[derive(Debug, serde::Serialize)]
pub struct HeicFileInfo {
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
        let name = path.file_name()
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
                Err(_) => (0,0)
            },
            Err(_) => (0,0)
        };

        infos.push(HeicFileInfo {
            name,
            size_bytes,
            resolution: resolution,
        });
    }

    infos
}


#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![get_heic_file_infos])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
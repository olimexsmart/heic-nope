use crate::ffmpeg::resolve_ffprobe_binary;
use crate::types::{MediaFileInfo, MediaKind};
use libheif_rs::HeifContext;
use serde_json::Value;
use std::fs;
use std::path::Path;
use tauri::AppHandle;

pub fn detect_media_kind(path: &Path) -> MediaKind {
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .map(|value| value.to_ascii_lowercase());

    match extension.as_deref() {
        Some("heic") | Some("heif") => MediaKind::Heic,
        Some("mov") => MediaKind::Mov,
        _ => MediaKind::Unknown,
    }
}

fn get_heic_resolution(path_str: &str) -> (u32, u32) {
    match HeifContext::read_from_file(path_str) {
        Ok(ctx) => match ctx.primary_image_handle() {
            Ok(handle) => (handle.width(), handle.height()),
            Err(_) => (0, 0),
        },
        Err(_) => (0, 0),
    }
}

fn probe_mov_resolution(path_str: &str, ffprobe_path: &Path) -> (u32, u32) {
    let output = std::process::Command::new(ffprobe_path)
        .arg("-v")
        .arg("error")
        .arg("-select_streams")
        .arg("v:0")
        .arg("-show_entries")
        .arg("stream=width,height")
        .arg("-of")
        .arg("json")
        .arg(path_str)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .output();

    match output {
        Ok(output) if output.status.success() => {
            let json: Value = match serde_json::from_slice(&output.stdout) {
                Ok(value) => value,
                Err(_) => return (0, 0),
            };

            let stream = json
                .get("streams")
                .and_then(|streams| streams.as_array())
                .and_then(|streams| streams.first());

            let width = stream
                .and_then(|stream| stream.get("width"))
                .and_then(|width| width.as_u64())
                .unwrap_or(0) as u32;
            let height = stream
                .and_then(|stream| stream.get("height"))
                .and_then(|height| height.as_u64())
                .unwrap_or(0) as u32;

            (width, height)
        }
        _ => (0, 0),
    }
}

#[tauri::command]
pub fn get_media_file_infos(app_handle: AppHandle, paths: Vec<String>) -> Vec<MediaFileInfo> {
    let mut infos = Vec::new();
    let ffprobe_path = resolve_ffprobe_binary(&app_handle);

    for path_str in paths {
        let path = Path::new(&path_str);
        let media_kind = detect_media_kind(path);

        if media_kind == MediaKind::Unknown {
            continue;
        }

        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("unknown")
            .to_string();
        let size_bytes = fs::metadata(path)
            .map(|metadata| metadata.len())
            .unwrap_or(0);
        let resolution = match media_kind {
            MediaKind::Heic => get_heic_resolution(&path_str),
            MediaKind::Mov => probe_mov_resolution(&path_str, &ffprobe_path),
            MediaKind::Unknown => (0, 0),
        };

        infos.push(MediaFileInfo {
            full_path: path_str,
            name,
            size_bytes,
            resolution,
            media_kind,
        });
    }

    infos
}

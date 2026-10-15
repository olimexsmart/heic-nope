use crate::ffmpeg::resolve_ffprobe_binary;
use crate::types::{MediaFileInfo, MediaKind};
use libheif_rs::HeifContext;
use serde_json::Value;
use std::fs;
use std::path::Path;
use tauri::AppHandle;

/// Classify files by the formats this app knows how to handle.
pub fn detect_media_kind(path: &Path) -> MediaKind {
    // The app only accepts the formats it knows how to inspect and convert.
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
    // libheif can inspect HEIC dimensions without decoding the full frame.
    match HeifContext::read_from_file(path_str) {
        Ok(ctx) => match ctx.primary_image_handle() {
            Ok(handle) => (handle.width(), handle.height()),
            Err(_) => (0, 0),
        },
        Err(_) => (0, 0),
    }
}

fn probe_mov_resolution(path_str: &str, ffprobe_path: &Path) -> (u32, u32) {
    // ffprobe reports the primary video stream dimensions; that is what we surface in the table.
    // This is intentionally separate from conversion so file discovery stays fast and cheap.
    let output = std::process::Command::new(ffprobe_path)
        .args(["-protocol_whitelist", "file"])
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
            // Parse the JSON output so we only depend on stable ffprobe fields.
            let json: Value = match serde_json::from_slice(&output.stdout) {
                Ok(value) => value,
                Err(_) => return (0, 0),
            };

            // The first stream is the video stream we want to show in the table.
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
    // Gather metadata for every selected file so the frontend can render the queue.
    let mut infos = Vec::new();
    // Resolve ffprobe once and reuse it for all MOV files in the batch.
    let ffprobe_path = resolve_ffprobe_binary(&app_handle);

    for path_str in paths {
        // Skip files we do not know how to inspect or convert.
        let path = Path::new(&path_str);
        let media_kind = detect_media_kind(path);

        if media_kind == MediaKind::Unknown {
            continue;
        }

        // Build the friendly display name from the input path.
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("unknown")
            .to_string();
        // File size is cheap to read and useful for aggregate summaries.
        let size_bytes = fs::metadata(path)
            .map(|metadata| metadata.len())
            .unwrap_or(0);
        // Resolve dimensions using the format-appropriate inspection path.
        let resolution = match media_kind {
            MediaKind::Heic => get_heic_resolution(&path_str),
            MediaKind::Mov => probe_mov_resolution(&path_str, &ffprobe_path),
            MediaKind::Unknown => (0, 0),
        };

        // Collect the row data in the same shape the frontend already expects.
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

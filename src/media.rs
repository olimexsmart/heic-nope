use crate::types::{MediaFileInfo, MediaKind};
use libheif_rs::HeifContext;
use serde_json::Value;
use std::fs;
use std::path::Path;

/// The Windows package links its HEIF codecs statically. Its empty compiled-in
/// plugin directory would otherwise make libheif enumerate DLLs in the drive root.
#[cfg(windows)]
pub fn configure_heif_plugins() {
    // libheif calls the C runtime's getenv, which has its own environment copy.
    // NUL is a reserved device and can never be a directory containing plugins.
    extern "C" {
        fn _putenv_s(
            name: *const std::ffi::c_char,
            value: *const std::ffi::c_char,
        ) -> std::ffi::c_int;
    }
    // SAFETY: both strings are static and NUL-terminated. Called at startup.
    unsafe {
        _putenv_s(c"LIBHEIF_PLUGIN_PATH".as_ptr(), c"NUL".as_ptr());
    }
}

pub fn thumbnail(info: &MediaFileInfo, ffmpeg: &Path) -> Option<image::RgbImage> {
    const EDGE: u32 = 96;
    let preview = match info.media_kind {
        MediaKind::Heic => {
            use libheif_rs::{ColorSpace, LibHeif, RgbChroma};
            let ctx = HeifContext::read_from_file(&info.full_path).ok()?;
            let primary = ctx.primary_image_handle().ok()?;
            let mut ids = [0];
            let embedded = (primary.thumbnail_ids(&mut ids) > 0)
                .then(|| primary.thumbnail(ids[0]).ok())
                .flatten();
            let library = LibHeif::new();
            let decode = |handle| {
                library
                    .decode(handle, ColorSpace::Rgb(RgbChroma::Rgb), None)
                    .ok()
            };
            let image = embedded
                .as_ref()
                .and_then(decode)
                .or_else(|| decode(&primary))?;
            let (w, h) = (image.width(), image.height());
            let longest = w.max(h);
            if w == 0 || h == 0 {
                return None;
            }
            let scaled = |n: u32| {
                ((u64::from(n) * u64::from(EDGE.min(longest))) / u64::from(longest)).max(1) as u32
            };
            let (w, h) = (scaled(w), scaled(h));
            let small = image.scale(w, h, None).ok()?;
            let plane = small.planes().interleaved?;
            let packed =
                crate::image_conversion::pack_rgb_rows(plane.data, w, h, plane.stride).ok()?;
            image::RgbImage::from_raw(w, h, packed)
        }
        MediaKind::Mov => {
            let filter = format!("scale={EDGE}:{EDGE}:force_original_aspect_ratio=decrease");
            let output = crate::ffmpeg::tool_command(ffmpeg)
                .args([
                    "-v",
                    "error",
                    "-protocol_whitelist",
                    "file",
                    "-i",
                    &info.full_path,
                    "-map",
                    "0:v:0",
                    "-frames:v",
                    "1",
                    "-vf",
                    &filter,
                    "-c:v",
                    "mjpeg",
                    "-f",
                    "image2pipe",
                    "pipe:1",
                ])
                .output()
                .ok()?;
            if !output.status.success() {
                return None;
            }
            image::load_from_memory_with_format(&output.stdout, image::ImageFormat::Jpeg)
                .ok()
                .map(|img| img.into_rgb8())
        }
        MediaKind::Unknown => None,
    }?;
    let (width, height) = preview.dimensions();
    let side = width.min(height);
    Some(
        image::imageops::crop_imm(
            &preview,
            (width - side) / 2,
            (height - side) / 2,
            side,
            side,
        )
        .to_image(),
    )
}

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

fn probe_mov(path_str: &str, ffprobe_path: &Path) -> ((u32, u32), Option<f64>) {
    // ffprobe reports the primary video stream dimensions; that is what we surface in the table.
    // This is intentionally separate from conversion so file discovery stays fast and cheap.
    let output = crate::ffmpeg::tool_command(ffprobe_path)
        .args(["-protocol_whitelist", "file"])
        .arg("-v")
        .arg("error")
        .arg("-select_streams")
        .arg("v:0")
        .arg("-show_entries")
        .arg("stream=width,height,duration:format=duration")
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
                Err(_) => return ((0, 0), None),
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

            let duration = [
                stream.and_then(|s| s.get("duration")),
                json.pointer("/format/duration"),
            ]
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str()?.parse::<f64>().ok())
            .find(|s| s.is_finite() && *s > 0.0);
            ((width, height), duration)
        }
        _ => ((0, 0), None),
    }
}

pub fn get_media_file_infos(paths: Vec<String>, ffprobe_path: &Path) -> Vec<MediaFileInfo> {
    // Gather metadata for every selected file so the frontend can render the queue.
    let mut infos = Vec::new();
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
        let (resolution, duration_secs) = match media_kind {
            MediaKind::Heic => (get_heic_resolution(&path_str), None),
            MediaKind::Mov => probe_mov(&path_str, ffprobe_path),
            MediaKind::Unknown => ((0, 0), None),
        };

        // Return the metadata used by the native file table.
        infos.push(MediaFileInfo {
            full_path: path_str,
            name,
            size_bytes,
            resolution,
            duration_secs,
            media_kind,
        });
    }

    infos
}

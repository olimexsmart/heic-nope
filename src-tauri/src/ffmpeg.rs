use crate::types::{ConversionPair, DynError};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use tauri::{path::BaseDirectory, AppHandle, Manager};

pub fn resolve_ffmpeg_binary(app_handle: &AppHandle) -> PathBuf {
    resolve_tool_binary(app_handle, "HEIC_NOPE_FFMPEG", "ffmpeg")
}

pub fn resolve_ffprobe_binary(app_handle: &AppHandle) -> PathBuf {
    resolve_tool_binary(app_handle, "HEIC_NOPE_FFPROBE", "ffprobe")
}

fn resolve_tool_binary(app_handle: &AppHandle, env_var: &str, tool_name: &str) -> PathBuf {
    if let Ok(explicit_path) = std::env::var(env_var) {
        let path = PathBuf::from(explicit_path);
        if path.is_file() {
            return path;
        }
    }

    let candidate_names = if cfg!(windows) {
        [
            format!("{tool_name}.exe"),
            format!("bin/{tool_name}.exe"),
            tool_name.to_string(),
            format!("bin/{tool_name}"),
        ]
    } else {
        [
            tool_name.to_string(),
            format!("bin/{tool_name}"),
            format!("{tool_name}.exe"),
            format!("bin/{tool_name}.exe"),
        ]
    };

    for candidate in &candidate_names {
        if let Ok(path) = app_handle.path().resolve(candidate, BaseDirectory::Resource) {
            if path.is_file() {
                return path;
            }
        }
    }

    for candidate in dev_tool_candidates(tool_name) {
        if candidate.is_file() {
            return candidate;
        }
    }

    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for candidate in &candidate_names {
                let path = dir.join(candidate);
                if path.is_file() {
                    return path;
                }
            }
        }
    }

    PathBuf::from(if cfg!(windows) {
        format!("{tool_name}.exe")
    } else {
        tool_name.to_string()
    })
}

fn dev_tool_candidates(tool_name: &str) -> Vec<PathBuf> {
    let executable_name = if cfg!(windows) {
        format!("{tool_name}.exe")
    } else {
        tool_name.to_string()
    };

    let mut bases = Vec::new();

    if let Ok(current_dir) = std::env::current_dir() {
        bases.push(current_dir);
    }

    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            bases.push(dir.to_path_buf());
            if let Some(parent) = dir.parent() {
                bases.push(parent.to_path_buf());
            }
        }
    }

    let triplets = [
        "arm64-osx-release",
        "x64-osx-release",
        "x64-linux-release",
        "x64-windows-static",
    ];

    let mut candidates = Vec::new();

    for base in bases {
        candidates.push(base.join("src-tauri").join("bin").join(&executable_name));
        candidates.push(base.join("bin").join(&executable_name));

        for triplet in triplets {
            candidates.push(
                base.join("vcpkg")
                    .join("installed")
                    .join(triplet)
                    .join("tools")
                    .join("ffmpeg")
                    .join(&executable_name),
            );
        }
    }

    candidates
}

pub fn run_ffmpeg(args: &[&str], ffmpeg_path: &Path) -> Result<(), DynError> {
    let output = Command::new(ffmpeg_path)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()?;

    if output.status.success() {
        return Ok(());
    }

    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let message = if stderr.is_empty() {
        format!("ffmpeg exited with status {:?}", output.status.code())
    } else {
        stderr
    };

    Err(message.into())
}

pub fn preferred_h264_encoder() -> &'static str {
    if cfg!(target_os = "macos") {
        "h264_videotoolbox"
    } else {
        "mpeg4"
    }
}

pub fn convert_mov_to_mp4(pair: &ConversionPair, ffmpeg_path: &Path) -> Result<(), DynError> {
    let input_path = pair.input_path.as_str();
    let output_path = pair.output_path.as_str();
    let video_encoder = preferred_h264_encoder();

    let transcode_result = run_ffmpeg(
        &[
            "-y",
            "-i",
            input_path,
            "-map",
            "0:v:0",
            "-map",
            "0:a:0?",
            "-map_metadata",
            "0",
            "-c:v",
            video_encoder,
            "-tag:v",
            "avc1",
            "-pix_fmt",
            "yuv420p",
            "-vf",
            "scale=trunc(iw/2)*2:trunc(ih/2)*2,format=yuv420p",
            "-c:a",
            "aac",
            "-b:a",
            "160k",
            "-movflags",
            "+faststart",
            output_path,
        ],
        ffmpeg_path,
    );

    if transcode_result.is_ok() {
        return Ok(());
    }

    let fallback_result = run_ffmpeg(
        &[
            "-y",
            "-i",
            input_path,
            "-map",
            "0:v:0",
            "-map",
            "0:a:0?",
            "-map_metadata",
            "0",
            "-c:v",
            "mpeg4",
            "-q:v",
            "3",
            "-vf",
            "scale=trunc(iw/2)*2:trunc(ih/2)*2",
            "-c:a",
            "aac",
            "-movflags",
            "+faststart",
            output_path,
        ],
        ffmpeg_path,
    );

    if fallback_result.is_ok() {
        Ok(())
    } else {
        let _ = std::fs::remove_file(&pair.output_path);
        let transcode_error = transcode_result
            .err()
            .map(|err| err.to_string())
            .unwrap_or_else(|| "unknown H.264 transcode error".to_string());
        let fallback_error = fallback_result
            .err()
            .map(|err| err.to_string())
            .unwrap_or_else(|| "unknown fallback transcode error".to_string());

        Err(format!(
            "Failed to convert {}.\nH.264 transcode attempt failed: {}\nFallback transcode attempt failed: {}",
            pair.input_path, transcode_error, fallback_error
        )
        .into())
    }
}

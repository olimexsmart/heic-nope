use crate::types::{ConversionPair, DynError};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use tauri::{path::BaseDirectory, AppHandle, Manager};

/// Resolve the bundled or development ffmpeg binary.
pub fn resolve_ffmpeg_binary(app_handle: &AppHandle) -> PathBuf {
    resolve_tool_binary(app_handle, "HEIC_NOPE_FFMPEG", "ffmpeg")
}

/// Resolve the bundled or development ffprobe binary.
pub fn resolve_ffprobe_binary(app_handle: &AppHandle) -> PathBuf {
    resolve_tool_binary(app_handle, "HEIC_NOPE_FFPROBE", "ffprobe")
}

fn resolve_tool_binary(app_handle: &AppHandle, env_var: &str, tool_name: &str) -> PathBuf {
    // Prefer an explicit override, then the bundled app resource, then dev-time fallbacks.
    if let Ok(explicit_path) = std::env::var(env_var) {
        // The user or build script told us exactly where the binary lives.
        let path = PathBuf::from(explicit_path);
        if path.is_file() {
            return path;
        }
    }

    // Resource paths need to work for packaged app builds on every platform.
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

    // Tauri resources are the preferred runtime location in packaged builds.
    for candidate in &candidate_names {
        if let Ok(path) = app_handle.path().resolve(candidate, BaseDirectory::Resource) {
            if path.is_file() {
                return path;
            }
        }
    }

    // Developer builds often leave the binaries next to the source tree instead.
    for candidate in dev_tool_candidates(tool_name) {
        if candidate.is_file() {
            return candidate;
        }
    }

    // Fall back to the directory containing the current executable.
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

    // Return the platform-specific name so the eventual error mentions the missing binary.
    PathBuf::from(if cfg!(windows) {
        format!("{tool_name}.exe")
    } else {
        tool_name.to_string()
    })
}

fn dev_tool_candidates(tool_name: &str) -> Vec<PathBuf> {
    // Keep a platform-appropriate executable name for local search paths.
    let executable_name = if cfg!(windows) {
        format!("{tool_name}.exe")
    } else {
        tool_name.to_string()
    };

    // Search a few likely roots so dev mode works from different launch directories.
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

    // Try the known vcpkg triplets we support in this repository.
    let triplets = [
        "arm64-osx-release",
        "x64-osx-release",
        "x64-linux-release",
        "x64-windows-static",
    ];

    let mut candidates = Vec::new();

    for base in bases {
        // The helper scripts copy bundled binaries here.
        candidates.push(base.join("src-tauri").join("bin").join(&executable_name));
        // Some local setups use a top-level bin directory.
        candidates.push(base.join("bin").join(&executable_name));

        for triplet in triplets {
            // vcpkg tools are the canonical dev fallback if the scripts were not run.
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

/// Run ffmpeg with the supplied arguments and surface stderr on failure.
pub fn run_ffmpeg(args: &[&str], ffmpeg_path: &Path) -> Result<(), DynError> {
    // Capture stderr so conversion failures include the actual ffmpeg reason.
    let output = Command::new(ffmpeg_path)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()?;

    if output.status.success() {
        return Ok(());
    }

    // Preserve ffmpeg's message if it wrote one; otherwise fall back to the exit code.
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let message = if stderr.is_empty() {
        format!("ffmpeg exited with status {:?}", output.status.code())
    } else {
        stderr
    };

    Err(message.into())
}

/// Pick the best available encoder for a target platform.
pub fn preferred_h264_encoder() -> &'static str {
    if cfg!(target_os = "macos") {
        "h264_videotoolbox"
    } else {
        "mpeg4"
    }
}

/// Convert the input MOV into an MP4 with a real transcode path and a fallback encoder.
pub fn convert_mov_to_mp4(pair: &ConversionPair, ffmpeg_path: &Path) -> Result<(), DynError> {
    // Pull out the paths once so both ffmpeg calls reuse the same strings.
    let input_path = pair.input_path.as_str();
    let output_path = pair.output_path.as_str();
    // Prefer the native H.264 encoder when it exists on the current platform.
    let video_encoder = preferred_h264_encoder();

    // First try a real H.264 transcode; if that fails, fall back to a simpler MPEG-4 encode.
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

    // If the primary encoder is unavailable or fails, use a more generic fallback.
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
        // Clean up partial output so the user does not see a broken file on disk.
        let _ = std::fs::remove_file(&pair.output_path);
        // Preserve both failure reasons so the UI can show the real backend problem.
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

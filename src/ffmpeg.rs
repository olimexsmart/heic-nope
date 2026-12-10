use crate::types::{ConversionPair, DynError};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub(crate) fn tool_command(path: &Path) -> Command {
    let mut command = Command::new(path);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }
    // Keep the binding mutable on Unix too, where no Windows flags are applied.
    command.stdin(Stdio::null());
    command
}
/// Explicit tool locations keep the conversion core independent of the UI runtime.
#[derive(Clone, Debug)]
pub struct ToolPaths {
    pub ffmpeg: PathBuf,
    pub ffprobe: PathBuf,
}

impl ToolPaths {
    pub fn discover() -> Self {
        let executable = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("HEIC-Nope"));
        Self {
            ffmpeg: resolve_tool_binary(&executable, "HEIC_NOPE_FFMPEG", "ffmpeg"),
            ffprobe: resolve_tool_binary(&executable, "HEIC_NOPE_FFPROBE", "ffprobe"),
        }
    }
}

fn bundled_tool(executable: &Path, tool: &str) -> PathBuf {
    let executable_dir = executable.parent().unwrap_or(Path::new("."));
    let resource_dir = if cfg!(target_os = "macos")
        && executable_dir
            .file_name()
            .is_some_and(|name| name == "MacOS")
        && executable_dir
            .parent()
            .is_some_and(|dir| dir.file_name().is_some_and(|name| name == "Contents"))
    {
        executable_dir.parent().unwrap().join("Resources")
    } else {
        executable_dir.to_path_buf()
    };
    resource_dir.join("bin").join(if cfg!(windows) {
        format!("{tool}.exe")
    } else {
        tool.to_string()
    })
}

fn resolve_tool_binary(executable: &Path, env_var: &str, tool_name: &str) -> PathBuf {
    let resource = bundled_tool(executable, tool_name);
    let override_path = std::env::var_os(env_var).map(PathBuf::from);
    select_tool(resource, cfg!(debug_assertions), override_path, || {
        dev_tool_candidates(tool_name)
    })
}

fn select_tool(
    resource: PathBuf,
    development: bool,
    override_path: Option<PathBuf>,
    candidates: impl FnOnce() -> Vec<PathBuf>,
) -> PathBuf {
    if development {
        if let Some(path) = override_path.filter(|path| path.is_file()) {
            return path;
        }
        if !resource.is_file() {
            if let Some(path) = candidates().into_iter().find(|path| path.is_file()) {
                return path;
            }
        }
    }
    resource
}

fn dev_tool_candidates(tool_name: &str) -> Vec<PathBuf> {
    // Keep a platform-appropriate executable name for local search paths.
    let executable_name = if cfg!(windows) {
        format!("{tool_name}.exe")
    } else {
        tool_name.to_string()
    };

    // Search a few likely roots so dev mode works from different launch directories.
    let mut bases = vec![PathBuf::from(env!("CARGO_MANIFEST_DIR"))];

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
        "x64-windows-static-release",
        "x64-windows-static",
    ];

    let mut candidates = Vec::new();

    for base in bases {
        // The helper scripts copy bundled binaries here.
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
    let output = tool_command(ffmpeg_path)
        .args(args)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()?;
    check_ffmpeg_output(output)
}

fn run_ffmpeg_reporting(
    args: &[&str],
    ffmpeg_path: &Path,
    position: &(impl Fn(f64) + Sync),
) -> Result<(), DynError> {
    use std::io::{BufRead, BufReader};
    position(0.0); // Each encoder attempt starts at the beginning.
    let mut child = tool_command(ffmpeg_path)
        .args(["-nostats", "-progress", "pipe:1"])
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let stdout = child.stdout.take().expect("piped FFmpeg stdout");
    let output = std::thread::scope(|scope| {
        scope.spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if let Some(us) = line
                    .strip_prefix("out_time_us=")
                    .and_then(|v| v.parse::<u64>().ok())
                {
                    position(us as f64 / 1_000_000.0);
                }
            }
        });
        child.wait_with_output()
    })?;

    check_ffmpeg_output(output)
}

fn check_ffmpeg_output(output: std::process::Output) -> Result<(), DynError> {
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
    convert_mov_reporting(pair, ffmpeg_path, &|_| {})
}

pub(crate) fn convert_mov_reporting(
    pair: &ConversionPair,
    ffmpeg_path: &Path,
    position: &(impl Fn(f64) + Sync),
) -> Result<(), DynError> {
    // Pull out the paths once so both ffmpeg calls reuse the same strings.
    let input_path = pair.input_path.as_str();
    let output_path = pair.output_path.as_str();
    // Prefer the native H.264 encoder when it exists on the current platform.
    let video_encoder = preferred_h264_encoder();

    // First try a real H.264 transcode; if that fails, fall back to a simpler MPEG-4 encode.
    let transcode_result = run_ffmpeg_reporting(
        &[
            "-y",
            "-protocol_whitelist",
            "file",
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
            "-protocol_whitelist",
            "file",
            output_path,
        ],
        ffmpeg_path,
        position,
    );

    if transcode_result.is_ok() {
        return Ok(());
    }

    // If the primary encoder is unavailable or fails, use a more generic fallback.
    let fallback_result = run_ffmpeg_reporting(
        &[
            "-y",
            "-protocol_whitelist",
            "file",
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
            "-protocol_whitelist",
            "file",
            output_path,
        ],
        ffmpeg_path,
        position,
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn release_never_falls_back_when_resource_is_missing() {
        let missing = PathBuf::from("/missing/package/bin/ffmpeg");
        let existing = std::env::current_exe().unwrap();
        assert_eq!(
            select_tool(missing.clone(), false, Some(existing.clone()), || panic!(
                "release fallback"
            )),
            missing
        );
        assert_eq!(
            select_tool(missing.clone(), true, Some(existing.clone()), Vec::new),
            existing
        );
        assert_eq!(
            select_tool(missing, true, None, || vec![existing.clone()]),
            existing
        );
    }
    #[test]
    fn bundled_tools_are_relative_to_executable() {
        let base = PathBuf::from("package");
        let expected = base.join("bin").join(if cfg!(windows) {
            "ffprobe.exe"
        } else {
            "ffprobe"
        });
        assert_eq!(bundled_tool(&base.join("HEIC-Nope"), "ffprobe"), expected);
        #[cfg(target_os = "macos")]
        assert_eq!(
            bundled_tool(Path::new("App.app/Contents/MacOS/HEIC-Nope"), "ffprobe"),
            PathBuf::from("App.app/Contents/Resources/bin/ffprobe")
        );
    }
}

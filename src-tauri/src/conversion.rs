use crate::ffmpeg::convert_mov_to_mp4;
use crate::media::detect_media_kind;
use crate::types::{
    ConversionBundle, ConversionPair, ConversionStatus, DynError, ProgressUpdate,
};
use futures::stream::{self, StreamExt};
use image::{ImageBuffer, RgbImage};
use libheif_rs::{ColorSpace, HeifContext, LibHeif, RgbChroma};
use std::fs::File;
use tauri::{async_runtime, AppHandle, Emitter};

fn convert_heic_to_jpeg(pair: &ConversionPair, quality: u8) -> Result<(), DynError> {
    // Load the HEIC image from disk before decoding it to RGB.
    let ctx = HeifContext::read_from_file(&pair.input_path)?;
    // Grab the primary image handle because the app only converts the main frame.
    let handle = ctx.primary_image_handle()?;

    // Decode the image into an RGB buffer that the JPEG encoder can consume.
    let lib_heif = LibHeif::new();
    let image = lib_heif.decode(&handle, ColorSpace::Rgb(RgbChroma::Rgb), None)?;

    // libheif exposes the decoded planes in a structure we need to flatten.
    let planes = image.planes();
    let interleaved = planes
        .interleaved
        .as_ref()
        .ok_or("Expected interleaved RGB data, but found none")?;

    // Convert the raw image dimensions and pixels into an ImageBuffer.
    let width = interleaved.width as u32;
    let height = interleaved.height as u32;
    let data = interleaved.data.to_vec();

    let buffer: RgbImage = ImageBuffer::from_raw(width, height, data)
        .ok_or("Failed to convert raw interleaved data into ImageBuffer")?;

    let file = File::create(&pair.output_path)?;
    // Encode the RGB buffer into a JPEG with the requested quality.
    image::codecs::jpeg::JpegEncoder::new_with_quality(file, quality).encode_image(&buffer)?;

    Ok(())
}

fn convert_media(pair: ConversionPair, quality: u8, ffmpeg_path: std::path::PathBuf) -> Result<(), DynError> {
    // Route by the detected source type so one queue can handle images and video together.
    match detect_media_kind(std::path::Path::new(&pair.input_path)) {
        crate::types::MediaKind::Heic => convert_heic_to_jpeg(&pair, quality),
        crate::types::MediaKind::Mov => convert_mov_to_mp4(&pair, &ffmpeg_path),
        crate::types::MediaKind::Unknown => Err(format!("Unsupported media file: {}", pair.input_path).into()),
    }
}

#[tauri::command]
pub async fn convert_media_task(
    app_handle: AppHandle,
    to_convert: ConversionBundle,
) -> Result<String, String> {
    // Clamp and normalize the job settings before the blocking work starts.
    let total = to_convert.file_names.len();
    let quality = to_convert.quality.clamp(1, 100) as u8;
    let n_jobs = to_convert.n_jobs.max(1);
    // Resolve ffmpeg once and share the path across all spawned jobs.
    let ffmpeg_path = crate::ffmpeg::resolve_ffmpeg_binary(&app_handle);

    let mut success_count = 0usize;
    let mut error_messages = Vec::new();

    // Build a stream of async wrappers around the blocking conversion work.
    let mut stream = stream::iter(to_convert.file_names.into_iter().map(move |pair| {
        let app = app_handle.clone();
        let input_filename = pair.input_path.clone();
        let quality = quality;
        let ffmpeg_path = ffmpeg_path.clone();

        async move {
            // Tell the UI this file has entered the queue.
            let _ = app.emit(
                "conversion-progress",
                ProgressUpdate {
                    filename: input_filename.clone(),
                    status: ConversionStatus::Started,
                },
            );

            // Run the actual conversion on the blocking thread pool.
            let result =
                async_runtime::spawn_blocking(move || convert_media(pair, quality, ffmpeg_path))
                    .await;

            // Preserve both success and failure details for the caller.
            let (status, error_message) = match result {
                Ok(Ok(())) => (ConversionStatus::Completed, None),
                Ok(Err(err)) => (ConversionStatus::Error, Some(err.to_string())),
                Err(err) => (ConversionStatus::Error, Some(err.to_string())),
            };

            // Emit the final status so the frontend can update the row icon.
            let _ = app.emit(
                "conversion-progress",
                ProgressUpdate {
                    filename: input_filename.clone(),
                    status: status.clone(),
                },
            );

            (input_filename, status, error_message)
        }
    }))
    .buffer_unordered(n_jobs);

    while let Some((filename, status, error_message)) = stream.next().await {
        // Accumulate the final job result for the summary returned to the frontend.
        match status {
            ConversionStatus::Completed => success_count += 1,
            ConversionStatus::Error => {
                let detail = error_message.unwrap_or_else(|| "Unknown conversion error".to_string());
                error_messages.push(format!("{filename}: {detail}"));
            }
            ConversionStatus::Started => {}
        }
    }

    if error_messages.is_empty() {
        // Keep the happy path short and readable.
        Ok(format!("Successfully converted all {} files", total))
    } else {
        // Return the per-file error details so the UI can show the real failure reason.
        Err(format!(
            "Converted {}/{} files.\n{}",
            success_count,
            total,
            error_messages.join("\n\n")
        ))
    }
}

#[tauri::command]
pub async fn get_n_cpus() -> usize {
    // Use the physical core count to keep the default worker count conservative.
    num_cpus::get_physical()
}

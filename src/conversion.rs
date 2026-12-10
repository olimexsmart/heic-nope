use crate::ffmpeg::{convert_mov_reporting, ToolPaths};
use crate::image_conversion::convert_heic_to_jpeg;
use crate::media::detect_media_kind;
use crate::types::*;
use std::collections::VecDeque;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use std::sync::Mutex;

#[derive(Debug, Default)]
pub struct ConversionSummary {
    pub total: usize,
    pub succeeded: usize,
    pub errors: Vec<String>,
}

impl ConversionSummary {
    pub fn message(&self) -> String {
        if self.errors.is_empty() {
            format!("Successfully converted all {} files", self.total)
        } else {
            format!(
                "Converted {}/{} files.\n{}",
                self.succeeded,
                self.total,
                self.errors.join("\n\n")
            )
        }
    }
}

/// Blocking batch entrypoint. Call from a background thread; callbacks run on workers.
pub fn convert_media_task(
    bundle: ConversionBundle,
    tools: &ToolPaths,
    progress: impl Fn(ProgressUpdate) + Sync,
) -> ConversionSummary {
    convert_media_reporting(bundle, tools, progress, |_, _| {})
}

pub(crate) fn convert_media_reporting(
    bundle: ConversionBundle,
    tools: &ToolPaths,
    progress: impl Fn(ProgressUpdate) + Sync,
    video_position: impl Fn(&str, f64) + Sync,
) -> ConversionSummary {
    let quality = bundle.quality.clamp(1, 100) as u8;
    run_jobs(
        bundle.file_names,
        bundle.n_jobs,
        |pair| {
            match detect_media_kind(Path::new(&pair.input_path)) {
                MediaKind::Heic => convert_heic_to_jpeg(pair, quality),
                MediaKind::Mov => convert_mov_reporting(pair, &tools.ffmpeg, &|secs| {
                    video_position(&pair.input_path, secs)
                }),
                MediaKind::Unknown => {
                    Err(format!("Unsupported media file: {}", pair.input_path).into())
                }
            }
            .map_err(|error| error.to_string())
        },
        progress,
    )
}

fn run_jobs(
    pairs: Vec<ConversionPair>,
    n_jobs: usize,
    convert: impl Fn(&ConversionPair) -> Result<(), String> + Sync,
    progress: impl Fn(ProgressUpdate) + Sync,
) -> ConversionSummary {
    let total = pairs.len();
    let queue = Mutex::new(VecDeque::from(pairs));
    let summary = Mutex::new(ConversionSummary {
        total,
        ..Default::default()
    });
    std::thread::scope(|scope| {
        for _ in 0..n_jobs.clamp(1, max_jobs()).min(total) {
            scope.spawn(|| loop {
                let Some(pair) = queue.lock().unwrap().pop_front() else {
                    break;
                };
                progress(ProgressUpdate {
                    filename: pair.input_path.clone(),
                    status: ConversionStatus::Started,
                    error: None,
                });
                let result = catch_unwind(AssertUnwindSafe(|| convert(&pair)))
                    .unwrap_or_else(|_| Err("Conversion worker panicked".into()));
                let error = result.err();
                progress(ProgressUpdate {
                    filename: pair.input_path.clone(),
                    status: if error.is_some() {
                        ConversionStatus::Error
                    } else {
                        ConversionStatus::Completed
                    },
                    error: error.clone(),
                });
                let mut summary = summary.lock().unwrap();
                if let Some(error) = error {
                    summary.errors.push(format!("{}: {error}", pair.input_path));
                } else {
                    summary.succeeded += 1;
                }
            });
        }
    });
    summary.into_inner().unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    #[test]
    fn jobs_are_bounded_and_failures_do_not_stop_batch() {
        let active = AtomicUsize::new(0);
        let peak = AtomicUsize::new(0);
        let events = Mutex::new(Vec::new());
        let pairs = (0..12)
            .map(|i| ConversionPair {
                input_path: i.to_string(),
                output_path: String::new(),
            })
            .collect();
        let summary = run_jobs(
            pairs,
            2,
            |pair| {
                let count = active.fetch_add(1, Ordering::SeqCst) + 1;
                peak.fetch_max(count, Ordering::SeqCst);
                std::thread::sleep(std::time::Duration::from_millis(2));
                active.fetch_sub(1, Ordering::SeqCst);
                if pair.input_path == "3" {
                    Err("bad media".into())
                } else if pair.input_path == "4" {
                    panic!("test panic")
                } else {
                    Ok(())
                }
            },
            |event| events.lock().unwrap().push(event),
        );
        assert_eq!(
            (summary.total, summary.succeeded, summary.errors.len()),
            (12, 10, 2)
        );
        assert!(peak.load(Ordering::SeqCst) <= 2);
        let events = events.into_inner().unwrap();
        assert_eq!(events.len(), 24);
        for i in 0..12 {
            let file_events: Vec<_> = events
                .iter()
                .filter(|e| e.filename == i.to_string())
                .collect();
            assert_eq!(file_events[0].status, ConversionStatus::Started);
            assert_eq!(
                file_events[1].status,
                if i == 3 || i == 4 {
                    ConversionStatus::Error
                } else {
                    ConversionStatus::Completed
                }
            );
        }
    }
    #[test]
    fn empty_batch_finishes() {
        let result = run_jobs(vec![], 0, |_| unreachable!(), |_| unreachable!());
        assert_eq!((result.total, result.succeeded), (0, 0));
    }
}

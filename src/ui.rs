use crate::conversion::convert_media_reporting;
use crate::ffmpeg::ToolPaths;
use crate::media::{get_media_file_infos, thumbnail};
use crate::types::*;
use eframe::egui::{self, Align, Color32, RichText};
use egui_extras::{Column, TableBuilder};
use std::collections::HashSet;
use std::path::Path;
use std::sync::mpsc::{self, Receiver, Sender};

use std::time::{Duration, Instant};

enum WorkerMessage {
    VideoPosition(String, f64),
    Probed(Vec<FileRow>),
    Progress(ProgressUpdate),
    Finished,
    Failed(String),
}

struct FileRow {
    info: MediaFileInfo,
    video_position: f64,
    preview: Option<egui::TextureHandle>,
    status: ConversionStatus,
    error: Option<String>,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Activity {
    #[default]
    Ready,
    Reading,
    Converting(Instant),
}

#[derive(Default)]
struct QueueState {
    rows: Vec<FileRow>,
    activity: Activity,
    worker_error: Option<String>,
}

impl QueueState {
    fn apply(&mut self, message: WorkerMessage) {
        match message {
            WorkerMessage::VideoPosition(path, seconds) => {
                if let Some(row) = self.rows.iter_mut().find(|r| r.info.full_path == path) {
                    row.video_position = seconds;
                }
            }
            WorkerMessage::Probed(infos) => {
                let mut paths: HashSet<_> = self
                    .rows
                    .iter()
                    .map(|row| row.info.full_path.clone())
                    .collect();
                self.rows.extend(
                    infos
                        .into_iter()
                        .filter(|row| paths.insert(row.info.full_path.clone())),
                );
                for row in &mut self.rows {
                    row.status = ConversionStatus::Idle;
                    row.error = None;
                }
                self.activity = Activity::Ready;
            }
            WorkerMessage::Progress(update) => {
                if let Some(row) = self
                    .rows
                    .iter_mut()
                    .find(|row| row.info.full_path == update.filename)
                {
                    row.status = update.status;
                    row.error = update.error;
                }
            }
            WorkerMessage::Finished => {
                self.activity = Activity::Ready;
            }
            WorkerMessage::Failed(error) => {
                self.worker_error = Some(error);
                self.activity = Activity::Ready;
            }
        }
    }
}

pub struct ConverterApp {
    queue: QueueState,
    settings: ConversionSettings,
    settings_open: bool,
    same_as_input: bool,
    icon: egui::TextureHandle,
    tools: ToolPaths,
    sender: Sender<WorkerMessage>,
    receiver: Receiver<WorkerMessage>,
}

impl ConverterApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let ctx = &cc.egui_ctx;
        ctx.set_visuals(egui::Visuals::dark());
        ctx.global_style_mut(|style| {
            style.spacing.item_spacing = egui::vec2(10.0, 7.0);
            style.spacing.button_padding = egui::vec2(12.0, 6.0);
            style.spacing.window_margin = egui::Margin::same(16);
            let visuals = &mut style.visuals;
            visuals.panel_fill = CANVAS;
            visuals.window_fill = SURFACE;
            visuals.faint_bg_color = Color32::from_rgb(35, 38, 42);
            visuals.weak_text_color = Some(MUTED);
            visuals.widgets.noninteractive.fg_stroke.color = Color32::from_rgb(226, 229, 232);
            visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(54, 58, 64);
            visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.5, PEACH);
            visuals.selection.stroke.color = PEACH;
        });
        let pixels = image::load_from_memory(include_bytes!("../assets/icons/icon.png"))
            .expect("invalid embedded app icon")
            .thumbnail(128, 128)
            .into_rgba8();
        let icon = ctx.load_texture(
            "app-icon",
            egui::ColorImage::from_rgba_unmultiplied(
                [pixels.width() as usize, pixels.height() as usize],
                pixels.as_raw(),
            ),
            egui::TextureOptions::LINEAR,
        );
        let (sender, receiver) = mpsc::channel();
        Self {
            queue: QueueState::default(),
            settings: ConversionSettings::default(),
            settings_open: false,
            same_as_input: true,
            icon,
            tools: ToolPaths::discover(),
            sender,
            receiver,
        }
    }

    fn pick_files(&mut self, ctx: &egui::Context) {
        let Some(paths) = rfd::FileDialog::new()
            .add_filter(
                "HEIC / HEIF / MOV",
                &["heic", "heif", "mov", "HEIC", "HEIF", "MOV"],
            )
            .pick_files()
        else {
            return;
        };
        let mut known: HashSet<_> = self
            .queue
            .rows
            .iter()
            .map(|row| row.info.full_path.clone())
            .collect();
        let paths = paths
            .into_iter()
            .map(|path| path.to_string_lossy().into_owned())
            .filter(|path| known.insert(path.clone()))
            .collect();
        let tools = self.tools.clone();
        self.queue.activity = Activity::Reading;
        self.queue.worker_error = None;
        self.spawn(ctx, move |sender, ctx| {
            let rows = get_media_file_infos(paths, &tools.ffprobe)
                .into_iter()
                .map(|info| {
                    let preview = thumbnail(&info, &tools.ffmpeg).map(|pixels| {
                        let image = egui::ColorImage::from_rgb(
                            [pixels.width() as usize, pixels.height() as usize],
                            pixels.as_raw(),
                        );
                        ctx.load_texture(&info.full_path, image, egui::TextureOptions::LINEAR)
                    });
                    FileRow {
                        info,
                        preview,
                        video_position: 0.0,
                        status: ConversionStatus::Idle,
                        error: None,
                    }
                })
                .collect();
            let _ = sender.send(WorkerMessage::Probed(rows));
            ctx.request_repaint();
        });
    }

    fn spawn(
        &mut self,
        ctx: &egui::Context,
        work: impl FnOnce(&Sender<WorkerMessage>, &egui::Context) + Send + 'static,
    ) {
        let sender = self.sender.clone();
        let ctx = ctx.clone();
        let result = std::thread::Builder::new()
            .name("media-batch".into())
            .spawn(move || {
                if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| work(&sender, &ctx)))
                    .is_err()
                {
                    let _ = sender.send(WorkerMessage::Failed(
                        "Media worker stopped unexpectedly.".into(),
                    ));
                    ctx.request_repaint();
                }
            });
        if let Err(error) = result {
            self.queue.apply(WorkerMessage::Failed(error.to_string()));
        }
    }

    fn start_conversion(&mut self, ctx: &egui::Context) {
        self.settings.normalize();
        let bundle = ConversionBundle {
            file_names: self
                .queue
                .rows
                .iter()
                .map(|row| ConversionPair {
                    input_path: row.info.full_path.clone(),
                    output_path: output_path(
                        Path::new(&row.info.full_path),
                        row.info.media_kind,
                        self.settings.output_dir.as_deref(),
                    )
                    .to_string_lossy()
                    .into_owned(),
                })
                .collect(),
            quality: self.settings.quality,
            n_jobs: self.settings.n_jobs,
        };
        for row in &mut self.queue.rows {
            row.video_position = 0.0;
            row.status = ConversionStatus::Idle;
            row.error = None;
        }
        self.queue.worker_error = None;
        self.queue.activity = Activity::Converting(Instant::now());
        self.settings_open = false;
        let tools = self.tools.clone();
        self.spawn(ctx, move |sender, ctx| {
            convert_media_reporting(
                bundle,
                &tools,
                |update| {
                    let _ = sender.send(WorkerMessage::Progress(update));
                    ctx.request_repaint();
                },
                |path, seconds| {
                    let _ = sender.send(WorkerMessage::VideoPosition(path.to_owned(), seconds));
                    ctx.request_repaint();
                },
            );
            let _ = sender.send(WorkerMessage::Finished);
            ctx.request_repaint();
        });
    }

    fn settings_window(&mut self, ctx: &egui::Context) {
        let mut open = self.settings_open;
        let mut start = false;
        egui::Window::new("Settings")
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .collapsible(false)
            .auto_sized()
            .show(ctx, |ui| {
                ui.set_width(390.0);
                ui.strong("Output folder");
                if ui
                    .checkbox(&mut self.same_as_input, "Save beside each original")
                    .changed()
                    && self.same_as_input
                {
                    self.settings.output_dir = None;
                }
                ui.add_enabled_ui(!self.same_as_input, |ui| {
                    ui.horizontal(|ui| {
                        if ui.button("Choose folder…").clicked() {
                            if let Some(path) = rfd::FileDialog::new().pick_folder() {
                                self.settings.output_dir = Some(path);
                            }
                        }
                        if let Some(path) = &self.settings.output_dir {
                            let path = path.display().to_string();
                            ui.add(egui::Label::new(&path).truncate())
                                .on_hover_text(&path);
                        }
                    });
                });
                ui.separator();
                ui.strong("Conversion options");
                egui::Grid::new("conversion-options")
                    .spacing([18.0, 6.0])
                    .show(ui, |ui| {
                        ui.label("JPEG quality")
                            .on_hover_text("Applies to HEIC and HEIF photos only.");
                        ui.add(egui::Slider::new(&mut self.settings.quality, 1..=100).suffix("%"));
                        ui.end_row();
                        ui.label("Concurrent jobs");
                        ui.add(egui::Slider::new(&mut self.settings.n_jobs, 1..=max_jobs()));
                        ui.end_row();
                    });
                ui.separator();
                ui.vertical_centered(|ui| {
                    start = primary(
                        ui,
                        "Start conversion",
                        self.same_as_input || self.settings.output_dir.is_some(),
                    )
                    .clicked();
                });
            });
        self.settings_open = open;
        if start {
            self.start_conversion(ctx);
        }
    }
}

impl eframe::App for ConverterApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        while let Ok(message) = self.receiver.try_recv() {
            self.queue.apply(message);
        }
        let window_rect = ui.max_rect();
        title_bar(ui, &self.icon);
        let editable = self.queue.activity == Activity::Ready && !self.settings_open;
        let populated = !self.queue.rows.is_empty();
        if populated {
            egui::Panel::top("toolbar").frame(band()).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.add_enabled_ui(editable, |ui| {
                        if ui
                            .add(egui::Button::new("Add files").min_size(ACTION_SIZE))
                            .clicked()
                        {
                            self.pick_files(&ctx);
                        }
                        if ui
                            .add(egui::Button::new("Clear all").min_size(ACTION_SIZE))
                            .clicked()
                        {
                            self.queue = QueueState::default();
                        }
                    });
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        if primary(ui, "Continue", editable && !self.queue.rows.is_empty())
                            .clicked()
                        {
                            self.settings_open = true;
                        }
                    });
                });
            });
        }
        if !self.queue.rows.is_empty() || self.queue.worker_error.is_some() {
            egui::Panel::bottom("footer").frame(band()).show(ui, |ui| {
                if !self.queue.rows.is_empty() {
                    let count = self.queue.rows.len();
                    let bytes = self.queue.rows.iter().map(|row| row.info.size_bytes).sum();
                    ui.horizontal(|ui| {
                        ui.label(format!(
                            "{count} {} · {}",
                            if count == 1 { "file" } else { "files" },
                            format_bytes(bytes)
                        ));
                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| match self
                            .queue
                            .activity
                        {
                            Activity::Ready => {}
                            Activity::Reading => {
                                ui.label("Reading files…");
                                ui.spinner();
                            }
                            Activity::Converting(started) => {
                                if let Some(label) = eta_label(&self.queue.rows, started.elapsed())
                                {
                                    ui.label(label);
                                }
                                let finished = self
                                    .queue
                                    .rows
                                    .iter()
                                    .filter(|row| {
                                        matches!(
                                            row.status,
                                            ConversionStatus::Completed | ConversionStatus::Error
                                        )
                                    })
                                    .count();
                                ui.label(format!("Converting…  {finished} of {count} finished"));
                                ui.spinner();
                            }
                        });
                    });
                }
                if let Some(error) = &self.queue.worker_error {
                    ui.colored_label(ui.visuals().error_fg_color, error);
                }
            });
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(CANVAS).inner_margin(16))
            .show(ui, |ui| {
                if self.queue.rows.is_empty() {
                    ui.add_space(((ui.available_height() - 166.0) * 0.5).max(0.0));
                    ui.vertical_centered(|ui| {
                        ui.image((self.icon.id(), egui::vec2(56.0, 56.0)));
                        ui.label(RichText::new("HEIC Nope").size(27.0).strong());
                        ui.label(
                            RichText::new("HEIC / HEIF to JPEG   ·   MOV to MP4").color(MUTED),
                        );
                        ui.add_space(5.0);
                        if self.queue.activity == Activity::Reading {
                            ui.spinner();
                            ui.label("Reading files…");
                        } else if primary(ui, "Add files", editable).clicked() {
                            self.pick_files(&ctx);
                        }
                    });
                } else {
                    queue_table(ui, &self.queue.rows);
                }
            });
        if self.settings_open {
            self.settings_window(&ctx);
        }
        if !cfg!(target_os = "macos") {
            resize_window(&ctx, window_rect);
        }
    }
}

const THUMBNAIL_SIZE: f32 = 60.0;
const ACTION_SIZE: egui::Vec2 = egui::vec2(104.0, 32.0);
const CANVAS: Color32 = Color32::from_rgb(25, 27, 30);
const SURFACE: Color32 = Color32::from_rgb(36, 39, 43);
const MUTED: Color32 = Color32::from_rgb(174, 181, 190);
const PEACH: Color32 = Color32::from_rgb(255, 164, 125);

const RESIZE_EDGE: f32 = 6.0;

fn title_bar(ui: &mut egui::Ui, icon: &egui::TextureHandle) {
    egui::Panel::top("window-title")
        .frame(egui::Frame::NONE.fill(Color32::from_rgb(31, 33, 37)))
        .show(ui, |ui| {
            let (bar, _) = ui
                .allocate_exact_size(egui::vec2(ui.available_width(), 42.0), egui::Sense::hover());
            let center_y = bar.center().y;
            let icon_rect = egui::Rect::from_center_size(
                egui::pos2(bar.left() + 24.0, center_y),
                egui::Vec2::splat(22.0),
            );
            ui.painter().image(
                icon.id(),
                icon_rect,
                egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                Color32::WHITE,
            );
            ui.painter().text(
                egui::pos2(icon_rect.right() + 9.0, center_y),
                egui::Align2::LEFT_CENTER,
                "HEIC Nope",
                egui::FontId::proportional(15.0),
                ui.visuals().strong_text_color(),
            );

            let close_rect = egui::Rect::from_center_size(
                egui::pos2(bar.right() - 34.0, center_y),
                egui::vec2(50.0, 28.0),
            );
            let close = ui
                .interact(
                    close_rect,
                    ui.scope_id().with("close-window"),
                    egui::Sense::click(),
                )
                .on_hover_text("Close");
            close.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Close"));
            let visuals = ui.style().interact(&close);
            let fill = if close.hovered() || close.is_pointer_button_down_on() {
                Color32::from_rgb(194, 48, 56)
            } else {
                visuals.weak_bg_fill
            };
            ui.painter().rect(
                close_rect,
                5,
                fill,
                visuals.bg_stroke,
                egui::StrokeKind::Inside,
            );
            let cross = egui::Rect::from_center_size(close_rect.center(), egui::Vec2::splat(10.0));
            let stroke = egui::Stroke::new(1.7, Color32::WHITE);
            ui.painter()
                .line_segment([cross.left_top(), cross.right_bottom()], stroke);
            ui.painter()
                .line_segment([cross.right_top(), cross.left_bottom()], stroke);
            if close.clicked() {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
            let drag_rect = egui::Rect::from_min_max(
                bar.min + egui::Vec2::splat(RESIZE_EDGE),
                egui::pos2(close_rect.left(), bar.bottom()),
            );
            let drag = ui.interact(
                drag_rect,
                ui.scope_id().with("drag-window"),
                egui::Sense::drag(),
            );
            if drag.is_pointer_button_down_on()
                && ui.input(|i| {
                    i.pointer.primary_pressed()
                        && i.pointer
                            .press_origin()
                            .is_some_and(|p| drag_rect.contains(p))
                })
            {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
        });
}

fn resize_window(ctx: &egui::Context, window: egui::Rect) {
    use egui::{CursorIcon as Cursor, ResizeDirection as Dir};
    let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else {
        return;
    };
    if !window.contains(pos) {
        return;
    }
    let edge = |value: f32, min: f32, max: f32| {
        if value < min + RESIZE_EDGE {
            -1
        } else if value > max - RESIZE_EDGE {
            1
        } else {
            0
        }
    };
    let (direction, cursor) = match (
        edge(pos.x, window.left(), window.right()),
        edge(pos.y, window.top(), window.bottom()),
    ) {
        (-1, -1) => (Dir::NorthWest, Cursor::ResizeNwSe),
        (1, -1) => (Dir::NorthEast, Cursor::ResizeNeSw),
        (-1, 1) => (Dir::SouthWest, Cursor::ResizeNeSw),
        (1, 1) => (Dir::SouthEast, Cursor::ResizeNwSe),
        (-1, 0) => (Dir::West, Cursor::ResizeHorizontal),
        (1, 0) => (Dir::East, Cursor::ResizeHorizontal),
        (0, -1) => (Dir::North, Cursor::ResizeVertical),
        (0, 1) => (Dir::South, Cursor::ResizeVertical),
        _ => return,
    };
    ctx.set_cursor_icon(cursor);
    if ctx.input(|i| i.pointer.primary_pressed()) {
        ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(direction));
    }
}

fn band() -> egui::Frame {
    egui::Frame::NONE
        .fill(SURFACE)
        .inner_margin(egui::Margin::symmetric(16, 10))
}

fn primary(ui: &mut egui::Ui, label: &str, enabled: bool) -> egui::Response {
    ui.add_enabled(
        enabled,
        egui::Button::new(
            RichText::new(label)
                .color(Color32::from_rgb(42, 23, 16))
                .strong(),
        )
        .fill(PEACH)
        .corner_radius(6)
        .min_size(ACTION_SIZE),
    )
}

fn queue_table(ui: &mut egui::Ui, rows: &[FileRow]) {
    TableBuilder::new(ui)
        .striped(true)
        .resizable(false)
        .cell_layout(egui::Layout::left_to_right(Align::Center))
        .column(Column::exact(THUMBNAIL_SIZE + 6.0))
        .column(Column::remainder().at_least(110.0).clip(true))
        .column(Column::exact(68.0))
        .column(Column::exact(88.0))
        .column(Column::exact(96.0))
        .body(|body| {
            body.rows(THUMBNAIL_SIZE + 2.0, rows.len(), |mut row| {
                let file = &rows[row.index()];
                row.col(|ui| {
                    if let Some(texture) = &file.preview {
                        ui.add(
                            egui::Image::new((texture.id(), egui::Vec2::splat(THUMBNAIL_SIZE)))
                                .corner_radius(4),
                        );
                    } else {
                        let (rect, response) = ui.allocate_exact_size(
                            egui::Vec2::splat(THUMBNAIL_SIZE),
                            egui::Sense::hover(),
                        );
                        ui.painter().rect_filled(rect, 4, SURFACE);
                        ui.painter().text(
                            rect.center(),
                            egui::Align2::CENTER_CENTER,
                            "—",
                            egui::FontId::default(),
                            MUTED,
                        );
                        response.on_hover_text("Preview unavailable");
                    }
                });
                row.col(|ui| {
                    ui.add(egui::Label::new(&file.info.name).truncate())
                        .on_hover_text(&file.info.full_path);
                });
                row.col(|ui| {
                    ui.label(format_bytes(file.info.size_bytes));
                });
                row.col(|ui| {
                    let (w, h) = file.info.resolution;
                    ui.label(if w > 0 {
                        format!("{w}×{h}")
                    } else {
                        "n/a".into()
                    });
                });
                row.col(|ui| {
                    let (label, color) = match file.status {
                        ConversionStatus::Idle => ("Queued", MUTED),
                        ConversionStatus::Started => ("Converting", PEACH),
                        ConversionStatus::Completed => {
                            ("Completed", Color32::from_rgb(144, 217, 173))
                        }
                        ConversionStatus::Error => ("Failed", Color32::from_rgb(255, 153, 150)),
                    };
                    let status = ui.add(
                        egui::Button::new(RichText::new(label).color(color).strong())
                            .sense(egui::Sense::hover())
                            .fill(color.gamma_multiply(0.20))
                            .stroke(egui::Stroke::new(1.0, color.gamma_multiply(0.54)))
                            .corner_radius(12)
                            .min_size(egui::vec2(92.0, 26.0)),
                    );
                    if file.status == ConversionStatus::Error {
                        status.on_hover_text(file.error.as_deref().unwrap_or("Unknown error"));
                    }
                });
            });
        });
}

fn eta_label(rows: &[FileRow], elapsed: Duration) -> Option<String> {
    if elapsed <= Duration::from_secs(10) {
        return None;
    }
    let mut total = 0.0;
    let mut done = 0.0;
    for row in rows {
        let weight = row.info.size_bytes.max(1) as f64;
        total += weight;
        let fraction = match row.status {
            ConversionStatus::Completed | ConversionStatus::Error => 1.0,
            ConversionStatus::Started => row
                .info
                .duration_secs
                .map_or(0.0, |secs| (row.video_position / secs).clamp(0.0, 1.0)),
            ConversionStatus::Idle => 0.0,
        };
        done += weight * fraction;
    }
    if done == 0.0 {
        return Some("ETA estimating…".into());
    }
    let secs = (elapsed.as_secs_f64() * ((total - done) / done)).ceil() as u64;
    let time = match secs {
        0 => "finishing…".into(),
        1..60 => format!("{secs}s"),
        60..3600 => format!("{}m {}s", secs / 60, secs % 60),
        _ => format!("{}h {}m", secs / 3600, secs / 60 % 60),
    };
    Some(format!("ETA {time}"))
}

fn format_bytes(bytes: u64) -> String {
    let mut size = bytes as f64;
    let mut unit = "B";
    for next in ["KiB", "MiB", "GiB", "TiB"] {
        if size < 1024.0 {
            break;
        }
        size /= 1024.0;
        unit = next;
    }
    format!("{size:.1} {unit}")
}

#[cfg(test)]
mod tests {
    use super::*;
    fn info(path: &str) -> FileRow {
        FileRow {
            preview: None,
            video_position: 0.0,
            status: ConversionStatus::Idle,
            error: None,
            info: MediaFileInfo {
                full_path: path.into(),
                name: path.into(),
                size_bytes: 1,
                resolution: (0, 0),
                duration_secs: None,
                media_kind: MediaKind::Heic,
            },
        }
    }
    #[test]
    fn selection_is_unique_and_keeps_order() {
        let mut state = QueueState::default();
        state.apply(WorkerMessage::Probed(vec![info("b"), info("a"), info("b")]));
        state.apply(WorkerMessage::Probed(vec![info("a"), info("c")]));
        assert_eq!(
            state
                .rows
                .iter()
                .map(|row| row.info.full_path.as_str())
                .collect::<Vec<_>>(),
            ["b", "a", "c"]
        );
    }
    #[test]
    fn only_batch_completion_unlocks_conversion_controls() {
        let mut state = QueueState {
            activity: Activity::Converting(Instant::now()),
            ..Default::default()
        };
        state.apply(WorkerMessage::Progress(ProgressUpdate {
            filename: "a".into(),
            status: ConversionStatus::Completed,
            error: None,
        }));
        assert!(matches!(state.activity, Activity::Converting(_)));
        state.apply(WorkerMessage::Finished);
        assert!(state.activity == Activity::Ready);
    }

    #[test]
    fn eta_waits_ten_seconds_and_tracks_a_single_video() {
        let mut rows = [info("clip.mov")];
        rows[0].status = ConversionStatus::Started;
        rows[0].info.duration_secs = Some(120.0);
        assert_eq!(eta_label(&rows, Duration::from_secs(10)), None);
        let elapsed = Duration::from_secs(12);
        assert_eq!(
            eta_label(&rows, elapsed).as_deref(),
            Some("ETA estimating…")
        );
        rows[0].video_position = 30.0;
        assert_eq!(eta_label(&rows, elapsed).as_deref(), Some("ETA 36s"));
    }

    #[test]
    fn window_frame_dispatches_pointer_actions() {
        use eframe::App;
        use egui::{Event, ResizeDirection as Dir, ViewportCommand as Cmd};
        let ctx = egui::Context::default();
        let mut app = ConverterApp::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
        let mut frame = eframe::Frame::_new_kittest();
        let mut render = |events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(800.0, 600.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| app.ui(ui, &mut frame),
            );
            output.textures_delta.clear();
            output
                .viewport_output
                .remove(&egui::ViewportId::ROOT)
                .unwrap()
                .commands
        };
        let mut click = |x, y| {
            let pos = egui::pos2(x, y);
            render(vec![Event::PointerMoved(pos)]);
            let mut commands = Vec::new();
            for pressed in [true, false] {
                commands.extend(render(vec![Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                }]));
            }
            commands
                .into_iter()
                .filter(|cmd| matches!(cmd, Cmd::Close | Cmd::StartDrag | Cmd::BeginResize(_)))
                .collect::<Vec<_>>()
        };
        assert_eq!(click(120.0, 18.0), [Cmd::StartDrag]);
        assert_eq!(click(766.0, 21.0), [Cmd::Close]);
        assert!(click(150.0, 200.0).is_empty());
        if !cfg!(target_os = "macos") {
            for (x, y, dir) in [
                (2., 2., Dir::NorthWest),
                (400., 2., Dir::North),
                (798., 2., Dir::NorthEast),
                (2., 300., Dir::West),
                (798., 300., Dir::East),
                (2., 598., Dir::SouthWest),
                (400., 598., Dir::South),
                (798., 598., Dir::SouthEast),
            ] {
                assert_eq!(click(x, y), [Cmd::BeginResize(dir)]);
            }
        }
    }

    #[test]
    fn queue_and_settings_fit_supported_window_sizes() {
        use eframe::App;
        for size in [egui::vec2(650.0, 400.0), egui::vec2(800.0, 600.0)] {
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
            let ctx = egui::Context::default();
            let cc = eframe::CreationContext::_new_kittest(ctx.clone());
            let mut app = ConverterApp::new(&cc);
            let mut frame = eframe::Frame::_new_kittest();

            let mut check_visible = |app: &mut ConverterApp, labels: &[&str]| {
                let mut render = || {
                    ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(screen),
                            ..Default::default()
                        },
                        |ui| app.ui(ui, &mut frame),
                    )
                };
                // Windows and tables use their first frame to measure their contents.
                render().textures_delta.clear();
                let mut output = render();
                output.textures_delta.clear();
                for label in labels {
                    let visible = output.shapes.iter().any(|item| {
                        let egui::Shape::Text(text) = &item.shape else {
                            return false;
                        };
                        text.galley.text() == *label
                            && screen
                                .intersect(item.clip_rect)
                                .expand(1.0)
                                .contains_rect(text.visual_bounding_rect())
                    });
                    assert!(visible, "{label:?} should be visible at {size:?}");
                }
            };
            check_visible(&mut app, &["HEIC Nope", "Add files"]);
            app.queue.activity = Activity::Reading;
            check_visible(&mut app, &["Reading files…"]);

            let mut video = info("clip.MOV");
            video.info.media_kind = MediaKind::Mov;
            app.queue.apply(WorkerMessage::Probed(vec![
                info(&format!("{}.heic", "long photo name ".repeat(20))),
                video,
            ]));
            check_visible(&mut app, &["Add files", "Clear all", "Queued", "Continue"]);
            app.settings_open = true;
            app.same_as_input = false;
            app.settings.output_dir = Some("long folder/".repeat(45).into());
            check_visible(
                &mut app,
                &[
                    "Choose folder…",
                    "JPEG quality",
                    "Concurrent jobs",
                    "Start conversion",
                ],
            );
            app.settings_open = false;
            app.queue.activity = Activity::Converting(Instant::now());
            app.queue.rows[0].status = ConversionStatus::Completed;
            app.queue.rows[1].status = ConversionStatus::Started;
            check_visible(
                &mut app,
                &["Completed", "Converting", "Converting…  1 of 2 finished"],
            );
            app.queue.rows[1].status = ConversionStatus::Error;
            app.queue.rows[1].error = Some("Unreadable video".into());
            app.queue.apply(WorkerMessage::Finished);
            check_visible(&mut app, &["Completed", "Failed", "Continue"]);
        }
    }
}

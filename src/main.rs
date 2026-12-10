#![cfg_attr(windows, windows_subsystem = "windows")]

fn main() -> eframe::Result {
    #[cfg(windows)]
    heic_nope::media::configure_heif_plugins();
    let icon = image::load_from_memory(include_bytes!("../assets/icons/icon.png"))
        .expect("invalid embedded icon")
        .into_rgba8();
    let (width, height) = icon.dimensions();
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            // AppKit supplies edge resizing for a transparent full-size title bar.
            .with_decorations(cfg!(target_os = "macos"))
            .with_fullsize_content_view(true)
            .with_titlebar_shown(false)
            .with_title_shown(false)
            .with_titlebar_buttons_shown(false)
            .with_minimize_button(false)
            .with_maximize_button(false)
            .with_inner_size([800.0, 600.0])
            .with_min_inner_size([650.0, 400.0])
            .with_icon(eframe::egui::IconData {
                rgba: icon.into_raw(),
                width,
                height,
            }),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    eframe::run_native(
        "HEIC Nope",
        options,
        Box::new(|cc| Ok(Box::new(heic_nope::ui::ConverterApp::new(cc)))),
    )
}

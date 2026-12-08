#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use egui::ViewportBuilder;
use mdx_app::ui::MdxApp;

fn main() -> eframe::Result<()> {
    let icon = load_window_icon();
    let mut viewport = ViewportBuilder::default()
        .with_inner_size([1060.0, 640.0])
        .with_min_inner_size([680.0, 520.0]);
    if let Some(ic) = icon {
        viewport = viewport.with_icon(ic);
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "MIC DESTRUCTION X (Rust)",
        options,
        Box::new(|cc| Ok(Box::new(MdxApp::new(cc, None)))),
    )
}

fn load_window_icon() -> Option<egui::IconData> {
    let bytes = include_bytes!("../assets/logo.png");
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (w, h) = (img.width(), img.height());
    Some(egui::IconData {
        rgba: img.into_raw(),
        width: w,
        height: h,
    })
}

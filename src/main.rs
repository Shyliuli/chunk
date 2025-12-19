mod app;
mod config;
mod executor;
mod planner;
mod storage;
mod template;
mod ui;

use app::ChunkApp;

fn main() -> eframe::Result<()> {
    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1024.0, 768.0])
            .with_min_inner_size([900.0, 600.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Chunk",
        native_options,
        Box::new(|_cc| Box::new(ChunkApp::default())),
    )
}

mod app;
mod ui_theme;

use app::RustNoteApp;
use eframe::egui;

fn parse_smoke_exit_ms() -> Option<u64> {
    let args: Vec<String> = std::env::args().collect();
    let mut i = 1;
    while i < args.len() {
        if args[i] == "--smoke-exit-ms" && i + 1 < args.len() {
            return args[i + 1].parse::<u64>().ok();
        }
        i += 1;
    }
    None
}

fn main() -> eframe::Result<()> {
    let smoke_exit_ms = parse_smoke_exit_ms();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("RustNote")
            .with_inner_size([1240.0, 790.0])
            .with_min_inner_size([960.0, 560.0]),
        ..Default::default()
    };

    eframe::run_native(
        "RustNote",
        options,
        Box::new(move |cc| Ok(Box::new(RustNoteApp::new(cc, smoke_exit_ms)))),
    )
}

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

fn load_app_icon() -> Option<egui::IconData> {
    const PNG_BYTES: &[u8] = include_bytes!("../assets/rustnote.png");
    eframe::icon_data::from_png_bytes(PNG_BYTES).ok()
}

fn main() -> eframe::Result<()> {
    rustnote::crash_report::install_panic_hook(
        "rustnote",
        "RustNote",
        env!("CARGO_PKG_VERSION"),
        "Kertik-Creative/rustnote",
    );
    let smoke_exit_ms = parse_smoke_exit_ms();
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("RustNote")
        .with_inner_size([1240.0, 790.0])
        .with_min_inner_size([960.0, 560.0]);
    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "RustNote",
        options,
        Box::new(move |cc| Ok(Box::new(RustNoteApp::new(cc, smoke_exit_ms)))),
    )
}

#[cfg(test)]
mod tests {
    use super::load_app_icon;

    #[test]
    fn embedded_app_icon_decodes() {
        let icon = load_app_icon().expect("assets/rustnote.png must decode as valid IconData");
        assert!(icon.width > 0 && icon.height > 0);
        assert_eq!(icon.rgba.len(), (icon.width * icon.height * 4) as usize);
    }
}

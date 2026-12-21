use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Pos2, Rect,
    Response, Sense, Shape, Stroke, StrokeKind, Vec2,
};
use std::sync::Arc;

/// Palette tokens supporting both refined Light (default OneNote) and Dark themes.
#[derive(Debug, Clone, Copy)]
pub struct Theme {
    pub dark: bool,
    pub brand: Color32,
    pub brand_dark: Color32,
    pub brand_soft: Color32,
    pub brand_border: Color32,
    pub header_bg: Color32,
    pub header_pill: Color32,
    pub header_pill_hover: Color32,
    pub header_text: Color32,
    pub header_muted: Color32,
    pub rail_bg: Color32,
    pub pages_bg: Color32,
    pub ribbon_bg: Color32,
    pub canvas_bg: Color32,
    pub card_bg: Color32,
    pub card_hover_bg: Color32,
    pub code_bg: Color32,
    pub border: Color32,
    pub border_strong: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
    pub paper_line: Color32,
    pub paper_dot: Color32,
    pub success: Color32,
    pub danger: Color32,
    pub warning: Color32,
    pub tb_bg: Color32,
    pub tb_key: Color32,
    pub tb_key_hover: Color32,
    pub tb_border: Color32,
    pub tb_text: Color32,
    pub tb_muted: Color32,
}

impl Theme {
    pub fn light() -> Self {
        Self {
            dark: false,
            brand: Color32::from_rgb(0x77, 0x19, 0xAA),
            brand_dark: Color32::from_rgb(0x5A, 0x11, 0x82),
            brand_soft: Color32::from_rgb(0xF3, 0xE8, 0xFA),
            brand_border: Color32::from_rgb(0xC9, 0xA0, 0xE6),
            header_bg: Color32::from_rgb(0x6E, 0x18, 0x9C),
            header_pill: Color32::from_rgba_unmultiplied(255, 255, 255, 36),
            header_pill_hover: Color32::from_rgba_unmultiplied(255, 255, 255, 62),
            header_text: Color32::WHITE,
            header_muted: Color32::from_rgb(0xE8, 0xD5, 0xF7),
            rail_bg: Color32::from_rgb(0xF4, 0xF3, 0xF7),
            pages_bg: Color32::from_rgb(0xFA, 0xF9, 0xFC),
            ribbon_bg: Color32::from_rgb(0xF7, 0xF6, 0xFA),
            canvas_bg: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            card_bg: Color32::from_rgba_unmultiplied(255, 255, 255, 240),
            card_hover_bg: Color32::from_rgba_unmultiplied(255, 255, 255, 252),
            code_bg: Color32::from_rgb(0xF4, 0xF3, 0xF8),
            border: Color32::from_rgb(0xE4, 0xE0, 0xEC),
            border_strong: Color32::from_rgb(0xCF, 0xC8, 0xDC),
            text_primary: Color32::from_rgb(0x1F, 0x1C, 0x26),
            text_secondary: Color32::from_rgb(0x55, 0x4F, 0x62),
            text_muted: Color32::from_rgb(0x88, 0x82, 0x96),
            paper_line: Color32::from_rgb(0xEA, 0xED, 0xF5),
            paper_dot: Color32::from_rgb(0xCE, 0xD3, 0xE1),
            success: Color32::from_rgb(0x16, 0x8A, 0x42),
            danger: Color32::from_rgb(0xC9, 0x2A, 0x2A),
            warning: Color32::from_rgb(0xC9, 0x6F, 0x08),
            tb_bg: Color32::from_rgb(0x14, 0x14, 0x17),
            tb_key: Color32::from_rgb(0x2D, 0x2D, 0x35),
            tb_key_hover: Color32::from_rgb(0x3D, 0x3D, 0x48),
            tb_border: Color32::from_rgb(0x40, 0x40, 0x4C),
            tb_text: Color32::from_rgb(0xF4, 0xF4, 0xF6),
            tb_muted: Color32::from_rgb(0x9A, 0x9A, 0xA8),
        }
    }

    pub fn dark() -> Self {
        Self {
            dark: true,
            brand: Color32::from_rgb(0x9D, 0x4E, 0xDD),
            brand_dark: Color32::from_rgb(0x4A, 0x12, 0x6B),
            brand_soft: Color32::from_rgba_unmultiplied(157, 78, 221, 44),
            brand_border: Color32::from_rgba_unmultiplied(186, 120, 240, 120),
            header_bg: Color32::from_rgb(0x38, 0x10, 0x52),
            header_pill: Color32::from_rgba_unmultiplied(255, 255, 255, 26),
            header_pill_hover: Color32::from_rgba_unmultiplied(255, 255, 255, 48),
            header_text: Color32::from_rgb(0xF8, 0xF5, 0xFC),
            header_muted: Color32::from_rgb(0xD2, 0xBE, 0xE6),
            rail_bg: Color32::from_rgb(0x18, 0x17, 0x1C),
            pages_bg: Color32::from_rgb(0x1E, 0x1C, 0x24),
            ribbon_bg: Color32::from_rgb(0x21, 0x1F, 0x28),
            canvas_bg: Color32::from_rgb(0x16, 0x15, 0x1A),
            card_bg: Color32::from_rgba_unmultiplied(36, 33, 44, 232),
            card_hover_bg: Color32::from_rgba_unmultiplied(44, 40, 54, 248),
            code_bg: Color32::from_rgb(0x11, 0x10, 0x15),
            border: Color32::from_rgb(0x31, 0x2D, 0x3B),
            border_strong: Color32::from_rgb(0x46, 0x40, 0x55),
            text_primary: Color32::from_rgb(0xEF, 0xEC, 0xF5),
            text_secondary: Color32::from_rgb(0xB6, 0xAE, 0xC4),
            text_muted: Color32::from_rgb(0x7F, 0x78, 0x8F),
            paper_line: Color32::from_rgb(0x23, 0x20, 0x2B),
            paper_dot: Color32::from_rgb(0x31, 0x2D, 0x3D),
            success: Color32::from_rgb(0x3F, 0xC2, 0x70),
            danger: Color32::from_rgb(0xF0, 0x62, 0x62),
            warning: Color32::from_rgb(0xF2, 0xA9, 0x3B),
            tb_bg: Color32::from_rgb(0x0E, 0x0E, 0x11),
            tb_key: Color32::from_rgb(0x24, 0x24, 0x2B),
            tb_key_hover: Color32::from_rgb(0x34, 0x34, 0x3F),
            tb_border: Color32::from_rgb(0x3A, 0x3A, 0x45),
            tb_text: Color32::from_rgb(0xF4, 0xF4, 0xF6),
            tb_muted: Color32::from_rgb(0x90, 0x90, 0x9F),
        }
    }

    pub fn for_mode(dark: bool) -> Self {
        if dark {
            Self::dark()
        } else {
            Self::light()
        }
    }

    pub fn apply(&self, ctx: &egui::Context) {
        let mut visuals = if self.dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        visuals.window_corner_radius = CornerRadius::same(10);
        visuals.menu_corner_radius = CornerRadius::same(8);
        visuals.window_fill = if self.dark {
            Color32::from_rgb(0x21, 0x1F, 0x28)
        } else {
            Color32::WHITE
        };
        visuals.window_stroke = Stroke::new(1.0_f32, self.border_strong);
        visuals.panel_fill = self.canvas_bg;
        visuals.override_text_color = Some(self.text_primary);
        visuals.selection.bg_fill = self.brand_soft;
        visuals.selection.stroke = Stroke::new(1.0_f32, self.brand);
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, self.border);
        visuals.widgets.inactive.corner_radius = CornerRadius::same(6);
        visuals.widgets.hovered.corner_radius = CornerRadius::same(6);
        visuals.widgets.active.corner_radius = CornerRadius::same(6);
        visuals.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
        visuals.widgets.hovered.weak_bg_fill = if self.dark {
            Color32::from_rgba_unmultiplied(255, 255, 255, 18)
        } else {
            Color32::from_rgba_unmultiplied(119, 25, 170, 14)
        };
        visuals.widgets.active.weak_bg_fill = self.brand_soft;
        ctx.set_visuals(visuals);

        let mut style = (*ctx.style()).clone();
        style.spacing.item_spacing = Vec2::new(6.0, 6.0);
        style.spacing.button_padding = Vec2::new(8.0, 4.0);
        style.spacing.interact_size.y = 26.0;
        ctx.set_style(style);
    }
}

/// Loads crisp native system fonts when available, falling back cleanly to egui's built-in fonts.
pub fn configure_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    let proportional_candidates: &[&str] = &[
        #[cfg(target_os = "macos")]
        "/System/Library/Fonts/SFNS.ttf",
        #[cfg(target_os = "macos")]
        "/System/Library/Fonts/Supplemental/Arial.ttf",
        #[cfg(target_os = "linux")]
        "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
        #[cfg(target_os = "linux")]
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        #[cfg(target_os = "linux")]
        "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
    ];
    for path in proportional_candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert("sys_prop".to_owned(), Arc::new(FontData::from_owned(bytes)));
            if let Some(fam) = fonts.families.get_mut(&FontFamily::Proportional) {
                fam.insert(0, "sys_prop".to_owned());
            }
            break;
        }
    }

    let mono_candidates: &[&str] = &[
        #[cfg(target_os = "macos")]
        "/System/Library/Fonts/SFNSMono.ttf",
        #[cfg(target_os = "macos")]
        "/Library/Fonts/SourceCodePro-Regular.ttf",
        #[cfg(target_os = "linux")]
        "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
        #[cfg(target_os = "linux")]
        "/usr/share/fonts/truetype/liberation/LiberationMono-Regular.ttf",
    ];
    for path in mono_candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert("sys_mono".to_owned(), Arc::new(FontData::from_owned(bytes)));
            if let Some(fam) = fonts.families.get_mut(&FontFamily::Monospace) {
                fam.insert(0, "sys_mono".to_owned());
            }
            break;
        }
    }

    ctx.set_fonts(fonts);
}

// ---------------------------------------------------------------------------
// Crisp vector icons drawn with egui::Painter (zero missing-glyph boxes!)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Plus,
    Close,
    ChevronDown,
    Transfer,
    Export,
    Search,
    Pin,
    PinFilled,
    Grip,
    Text,
    Heading,
    Todo,
    Bullets,
    Code,
    Quote,
    Table,
    Callout,
    Cursor,
    Ink,
    Highlighter,
    Eraser,
    Undo,
    Trash,
    Check,
    Sun,
    Moon,
    TouchBar,
    Save,
    Tag,
}

pub fn paint_icon(painter: &egui::Painter, center: Pos2, size: f32, icon: Icon, color: Color32) {
    let r = size * 0.42;
    let sw = (size * 0.105).max(1.2);
    let st = Stroke::new(sw, color);

    match icon {
        Icon::Plus => {
            painter.line_segment(
                [Pos2::new(center.x - r, center.y), Pos2::new(center.x + r, center.y)],
                st,
            );
            painter.line_segment(
                [Pos2::new(center.x, center.y - r), Pos2::new(center.x, center.y + r)],
                st,
            );
        }
        Icon::Close => {
            let d = r * 0.8;
            painter.line_segment(
                [Pos2::new(center.x - d, center.y - d), Pos2::new(center.x + d, center.y + d)],
                st,
            );
            painter.line_segment(
                [Pos2::new(center.x + d, center.y - d), Pos2::new(center.x - d, center.y + d)],
                st,
            );
        }
        Icon::ChevronDown => {
            let w = r * 0.85;
            let h = r * 0.45;
            painter.add(Shape::line(
                vec![
                    Pos2::new(center.x - w, center.y - h * 0.5),
                    Pos2::new(center.x, center.y + h),
                    Pos2::new(center.x + w, center.y - h * 0.5),
                ],
                st,
            ));
        }
        Icon::Transfer => {
            // Top right-arrow
            let y1 = center.y - r * 0.42;
            painter.line_segment([Pos2::new(center.x - r, y1), Pos2::new(center.x + r, y1)], st);
            painter.add(Shape::line(
                vec![
                    Pos2::new(center.x + r * 0.45, y1 - r * 0.42),
                    Pos2::new(center.x + r, y1),
                    Pos2::new(center.x + r * 0.45, y1 + r * 0.42),
                ],
                st,
            ));
            // Bottom left-arrow
            let y2 = center.y + r * 0.42;
            painter.line_segment([Pos2::new(center.x - r, y2), Pos2::new(center.x + r, y2)], st);
            painter.add(Shape::line(
                vec![
                    Pos2::new(center.x - r * 0.45, y2 - r * 0.42),
                    Pos2::new(center.x - r, y2),
                    Pos2::new(center.x - r * 0.45, y2 + r * 0.42),
                ],
                st,
            ));
        }
        Icon::Export => {
            // Upward arrow leaving tray
            painter.line_segment(
                [Pos2::new(center.x, center.y + r * 0.25), Pos2::new(center.x, center.y - r * 0.9)],
                st,
            );
            painter.add(Shape::line(
                vec![
                    Pos2::new(center.x - r * 0.45, center.y - r * 0.45),
                    Pos2::new(center.x, center.y - r * 0.9),
                    Pos2::new(center.x + r * 0.45, center.y - r * 0.45),
                ],
                st,
            ));
            painter.add(Shape::line(
                vec![
                    Pos2::new(center.x - r * 0.85, center.y + r * 0.2),
                    Pos2::new(center.x - r * 0.85, center.y + r * 0.8),
                    Pos2::new(center.x + r * 0.85, center.y + r * 0.8),
                    Pos2::new(center.x + r * 0.85, center.y + r * 0.2),
                ],
                st,
            ));
        }
        Icon::Search => {
            let c = Pos2::new(center.x - r * 0.18, center.y - r * 0.18);
            painter.circle_stroke(c, r * 0.62, st);
            painter.line_segment(
                [
                    Pos2::new(c.x + r * 0.44, c.y + r * 0.44),
                    Pos2::new(center.x + r * 0.95, center.y + r * 0.95),
                ],
                st,
            );
        }
        Icon::Pin | Icon::PinFilled => {
            let pts: Vec<Pos2> = (0..10)
                .map(|i| {
                    let ang = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
                    let rad = if i % 2 == 0 { r } else { r * 0.44 };
                    Pos2::new(center.x + ang.cos() * rad, center.y + ang.sin() * rad)
                })
                .collect();
            if matches!(icon, Icon::PinFilled) {
                painter.add(Shape::convex_polygon(pts, color, Stroke::NONE));
            } else {
                let mut closed = pts;
                closed.push(closed[0]);
                painter.add(Shape::line(closed, st));
            }
        }
        Icon::Grip => {
            let dot_r = (size * 0.085).max(1.1);
            for col in [-0.32_f32, 0.32_f32] {
                for row in [-0.62_f32, 0.0_f32, 0.62_f32] {
                    painter.circle_filled(
                        Pos2::new(center.x + col * r, center.y + row * r),
                        dot_r,
                        color,
                    );
                }
            }
        }
        Icon::Text => {
            let y_top = center.y - r * 0.72;
            painter.line_segment(
                [Pos2::new(center.x - r * 0.75, y_top), Pos2::new(center.x + r * 0.75, y_top)],
                Stroke::new(sw * 1.15, color),
            );
            painter.line_segment(
                [Pos2::new(center.x, y_top), Pos2::new(center.x, center.y + r * 0.8)],
                Stroke::new(sw * 1.15, color),
            );
        }
        Icon::Heading => {
            let h = r * 0.75;
            let x1 = center.x - r * 0.55;
            let x2 = center.x + r * 0.55;
            painter.line_segment([Pos2::new(x1, center.y - h), Pos2::new(x1, center.y + h)], Stroke::new(sw * 1.15, color));
            painter.line_segment([Pos2::new(x2, center.y - h), Pos2::new(x2, center.y + h)], Stroke::new(sw * 1.15, color));
            painter.line_segment([Pos2::new(x1, center.y), Pos2::new(x2, center.y)], Stroke::new(sw * 1.15, color));
        }
        Icon::Todo => {
            let box_rect = Rect::from_center_size(center, Vec2::splat(r * 1.65));
            painter.rect_stroke(box_rect, CornerRadius::same(2), st, StrokeKind::Inside);
            painter.add(Shape::line(
                vec![
                    Pos2::new(center.x - r * 0.42, center.y + r * 0.05),
                    Pos2::new(center.x - r * 0.1, center.y + r * 0.38),
                    Pos2::new(center.x + r * 0.48, center.y - r * 0.32),
                ],
                st,
            ));
        }
        Icon::Bullets => {
            for row in [-0.55_f32, 0.0_f32, 0.55_f32] {
                let y = center.y + row * r;
                painter.circle_filled(Pos2::new(center.x - r * 0.72, y), sw * 0.75, color);
                painter.line_segment(
                    [Pos2::new(center.x - r * 0.3, y), Pos2::new(center.x + r * 0.88, y)],
                    st,
                );
            }
        }
        Icon::Code => {
            painter.add(Shape::line(
                vec![
                    Pos2::new(center.x - r * 0.35, center.y - r * 0.55),
                    Pos2::new(center.x - r * 0.9, center.y),
                    Pos2::new(center.x - r * 0.35, center.y + r * 0.55),
                ],
                st,
            ));
            painter.add(Shape::line(
                vec![
                    Pos2::new(center.x + r * 0.35, center.y - r * 0.55),
                    Pos2::new(center.x + r * 0.9, center.y),
                    Pos2::new(center.x + r * 0.35, center.y + r * 0.55),
                ],
                st,
            ));
        }
        Icon::Quote => {
            painter.line_segment(
                [Pos2::new(center.x - r * 0.65, center.y - r * 0.7), Pos2::new(center.x - r * 0.65, center.y + r * 0.7)],
                Stroke::new(sw * 1.4, color),
            );
            painter.line_segment(
                [Pos2::new(center.x - r * 0.15, center.y - r * 0.32), Pos2::new(center.x + r * 0.8, center.y - r * 0.32)],
                st,
            );
            painter.line_segment(
                [Pos2::new(center.x - r * 0.15, center.y + r * 0.25), Pos2::new(center.x + r * 0.55, center.y + r * 0.25)],
                st,
            );
        }
        Icon::Table => {
            let rect = Rect::from_center_size(center, Vec2::new(r * 1.85, r * 1.55));
            painter.rect_stroke(rect, CornerRadius::same(2), st, StrokeKind::Inside);
            painter.line_segment([Pos2::new(rect.min.x, center.y - r * 0.22), Pos2::new(rect.max.x, center.y - r * 0.22)], st);
            painter.line_segment([Pos2::new(rect.min.x, center.y + r * 0.28), Pos2::new(rect.max.x, center.y + r * 0.28)], st);
            painter.line_segment([Pos2::new(center.x, rect.min.y), Pos2::new(center.x, rect.max.y)], st);
        }
        Icon::Callout => {
            let rect = Rect::from_center_size(center, Vec2::new(r * 1.7, r * 1.5));
            painter.rect_stroke(rect, CornerRadius::same(3), st, StrokeKind::Inside);
            painter.circle_filled(Pos2::new(center.x, center.y - r * 0.34), sw * 0.7, color);
            painter.line_segment([Pos2::new(center.x, center.y - r * 0.02), Pos2::new(center.x, center.y + r * 0.45)], st);
        }
        Icon::Cursor => {
            let pts = vec![
                Pos2::new(center.x - r * 0.5, center.y - r * 0.8),
                Pos2::new(center.x - r * 0.5, center.y + r * 0.7),
                Pos2::new(center.x - r * 0.05, center.y + r * 0.35),
                Pos2::new(center.x + r * 0.58, center.y + r * 0.35),
            ];
            let mut closed = pts.clone();
            closed.push(pts[0]);
            painter.add(Shape::line(closed, st));
        }
        Icon::Ink => {
            // Diagonal fountain pen
            let pts = vec![
                Pos2::new(center.x - r * 0.82, center.y + r * 0.82),
                Pos2::new(center.x - r * 0.55, center.y + r * 0.15),
                Pos2::new(center.x + r * 0.48, center.y - r * 0.85),
                Pos2::new(center.x + r * 0.85, center.y - r * 0.48),
                Pos2::new(center.x - r * 0.15, center.y + r * 0.55),
                Pos2::new(center.x - r * 0.82, center.y + r * 0.82),
            ];
            painter.add(Shape::line(pts, st));
        }
        Icon::Highlighter => {
            // Angled chisel marker + highlight underline
            let bar = Rect::from_min_max(
                Pos2::new(center.x - r * 0.85, center.y + r * 0.42),
                Pos2::new(center.x + r * 0.85, center.y + r * 0.82),
            );
            painter.rect_filled(bar, CornerRadius::same(1), color);
            let tip = vec![
                Pos2::new(center.x - r * 0.35, center.y + r * 0.2),
                Pos2::new(center.x + r * 0.35, center.y - r * 0.78),
                Pos2::new(center.x + r * 0.82, center.y - r * 0.44),
                Pos2::new(center.x + r * 0.12, center.y + r * 0.35),
                Pos2::new(center.x - r * 0.35, center.y + r * 0.2),
            ];
            painter.add(Shape::line(tip, st));
        }
        Icon::Eraser => {
            let pts = vec![
                Pos2::new(center.x - r * 0.75, center.y + r * 0.3),
                Pos2::new(center.x + r * 0.1, center.y - r * 0.65),
                Pos2::new(center.x + r * 0.85, center.y - r * 0.05),
                Pos2::new(center.x + r * 0.15, center.y + r * 0.72),
                Pos2::new(center.x - r * 0.75, center.y + r * 0.3),
            ];
            painter.add(Shape::line(pts, st));
            painter.line_segment(
                [Pos2::new(center.x - r * 0.85, center.y + r * 0.76), Pos2::new(center.x + r * 0.85, center.y + r * 0.76)],
                st,
            );
        }
        Icon::Undo => {
            painter.add(Shape::line(
                vec![
                    Pos2::new(center.x - r * 0.35, center.y - r * 0.72),
                    Pos2::new(center.x - r * 0.85, center.y - r * 0.22),
                    Pos2::new(center.x - r * 0.35, center.y + r * 0.25),
                ],
                st,
            ));
            painter.add(Shape::line(
                vec![
                    Pos2::new(center.x - r * 0.8, center.y - r * 0.22),
                    Pos2::new(center.x + r * 0.45, center.y - r * 0.22),
                    Pos2::new(center.x + r * 0.8, center.y + r * 0.12),
                    Pos2::new(center.x + r * 0.8, center.y + r * 0.5),
                    Pos2::new(center.x + r * 0.45, center.y + r * 0.78),
                    Pos2::new(center.x - r * 0.25, center.y + r * 0.78),
                ],
                st,
            ));
        }
        Icon::Trash => {
            painter.line_segment(
                [Pos2::new(center.x - r * 0.8, center.y - r * 0.45), Pos2::new(center.x + r * 0.8, center.y - r * 0.45)],
                st,
            );
            painter.line_segment(
                [Pos2::new(center.x - r * 0.32, center.y - r * 0.78), Pos2::new(center.x + r * 0.32, center.y - r * 0.78)],
                st,
            );
            let body = Rect::from_min_max(
                Pos2::new(center.x - r * 0.6, center.y - r * 0.42),
                Pos2::new(center.x + r * 0.6, center.y + r * 0.8),
            );
            painter.rect_stroke(body, CornerRadius::same(2), st, StrokeKind::Inside);
        }
        Icon::Check => {
            painter.add(Shape::line(
                vec![
                    Pos2::new(center.x - r * 0.75, center.y + r * 0.05),
                    Pos2::new(center.x - r * 0.15, center.y + r * 0.65),
                    Pos2::new(center.x + r * 0.85, center.y - r * 0.55),
                ],
                Stroke::new(sw * 1.25, color),
            ));
        }
        Icon::Sun => {
            painter.circle_stroke(center, r * 0.45, st);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::FRAC_PI_4;
                painter.line_segment(
                    [
                        Pos2::new(center.x + a.cos() * r * 0.68, center.y + a.sin() * r * 0.68),
                        Pos2::new(center.x + a.cos() * r * 0.98, center.y + a.sin() * r * 0.98),
                    ],
                    st,
                );
            }
        }
        Icon::Moon => {
            painter.circle_filled(center, r * 0.72, color);
            // Approximate crescent cutout via arc lines: use offset dark circle when needed in button
            painter.circle_stroke(center, r * 0.72, st);
        }
        Icon::TouchBar => {
            let rect = Rect::from_center_size(center, Vec2::new(r * 2.0, r * 0.95));
            painter.rect_stroke(rect, CornerRadius::same(3), st, StrokeKind::Inside);
            painter.line_segment(
                [Pos2::new(center.x - r * 0.55, center.y), Pos2::new(center.x - r * 0.15, center.y)],
                st,
            );
            painter.line_segment(
                [Pos2::new(center.x + r * 0.15, center.y), Pos2::new(center.x + r * 0.55, center.y)],
                st,
            );
        }
        Icon::Save => {
            let outer = Rect::from_center_size(center, Vec2::splat(r * 1.65));
            painter.rect_stroke(outer, CornerRadius::same(2), st, StrokeKind::Inside);
            let top = Rect::from_min_max(
                Pos2::new(center.x - r * 0.4, outer.min.y),
                Pos2::new(center.x + r * 0.4, center.y - r * 0.2),
            );
            painter.rect_stroke(top, CornerRadius::same(1), st, StrokeKind::Inside);
            let bot = Rect::from_min_max(
                Pos2::new(center.x - r * 0.45, center.y + r * 0.15),
                Pos2::new(center.x + r * 0.45, outer.max.y),
            );
            painter.rect_stroke(bot, CornerRadius::same(1), st, StrokeKind::Inside);
        }
        Icon::Tag => {
            let pts = vec![
                Pos2::new(center.x - r * 0.85, center.y - r * 0.6),
                Pos2::new(center.x + r * 0.05, center.y - r * 0.6),
                Pos2::new(center.x + r * 0.85, center.y + r * 0.15),
                Pos2::new(center.x + r * 0.15, center.y + r * 0.85),
                Pos2::new(center.x - r * 0.85, center.y - r * 0.1),
                Pos2::new(center.x - r * 0.85, center.y - r * 0.6),
            ];
            painter.add(Shape::line(pts, st));
            painter.circle_filled(Pos2::new(center.x - r * 0.42, center.y - r * 0.22), sw * 0.65, color);
        }
    }
}

/// Draw a sleek pill button with optional vector icon and text.
pub fn pill_button(
    ui: &mut egui::Ui,
    icon: Option<Icon>,
    label: &str,
    height: f32,
    fill: Color32,
    hover_fill: Color32,
    text_color: Color32,
    stroke: Stroke,
    rounding: u8,
) -> Response {
    let font = FontId::proportional(12.5);
    let galley = if label.is_empty() {
        None
    } else {
        Some(ui.painter().layout_no_wrap(label.to_string(), font.clone(), text_color))
    };
    let icon_w = if icon.is_some() { 16.0 } else { 0.0 };
    let gap = if icon.is_some() && galley.is_some() { 6.0 } else { 0.0 };
    let text_w = galley.as_ref().map(|g| g.size().x).unwrap_or(0.0);
    let pad_x = if label.is_empty() { 7.0 } else { 11.0 };
    let total_w = pad_x * 2.0 + icon_w + gap + text_w;

    let (rect, resp) = ui.allocate_exact_size(Vec2::new(total_w, height), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let bg = if resp.hovered() || resp.is_pointer_button_down_on() {
        hover_fill
    } else {
        fill
    };
    ui.painter().rect_filled(rect, CornerRadius::same(rounding), bg);
    if stroke != Stroke::NONE {
        ui.painter().rect_stroke(rect, CornerRadius::same(rounding), stroke, StrokeKind::Inside);
    }

    let mut x = rect.min.x + pad_x;
    if let Some(ic) = icon {
        let ic_center = Pos2::new(x + icon_w * 0.5, rect.center().y);
        paint_icon(ui.painter(), ic_center, 14.0, ic, text_color);
        if matches!(ic, Icon::Moon) {
            // Cut crescent using background fill
            ui.painter().circle_filled(
                Pos2::new(ic_center.x + 2.6, ic_center.y - 2.0),
                4.2,
                bg,
            );
        }
        x += icon_w + gap;
    }
    if let Some(g) = galley {
        ui.painter().galley(
            Pos2::new(x, rect.center().y - g.size().y * 0.5),
            g,
            text_color,
        );
    }
    resp
}

/// Custom app logo tile (`N` badge inside rounded squircle).
pub fn paint_app_badge(ui: &mut egui::Ui, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    ui.painter().rect_filled(
        rect,
        CornerRadius::same(7),
        Color32::from_rgb(0x4E, 0x0E, 0x72),
    );
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(7),
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 65)),
        StrokeKind::Inside,
    );
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        "N",
        FontId::proportional(size * 0.58),
        Color32::WHITE,
    );
}

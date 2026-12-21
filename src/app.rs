use rustnote::model::{
    BlockKind, InkStroke, NoteBlock, Notebook, Page, PageBackground, Section, TextStyle,
    TodoItem, Workspace, SECTION_COLORS,
};
use rustnote::storage;
use rustnote::touchbar::{self, TouchBarAction};
use rustnote::transfer::{self, GraphNotebook, TransferReport};
use chrono::Utc;
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Id, Layout, Pos2, Rect, RichText,
    ScrollArea, Sense, Stroke, StrokeKind, Vec2,
};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use uuid::Uuid;

const ONENOTE_PURPLE: Color32 = Color32::from_rgb(0x77, 0x19, 0xAA);
const ONENOTE_PURPLE_DARK: Color32 = Color32::from_rgb(0x5B, 0x11, 0x84);
const BG_RAIL: Color32 = Color32::from_rgb(0xF6, 0xF5, 0xF8);
const BG_PAGES: Color32 = Color32::from_rgb(0xFB, 0xFA, 0xFD);
const BG_CANVAS: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFF);
const BORDER_SUBTLE: Color32 = Color32::from_rgb(0xE2, 0xDF, 0xE8);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActiveTool {
    Select,
    Text,
    Heading,
    Todo,
    Ink,
    Highlighter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TransferTab {
    Files,
    Graph,
    Demo,
}

pub struct RustNoteApp {
    data_dir: PathBuf,
    workspace: Workspace,
    selected_nb: usize,
    selected_sec: usize,
    selected_page: usize,

    search_query: String,
    focus_search: bool,
    active_tool: ActiveTool,
    active_color_hex: String,
    ink_width: f32,
    current_stroke: Option<InkStroke>,

    new_notebook_open: bool,
    new_notebook_name: String,
    new_section_open: bool,
    new_section_name: String,

    transfer_open: bool,
    transfer_tab: TransferTab,
    transfer_path_input: String,
    transfer_notebook_name: String,
    transfer_report: Option<TransferReport>,
    transfer_error: Option<String>,
    graph_token: String,
    graph_notebooks: Vec<GraphNotebook>,
    graph_status: String,

    touchbar_attached: bool,
    show_touchbar_preview: bool,
    dirty: bool,
    last_save: Option<Instant>,
    status_message: String,
    status_until: Option<Instant>,

    dragging_block: Option<Uuid>,
    smoke_exit_at: Option<Instant>,
}

impl RustNoteApp {
    pub fn new(cc: &eframe::CreationContext<'_>, smoke_exit_ms: Option<u64>) -> Self {
        let mut visuals = egui::Visuals::light();
        visuals.window_corner_radius = CornerRadius::same(8);
        cc.egui_ctx.set_visuals(visuals);

        let data_dir = storage::default_data_dir();
        let workspace = storage::load_workspace(&data_dir);
        let touchbar_attached = touchbar::attach();
        touchbar::set_active_tool(TouchBarAction::ToolText);

        let smoke_exit_at = smoke_exit_ms.map(|ms| Instant::now() + Duration::from_millis(ms));

        Self {
            data_dir,
            workspace,
            selected_nb: 0,
            selected_sec: 0,
            selected_page: 0,
            search_query: String::new(),
            focus_search: false,
            active_tool: ActiveTool::Text,
            active_color_hex: "#7719AA".to_string(),
            ink_width: 2.6,
            current_stroke: None,
            new_notebook_open: false,
            new_notebook_name: String::new(),
            new_section_open: false,
            new_section_name: String::new(),
            transfer_open: false,
            transfer_tab: TransferTab::Files,
            transfer_path_input: String::new(),
            transfer_notebook_name: String::new(),
            transfer_report: None,
            transfer_error: None,
            graph_token: String::new(),
            graph_notebooks: Vec::new(),
            graph_status: String::new(),
            touchbar_attached,
            show_touchbar_preview: true,
            dirty: false,
            last_save: Some(Instant::now()),
            status_message: if touchbar_attached {
                "Ready · Touch Bar connected".to_string()
            } else {
                "Ready".to_string()
            },
            status_until: Some(Instant::now() + Duration::from_secs(5)),
            dragging_block: None,
            smoke_exit_at,
        }
    }

    fn set_status(&mut self, msg: impl Into<String>) {
        self.status_message = msg.into();
        self.status_until = Some(Instant::now() + Duration::from_secs(5));
    }

    fn save_now(&mut self) {
        match storage::save_workspace(&self.data_dir, &self.workspace) {
            Ok(()) => {
                self.dirty = false;
                self.last_save = Some(Instant::now());
                self.set_status("Saved");
            }
            Err(e) => {
                self.set_status(format!("Save failed: {e}"));
            }
        }
    }

    fn clamp_indices(&mut self) {
        self.workspace.ensure_non_empty();
        if self.selected_nb >= self.workspace.notebooks.len() {
            self.selected_nb = self.workspace.notebooks.len() - 1;
        }
        let sec_len = self.workspace.notebooks[self.selected_nb].sections.len();
        if self.selected_sec >= sec_len {
            self.selected_sec = sec_len - 1;
        }
        let page_len = self.workspace.notebooks[self.selected_nb].sections[self.selected_sec]
            .pages
            .len();
        if self.selected_page >= page_len {
            self.selected_page = page_len - 1;
        }
    }

    fn current_page_mut(&mut self) -> &mut Page {
        self.clamp_indices();
        &mut self.workspace.notebooks[self.selected_nb].sections[self.selected_sec].pages
            [self.selected_page]
    }

    fn add_page(&mut self) {
        self.clamp_indices();
        let sec = &mut self.workspace.notebooks[self.selected_nb].sections[self.selected_sec];
        let title = format!("Untitled Page {}", sec.pages.len() + 1);
        sec.pages.insert(0, Page::new(title));
        sec.updated_at = Utc::now();
        self.selected_page = 0;
        self.dirty = true;
        self.set_status("Created new page");
    }

    fn add_section(&mut self, name: &str) {
        self.clamp_indices();
        let nb = &mut self.workspace.notebooks[self.selected_nb];
        let color = SECTION_COLORS[nb.sections.len() % SECTION_COLORS.len()].to_string();
        let sec_name = if name.trim().is_empty() {
            format!("Section {}", nb.sections.len() + 1)
        } else {
            name.trim().to_string()
        };
        nb.sections.push(Section::new(sec_name, color));
        nb.updated_at = Utc::now();
        self.selected_sec = nb.sections.len() - 1;
        self.selected_page = 0;
        self.dirty = true;
        self.set_status("Created new section");
    }

    fn add_notebook(&mut self, name: &str) {
        let color = SECTION_COLORS[self.workspace.notebooks.len() % SECTION_COLORS.len()].to_string();
        let nb_name = if name.trim().is_empty() {
            format!("Notebook {}", self.workspace.notebooks.len() + 1)
        } else {
            name.trim().to_string()
        };
        self.workspace.notebooks.push(Notebook::new(nb_name, color));
        self.selected_nb = self.workspace.notebooks.len() - 1;
        self.selected_sec = 0;
        self.selected_page = 0;
        self.dirty = true;
        self.set_status("Created new notebook");
    }

    fn add_block_kind(&mut self, kind: &str) {
        let accent = self.active_color_hex.clone();
        let page = self.current_page_mut();
        let y = page.next_block_y();
        let block = match kind {
            "heading" => NoteBlock::heading(40.0, y, 620.0, "New Heading", TextStyle::Heading2),
            "todo" => NoteBlock::todo(40.0, y, 420.0, vec![TodoItem::new("New task", false)]),
            "bullets" => NoteBlock::bullets(40.0, y, 460.0, vec!["Bullet point".to_string()]),
            "code" => NoteBlock::text(40.0, y, 560.0, "// code snippet", TextStyle::Code),
            "quote" => NoteBlock::text(40.0, y, 560.0, "Quote...", TextStyle::Quote),
            "table" => NoteBlock::table(
                40.0,
                y,
                560.0,
                vec!["Column 1".to_string(), "Column 2".to_string()],
                vec![vec!["Value".to_string(), "Value".to_string()]],
            ),
            "callout" => NoteBlock::callout(40.0, y, 560.0, "NOTE", "Important callout...", accent),
            _ => NoteBlock::text(40.0, y, 620.0, "", TextStyle::Body),
        };
        page.blocks.push(block);
        page.updated_at = Utc::now();
        self.dirty = true;
    }

    fn apply_touchbar_action(&mut self, action: TouchBarAction) {
        match action {
            TouchBarAction::NewPage => self.add_page(),
            TouchBarAction::NewSection => {
                self.new_section_open = true;
                self.new_section_name.clear();
            }
            TouchBarAction::ToolText => {
                self.active_tool = ActiveTool::Text;
                touchbar::set_active_tool(action);
                self.add_block_kind("text");
            }
            TouchBarAction::ToolHeading => {
                self.active_tool = ActiveTool::Heading;
                touchbar::set_active_tool(action);
                self.add_block_kind("heading");
            }
            TouchBarAction::ToolTodo => {
                self.active_tool = ActiveTool::Todo;
                touchbar::set_active_tool(action);
                self.add_block_kind("todo");
            }
            TouchBarAction::ToolInk => {
                self.active_tool = ActiveTool::Ink;
                touchbar::set_active_tool(action);
                self.set_status("Ink tool active — draw on the canvas");
            }
            TouchBarAction::ToolHighlighter => {
                self.active_tool = ActiveTool::Highlighter;
                touchbar::set_active_tool(action);
                self.set_status("Highlighter active — drag over notes");
            }
            TouchBarAction::Search => {
                self.focus_search = true;
            }
            TouchBarAction::OpenTransfer => {
                self.transfer_open = true;
                self.transfer_error = None;
            }
            TouchBarAction::Save => self.save_now(),
            TouchBarAction::ColorPurple
            | TouchBarAction::ColorBlue
            | TouchBarAction::ColorGreen
            | TouchBarAction::ColorAmber
            | TouchBarAction::ColorRed => {
                if let Some(hex) = action.hex_color() {
                    self.active_color_hex = hex.to_string();
                    self.set_status(format!("Color set to {hex}"));
                }
            }
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let cmd = ctx.input(|i| i.modifiers.command || i.modifiers.mac_cmd);
        let shift = ctx.input(|i| i.modifiers.shift);
        if !cmd {
            return;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::N)) {
            if shift {
                self.new_section_open = true;
                self.new_section_name.clear();
            } else {
                self.add_page();
            }
        }
        if ctx.input(|i| i.key_pressed(egui::Key::F)) {
            self.focus_search = true;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::S)) {
            self.save_now();
        }
        if ctx.input(|i| i.key_pressed(egui::Key::I)) {
            self.transfer_open = true;
            self.transfer_error = None;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::D)) {
            self.active_tool = if self.active_tool == ActiveTool::Ink {
                touchbar::set_active_tool(TouchBarAction::ToolText);
                ActiveTool::Text
            } else {
                touchbar::set_active_tool(TouchBarAction::ToolInk);
                ActiveTool::Ink
            };
        }
    }

    fn render_header(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("header_bar")
            .exact_height(46.0)
            .frame(egui::Frame::NONE.fill(ONENOTE_PURPLE).inner_margin(egui::Margin::symmetric(12, 6)))
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.label(
                        RichText::new("N")
                            .color(Color32::WHITE)
                            .background_color(ONENOTE_PURPLE_DARK)
                            .size(16.0)
                            .strong(),
                    );
                    ui.label(RichText::new("RustNote").color(Color32::WHITE).size(16.0).strong());
                    ui.add_space(10.0);

                    // Notebook selector
                    let current_nb_name = self.workspace.notebooks[self.selected_nb].name.clone();
                    egui::ComboBox::from_id_salt("nb_combo")
                        .selected_text(RichText::new(current_nb_name).color(Color32::WHITE))
                        .width(175.0)
                        .show_ui(ui, |ui| {
                            let names: Vec<(usize, String)> = self
                                .workspace
                                .notebooks
                                .iter()
                                .enumerate()
                                .map(|(i, n)| (i, n.name.clone()))
                                .collect();
                            for (idx, name) in names {
                                if ui.selectable_label(idx == self.selected_nb, name).clicked() {
                                    self.selected_nb = idx;
                                    self.selected_sec = 0;
                                    self.selected_page = 0;
                                }
                            }
                            ui.separator();
                            if ui.button("+ New Notebook...").clicked() {
                                self.new_notebook_open = true;
                                self.new_notebook_name.clear();
                            }
                        });

                    ui.add_space(8.0);
                    let transfer_btn = egui::Button::new(
                        RichText::new("⇄ OneNote Transfer").color(Color32::WHITE).strong(),
                    )
                    .fill(ONENOTE_PURPLE_DARK)
                    .corner_radius(CornerRadius::same(6));
                    if ui.add(transfer_btn).clicked() {
                        self.transfer_open = true;
                        self.transfer_error = None;
                    }

                    ui.add_space(6.0);
                    let export_btn = egui::Button::new(RichText::new("Export MD").color(Color32::WHITE))
                        .fill(Color32::from_rgba_unmultiplied(255, 255, 255, 36))
                        .corner_radius(CornerRadius::same(6));
                    if ui.add(export_btn).clicked() {
                        if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                            match storage::export_workspace_markdown(&self.workspace, &dir) {
                                Ok(n) => self.set_status(format!("Exported {n} page(s) to Markdown")),
                                Err(e) => self.set_status(format!("Export failed: {e}")),
                            }
                        }
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let tb_label = if self.show_touchbar_preview {
                            "Touch Bar Strip ✓"
                        } else {
                            "Touch Bar Strip"
                        };
                        let tb_btn = egui::Button::new(RichText::new(tb_label).color(Color32::WHITE).size(12.0))
                            .fill(Color32::from_rgba_unmultiplied(255, 255, 255, 32))
                            .corner_radius(CornerRadius::same(6));
                        if ui.add(tb_btn).clicked() {
                            self.show_touchbar_preview = !self.show_touchbar_preview;
                        }

                        let search_resp = ui.add(
                            egui::TextEdit::singleline(&mut self.search_query)
                                .hint_text("Search notes (⌘F)")
                                .desired_width(185.0),
                        );
                        if self.focus_search {
                            search_resp.request_focus();
                            self.focus_search = false;
                        }
                        if self.dirty {
                            ui.label(RichText::new("● Unsaved").color(Color32::from_rgb(255, 224, 130)).size(12.0));
                        } else if let Some(ref until) = self.status_until {
                            if Instant::now() < *until {
                                ui.label(RichText::new(&self.status_message).color(Color32::from_rgb(233, 213, 255)).size(12.0));
                            }
                        }
                    });
                });
            });
    }

    fn render_touchbar_strip(&mut self, ctx: &egui::Context) {
        if !self.show_touchbar_preview {
            return;
        }
        egui::TopBottomPanel::bottom("touchbar_preview")
            .exact_height(40.0)
            .frame(egui::Frame::NONE.fill(Color32::from_rgb(20, 20, 24)).inner_margin(egui::Margin::symmetric(12, 5)))
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    let badge = if self.touchbar_attached {
                        "TOUCH BAR · LIVE"
                    } else {
                        "TOUCH BAR · PREVIEW"
                    };
                    ui.label(RichText::new(badge).color(Color32::from_rgb(161, 161, 170)).size(10.0).strong());
                    ui.separator();

                    let items: &[(&str, TouchBarAction, Option<Color32>)] = &[
                        ("+ Page", TouchBarAction::NewPage, Some(ONENOTE_PURPLE)),
                        ("+ Sec", TouchBarAction::NewSection, None),
                        ("Text", TouchBarAction::ToolText, (self.active_tool == ActiveTool::Text).then_some(ONENOTE_PURPLE)),
                        ("H1", TouchBarAction::ToolHeading, (self.active_tool == ActiveTool::Heading).then_some(ONENOTE_PURPLE)),
                        ("Todo", TouchBarAction::ToolTodo, (self.active_tool == ActiveTool::Todo).then_some(ONENOTE_PURPLE)),
                        ("Ink", TouchBarAction::ToolInk, (self.active_tool == ActiveTool::Ink).then_some(ONENOTE_PURPLE)),
                        ("Hilite", TouchBarAction::ToolHighlighter, (self.active_tool == ActiveTool::Highlighter).then_some(ONENOTE_PURPLE)),
                    ];
                    for (label, act, fill) in items {
                        let btn = egui::Button::new(RichText::new(*label).color(Color32::WHITE).size(12.0))
                            .fill(fill.unwrap_or(Color32::from_rgb(54, 54, 62)))
                            .corner_radius(CornerRadius::same(6));
                        if ui.add(btn).clicked() {
                            self.apply_touchbar_action(*act);
                        }
                    }

                    ui.separator();
                    let colors = &[
                        (TouchBarAction::ColorPurple, "#7719AA"),
                        (TouchBarAction::ColorBlue, "#2563EB"),
                        (TouchBarAction::ColorGreen, "#16A34A"),
                        (TouchBarAction::ColorAmber, "#D97706"),
                        (TouchBarAction::ColorRed, "#DC2626"),
                    ];
                    for (act, hex) in colors {
                        let c = parse_hex_color(hex);
                        let selected = self.active_color_hex.eq_ignore_ascii_case(hex);
                        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::click());
                        ui.painter().circle_filled(rect.center(), if selected { 9.0 } else { 7.0 }, c);
                        if selected {
                            ui.painter().circle_stroke(rect.center(), 10.0, Stroke::new(1.5_f32, Color32::WHITE));
                        }
                        if resp.clicked() {
                            self.apply_touchbar_action(*act);
                        }
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        for (label, act, fill) in [
                            ("Save", TouchBarAction::Save, Color32::from_rgb(54, 54, 62)),
                            ("Import", TouchBarAction::OpenTransfer, Color32::from_rgb(67, 56, 202)),
                            ("Find", TouchBarAction::Search, Color32::from_rgb(54, 54, 62)),
                        ] {
                            let btn = egui::Button::new(RichText::new(label).color(Color32::WHITE).size(12.0))
                                .fill(fill)
                                .corner_radius(CornerRadius::same(6));
                            if ui.add(btn).clicked() {
                                self.apply_touchbar_action(act);
                            }
                        }
                    });
                });
            });
    }

    fn render_sections_rail(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("sections_rail")
            .resizable(true)
            .default_width(180.0)
            .width_range(140.0..=260.0)
            .frame(egui::Frame::NONE.fill(BG_RAIL).inner_margin(egui::Margin::same(8)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("SECTIONS").size(11.0).strong().color(Color32::from_gray(110)));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.small_button("+").on_hover_text("New Section (⌘⇧N)").clicked() {
                            self.new_section_open = true;
                            self.new_section_name.clear();
                        }
                    });
                });
                ui.add_space(6.0);

                let sec_info: Vec<(usize, String, String, usize)> = self.workspace.notebooks
                    [self.selected_nb]
                    .sections
                    .iter()
                    .enumerate()
                    .map(|(i, s)| (i, s.name.clone(), s.color.clone(), s.pages.len()))
                    .collect();

                let mut delete_idx: Option<usize> = None;
                ScrollArea::vertical().id_salt("sec_scroll").show(ui, |ui| {
                    for (idx, name, color_hex, count) in &sec_info {
                        let selected = *idx == self.selected_sec;
                        let accent = parse_hex_color(color_hex);
                        let bg = if selected { Color32::WHITE } else { Color32::TRANSPARENT };
                        let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 34.0), Sense::click());
                        ui.painter().rect_filled(rect, CornerRadius::same(5), bg);
                        if selected {
                            ui.painter().rect_stroke(
                                rect,
                                CornerRadius::same(5),
                                Stroke::new(1.0_f32, BORDER_SUBTLE),
                                StrokeKind::Inside,
                            );
                        }
                        // Colored OneNote section tab bar on left
                        let bar = Rect::from_min_size(rect.min, Vec2::new(6.0, rect.height()));
                        ui.painter().rect_filled(bar, CornerRadius::same(3), accent);
                        ui.painter().text(
                            rect.min + Vec2::new(14.0, rect.height() * 0.5),
                            Align2::LEFT_CENTER,
                            name,
                            FontId::proportional(13.0),
                            if selected { Color32::from_gray(25) } else { Color32::from_gray(65) },
                        );
                        ui.painter().text(
                            Pos2::new(rect.max.x - 10.0, rect.center().y),
                            Align2::RIGHT_CENTER,
                            format!("{count}"),
                            FontId::proportional(11.0),
                            Color32::from_gray(140),
                        );
                        if resp.clicked() {
                            self.selected_sec = *idx;
                            self.selected_page = 0;
                        }
                        resp.context_menu(|ui| {
                            if ui.button("Delete Section").clicked() && sec_info.len() > 1 {
                                delete_idx = Some(*idx);
                                ui.close_menu();
                            }
                        });
                        ui.add_space(3.0);
                    }
                });

                if let Some(idx) = delete_idx {
                    self.workspace.notebooks[self.selected_nb].sections.remove(idx);
                    self.clamp_indices();
                    self.dirty = true;
                }
            });
    }

    fn render_pages_rail(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("pages_rail")
            .resizable(true)
            .default_width(220.0)
            .width_range(170.0..=320.0)
            .frame(egui::Frame::NONE.fill(BG_PAGES).inner_margin(egui::Margin::same(8)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("PAGES").size(11.0).strong().color(Color32::from_gray(110)));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("+ Page").on_hover_text("New Page (⌘N)").clicked() {
                            self.add_page();
                        }
                    });
                });
                ui.add_space(6.0);

                let q = self.search_query.trim().to_lowercase();
                let pages_meta: Vec<(usize, String, String, bool, Option<String>)> = self
                    .workspace
                    .notebooks[self.selected_nb]
                    .sections[self.selected_sec]
                    .pages
                    .iter()
                    .enumerate()
                    .filter(|(_, p)| p.matches_query(&q))
                    .map(|(i, p)| {
                        (
                            i,
                            p.title.clone(),
                            p.snippet(),
                            p.pinned,
                            p.source.as_ref().map(|s| s.format.clone()),
                        )
                    })
                    .collect();

                let mut delete_idx: Option<usize> = None;
                let mut toggle_pin: Option<usize> = None;
                let total_pages = self.workspace.notebooks[self.selected_nb].sections[self.selected_sec]
                    .pages
                    .len();

                ScrollArea::vertical().id_salt("pages_scroll").show(ui, |ui| {
                    for (idx, title, snippet, pinned, source_fmt) in &pages_meta {
                        let selected = *idx == self.selected_page;
                        let bg = if selected {
                            Color32::from_rgb(241, 232, 249)
                        } else {
                            Color32::TRANSPARENT
                        };
                        let frame = egui::Frame::NONE
                            .fill(bg)
                            .corner_radius(CornerRadius::same(6))
                            .stroke(if selected {
                                Stroke::new(1.0_f32, Color32::from_rgb(203, 166, 230))
                            } else {
                                Stroke::NONE
                            })
                            .inner_margin(egui::Margin::symmetric(10, 7));

                        let resp = frame
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    let prefix = if *pinned { "★ " } else { "" };
                                    ui.label(
                                        RichText::new(format!("{prefix}{title}"))
                                            .size(13.0)
                                            .strong()
                                            .color(Color32::from_gray(28)),
                                    );
                                });
                                ui.label(
                                    RichText::new(snippet)
                                        .size(11.0)
                                        .color(Color32::from_gray(115)),
                                );
                                if let Some(fmt) = source_fmt {
                                    ui.label(
                                        RichText::new(fmt)
                                            .size(10.0)
                                            .color(Color32::from_rgb(119, 25, 170)),
                                    );
                                }
                            })
                            .response
                            .interact(Sense::click());

                        if resp.clicked() {
                            self.selected_page = *idx;
                        }
                        resp.context_menu(|ui| {
                            if ui.button(if *pinned { "Unpin Page" } else { "Pin Page" }).clicked() {
                                toggle_pin = Some(*idx);
                                ui.close_menu();
                            }
                            if ui.button("Delete Page").clicked() && total_pages > 1 {
                                delete_idx = Some(*idx);
                                ui.close_menu();
                            }
                        });
                        ui.add_space(4.0);
                    }
                    if pages_meta.is_empty() {
                        ui.label(RichText::new("No matching pages").italics().color(Color32::from_gray(140)));
                    }
                });

                if let Some(idx) = toggle_pin {
                    let p = &mut self.workspace.notebooks[self.selected_nb].sections
                        [self.selected_sec]
                        .pages[idx];
                    p.pinned = !p.pinned;
                    self.dirty = true;
                }
                if let Some(idx) = delete_idx {
                    self.workspace.notebooks[self.selected_nb].sections[self.selected_sec]
                        .pages
                        .remove(idx);
                    self.clamp_indices();
                    self.dirty = true;
                }
            });
    }

    fn render_canvas_toolbar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            let add_btns = [
                ("+ Text", "text"),
                ("+ Heading", "heading"),
                ("+ To-Do", "todo"),
                ("+ Bullets", "bullets"),
                ("+ Code", "code"),
                ("+ Table", "table"),
                ("+ Callout", "callout"),
            ];
            for (label, kind) in add_btns {
                if ui.small_button(label).clicked() {
                    self.active_tool = ActiveTool::Text;
                    self.add_block_kind(kind);
                }
            }
            ui.separator();
            let ink_sel = self.active_tool == ActiveTool::Ink;
            if ui.selectable_label(ink_sel, "✎ Ink").clicked() {
                self.active_tool = if ink_sel { ActiveTool::Select } else { ActiveTool::Ink };
                touchbar::set_active_tool(if ink_sel {
                    TouchBarAction::ToolText
                } else {
                    TouchBarAction::ToolInk
                });
            }
            let hi_sel = self.active_tool == ActiveTool::Highlighter;
            if ui.selectable_label(hi_sel, "▬ Highlighter").clicked() {
                self.active_tool = if hi_sel { ActiveTool::Select } else { ActiveTool::Highlighter };
                touchbar::set_active_tool(if hi_sel {
                    TouchBarAction::ToolText
                } else {
                    TouchBarAction::ToolHighlighter
                });
            }
            if matches!(self.active_tool, ActiveTool::Ink | ActiveTool::Highlighter) {
                ui.add(egui::Slider::new(&mut self.ink_width, 1.0..=14.0).text("Size"));
                if ui.small_button("Undo Ink").clicked() {
                    let p = self.current_page_mut();
                    p.ink_strokes.pop();
                    self.dirty = true;
                }
                if ui.small_button("Clear Ink").clicked() {
                    let p = self.current_page_mut();
                    p.ink_strokes.clear();
                    self.dirty = true;
                }
            }
            ui.separator();
            let bg = self.current_page_mut().background.clone();
            egui::ComboBox::from_id_salt("bg_combo")
                .selected_text(format!("Paper: {bg:?}"))
                .width(110.0)
                .show_ui(ui, |ui| {
                    for opt in [
                        PageBackground::Blank,
                        PageBackground::Ruled,
                        PageBackground::Grid,
                        PageBackground::Dots,
                    ] {
                        if ui.selectable_label(bg == opt, format!("{opt:?}")).clicked() {
                            self.current_page_mut().background = opt;
                            self.dirty = true;
                        }
                    }
                });
        });
    }

    fn render_canvas(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(BG_CANVAS))
            .show(ctx, |ui| {
                // Toolbar
                egui::Frame::NONE
                    .fill(Color32::from_rgb(249, 248, 251))
                    .inner_margin(egui::Margin::symmetric(14, 7))
                    .show(ui, |ui| {
                        self.render_canvas_toolbar(ui);
                    });
                ui.separator();

                // Page header (Title + timestamp + tags)
                let (title_changed, meta_line, source_note) = {
                    let page = self.current_page_mut();
                    let mut changed = false;
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        ui.add_space(28.0);
                        let resp = ui.add(
                            egui::TextEdit::singleline(&mut page.title)
                                .font(FontId::proportional(24.0))
                                .frame(false)
                                .desired_width(600.0)
                                .hint_text("Page title..."),
                        );
                        if resp.changed() {
                            changed = true;
                            page.updated_at = Utc::now();
                        }
                    });
                    let meta = format!(
                        "Updated {} · {} block(s) · {} stroke(s)",
                        page.updated_at.format("%Y-%m-%d %H:%M"),
                        page.blocks.len(),
                        page.ink_strokes.len()
                    );
                    let src = page
                        .source
                        .as_ref()
                        .map(|s| format!("Imported from {} ({})", s.format, s.origin));
                    (changed, meta, src)
                };
                if title_changed {
                    self.dirty = true;
                }
                ui.horizontal(|ui| {
                    ui.add_space(28.0);
                    ui.label(RichText::new(meta_line).size(11.0).color(Color32::from_gray(135)));
                    if let Some(src) = source_note {
                        ui.label(RichText::new("·").color(Color32::from_gray(170)));
                        ui.label(RichText::new(src).size(11.0).color(ONENOTE_PURPLE));
                    }
                });
                ui.add_space(8.0);
                ui.separator();

                // Freeform Canvas with paper background + draggable blocks + ink
                let ink_mode = matches!(self.active_tool, ActiveTool::Ink | ActiveTool::Highlighter);
                let is_highlighter = self.active_tool == ActiveTool::Highlighter;
                let active_color = self.active_color_hex.clone();
                let ink_width = self.ink_width;

                ScrollArea::both().id_salt("canvas_scroll").show(ui, |ui| {
                    let canvas_size = Vec2::new(
                        ui.available_width().max(960.0),
                        self.current_page_mut()
                            .next_block_y()
                            .max(ui.available_height())
                            .max(760.0)
                            + 160.0,
                    );
                    let (canvas_rect, canvas_resp) = ui.allocate_exact_size(
                        canvas_size,
                        if ink_mode { Sense::drag() } else { Sense::hover() },
                    );

                    // Draw paper pattern
                    let bg_mode = self.current_page_mut().background.clone();
                    draw_paper_background(ui.painter(), canvas_rect, &bg_mode);

                    // Render freeform blocks
                    let mut dirty = false;
                    let mut delete_block_id: Option<Uuid> = None;
                    let (nb_i, sec_i, page_i) = (self.selected_nb, self.selected_sec, self.selected_page);
                    let page = &mut self.workspace.notebooks[nb_i].sections[sec_i].pages[page_i];
                    let active_stroke_ref = &mut self.current_stroke;
                    let origin = canvas_rect.min;

                    for block in &mut page.blocks {
                        let block_pos = Pos2::new(origin.x + block.x, origin.y + block.y);
                        let block_id = Id::new(("block_area", block.id));
                        let rect = Rect::from_min_size(block_pos, Vec2::new(block.width, block.estimated_height()));

                        ui.allocate_new_ui(egui::UiBuilder::new().id_salt(block_id).max_rect(rect), |ui| {
                            egui::Frame::NONE
                                .fill(Color32::from_rgba_unmultiplied(255, 255, 255, 232))
                                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(230, 226, 236)))
                                .corner_radius(CornerRadius::same(6))
                                .inner_margin(egui::Margin::same(8))
                                .show(ui, |ui| {
                                    ui.set_width((block.width - 16.0).max(120.0));
                                    // Drag handle row
                                    ui.horizontal(|ui| {
                                        let handle = ui.add(
                                            egui::Label::new(
                                                RichText::new("⋮⋮").color(Color32::from_gray(165)).size(12.0),
                                            )
                                            .sense(Sense::drag()),
                                        );
                                        if handle.dragged() {
                                            let delta = handle.drag_delta();
                                            block.x = (block.x + delta.x).max(8.0);
                                            block.y = (block.y + delta.y).max(8.0);
                                            dirty = true;
                                        }
                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            if ui.small_button("×").on_hover_text("Remove block").clicked() {
                                                delete_block_id = Some(block.id);
                                            }
                                        });
                                    });

                                    // Block body
                                    match &mut block.kind {
                                        BlockKind::Text { text, style, .. } => {
                                            let font = match style {
                                                TextStyle::Heading1 => FontId::proportional(21.0),
                                                TextStyle::Heading2 => FontId::proportional(17.0),
                                                TextStyle::Heading3 => FontId::proportional(15.0),
                                                TextStyle::Code => FontId::monospace(12.5),
                                                _ => FontId::proportional(13.5),
                                            };
                                            let resp = ui.add(
                                                egui::TextEdit::multiline(text)
                                                    .font(font)
                                                    .frame(false)
                                                    .desired_width(f32::INFINITY)
                                                    .desired_rows(1)
                                                    .hint_text("Type your note..."),
                                            );
                                            if resp.changed() {
                                                dirty = true;
                                            }
                                        }
                                        BlockKind::Todo { items } => {
                                            let mut remove_i = None;
                                            for (i, item) in items.iter_mut().enumerate() {
                                                ui.horizontal(|ui| {
                                                    if ui.checkbox(&mut item.done, "").changed() {
                                                        dirty = true;
                                                    }
                                                    if ui
                                                        .add(
                                                            egui::TextEdit::singleline(&mut item.text)
                                                                .frame(false)
                                                                .desired_width(ui.available_width() - 28.0),
                                                        )
                                                        .changed()
                                                    {
                                                        dirty = true;
                                                    }
                                                    if ui.small_button("−").clicked() {
                                                        remove_i = Some(i);
                                                    }
                                                });
                                            }
                                            if let Some(i) = remove_i {
                                                items.remove(i);
                                                dirty = true;
                                            }
                                            if ui.small_button("+ Add item").clicked() {
                                                items.push(TodoItem::new("", false));
                                                dirty = true;
                                            }
                                        }
                                        BlockKind::BulletList { items } => {
                                            let mut remove_i = None;
                                            for (i, item) in items.iter_mut().enumerate() {
                                                ui.horizontal(|ui| {
                                                    ui.label("•");
                                                    if ui
                                                        .add(
                                                            egui::TextEdit::singleline(item)
                                                                .frame(false)
                                                                .desired_width(ui.available_width() - 28.0),
                                                        )
                                                        .changed()
                                                    {
                                                        dirty = true;
                                                    }
                                                    if ui.small_button("−").clicked() {
                                                        remove_i = Some(i);
                                                    }
                                                });
                                            }
                                            if let Some(i) = remove_i {
                                                items.remove(i);
                                                dirty = true;
                                            }
                                            if ui.small_button("+ Add bullet").clicked() {
                                                items.push(String::new());
                                                dirty = true;
                                            }
                                        }
                                        BlockKind::Table { headers, rows } => {
                                            egui::Grid::new(("tbl", block.id)).striped(true).show(ui, |ui| {
                                                for h in headers.iter_mut() {
                                                    if ui
                                                        .add(
                                                            egui::TextEdit::singleline(h)
                                                                .font(FontId::proportional(12.5))
                                                                .desired_width(110.0),
                                                        )
                                                        .changed()
                                                    {
                                                        dirty = true;
                                                    }
                                                }
                                                ui.end_row();
                                                for row in rows.iter_mut() {
                                                    for cell in row.iter_mut() {
                                                        if ui
                                                            .add(
                                                                egui::TextEdit::singleline(cell)
                                                                    .desired_width(110.0),
                                                            )
                                                            .changed()
                                                        {
                                                            dirty = true;
                                                        }
                                                    }
                                                    ui.end_row();
                                                }
                                            });
                                            if ui.small_button("+ Row").clicked() {
                                                rows.push(vec![String::new(); headers.len().max(2)]);
                                                dirty = true;
                                            }
                                        }
                                        BlockKind::Callout { label, text, accent } => {
                                            let accent_c = parse_hex_color(accent);
                                            ui.label(RichText::new(label.as_str()).size(11.0).strong().color(accent_c));
                                            if ui
                                                .add(
                                                    egui::TextEdit::multiline(text)
                                                        .frame(false)
                                                        .desired_width(f32::INFINITY)
                                                        .desired_rows(2),
                                                )
                                                .changed()
                                            {
                                                dirty = true;
                                            }
                                        }
                                    }
                                });
                        });
                    }

                    if let Some(id) = delete_block_id {
                        page.blocks.retain(|b| b.id != id);
                        dirty = true;
                    }

                    // Render existing ink strokes on top
                    let painter = ui.painter();
                    for stroke in &page.ink_strokes {
                        draw_ink_stroke(painter, origin, stroke);
                    }
                    if let Some(ref active) = *active_stroke_ref {
                        draw_ink_stroke(painter, origin, active);
                    }

                    // Handle ink drawing gestures
                    if ink_mode {
                        if let Some(pos) = canvas_resp.interact_pointer_pos() {
                            let local = [pos.x - origin.x, pos.y - origin.y];
                            if canvas_resp.drag_started() {
                                *active_stroke_ref = Some(InkStroke {
                                    id: Uuid::new_v4(),
                                    color: active_color.clone(),
                                    width: if is_highlighter { ink_width * 4.5 } else { ink_width },
                                    highlighter: is_highlighter,
                                    points: vec![local],
                                });
                            } else if canvas_resp.dragged() {
                                if let Some(ref mut s) = *active_stroke_ref {
                                    s.points.push(local);
                                }
                            }
                        }
                        if canvas_resp.drag_stopped() {
                            if let Some(s) = active_stroke_ref.take() {
                                if s.points.len() >= 2 {
                                    page.ink_strokes.push(s);
                                    dirty = true;
                                }
                            }
                        }
                    }

                    if dirty {
                        page.updated_at = Utc::now();
                        self.dirty = true;
                    }
                });
            });
    }

    fn render_dialogs(&mut self, ctx: &egui::Context) {
        if self.new_notebook_open {
            egui::Window::new("New Notebook")
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.label("Notebook name:");
                    ui.text_edit_singleline(&mut self.new_notebook_name);
                    ui.horizontal(|ui| {
                        if ui.button("Create").clicked() {
                            let name = self.new_notebook_name.clone();
                            self.add_notebook(&name);
                            self.new_notebook_open = false;
                        }
                        if ui.button("Cancel").clicked() {
                            self.new_notebook_open = false;
                        }
                    });
                });
        }

        if self.new_section_open {
            egui::Window::new("New Section")
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.label("Section name:");
                    ui.text_edit_singleline(&mut self.new_section_name);
                    ui.horizontal(|ui| {
                        if ui.button("Create").clicked() {
                            let name = self.new_section_name.clone();
                            self.add_section(&name);
                            self.new_section_open = false;
                        }
                        if ui.button("Cancel").clicked() {
                            self.new_section_open = false;
                        }
                    });
                });
        }

        if self.transfer_open {
            let mut open = self.transfer_open;
            egui::Window::new("OneNote → RustNote Transfer Tool")
                .open(&mut open)
                .default_width(600.0)
                .resizable(true)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut self.transfer_tab, TransferTab::Files, "Files & Folders");
                        ui.selectable_value(&mut self.transfer_tab, TransferTab::Graph, "Microsoft Graph (Cloud)");
                        ui.selectable_value(&mut self.transfer_tab, TransferTab::Demo, "Quick Demo Import");
                    });
                    ui.separator();

                    match self.transfer_tab {
                        TransferTab::Files => {
                            ui.label("Import OneNote exports: .one, .html/.htm, .mht/.mhtml, .docx, .md, .txt, .zip, or an entire folder.");
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.transfer_path_input)
                                        .hint_text("/path/to/OneNote export...")
                                        .desired_width(360.0),
                                );
                                if ui.button("Browse File...").clicked() {
                                    if let Some(p) = rfd::FileDialog::new().pick_file() {
                                        self.transfer_path_input = p.display().to_string();
                                    }
                                }
                                if ui.button("Browse Folder...").clicked() {
                                    if let Some(p) = rfd::FileDialog::new().pick_folder() {
                                        self.transfer_path_input = p.display().to_string();
                                    }
                                }
                            });
                            ui.horizontal(|ui| {
                                ui.label("Target Notebook name (optional):");
                                ui.text_edit_singleline(&mut self.transfer_notebook_name);
                            });
                            ui.add_space(6.0);
                            if ui.button(RichText::new("⇄ Transfer to RustNote").strong()).clicked() {
                                let p = PathBuf::from(self.transfer_path_input.trim());
                                let name_opt = if self.transfer_notebook_name.trim().is_empty() {
                                    None
                                } else {
                                    Some(self.transfer_notebook_name.as_str())
                                };
                                match transfer::import_path(&p, name_opt) {
                                    Ok((nb, report)) => {
                                        self.workspace.notebooks.push(nb);
                                        self.selected_nb = self.workspace.notebooks.len() - 1;
                                        self.selected_sec = 0;
                                        self.selected_page = 0;
                                        self.dirty = true;
                                        self.set_status(report.summary());
                                        self.transfer_report = Some(report);
                                        self.transfer_error = None;
                                    }
                                    Err(e) => {
                                        self.transfer_error = Some(e.to_string());
                                        self.transfer_report = None;
                                    }
                                }
                            }
                        }
                        TransferTab::Graph => {
                            ui.label("Connect directly to Microsoft OneNote via Graph API using an OAuth Bearer token (never saved to disk).");
                            ui.add_space(6.0);
                            ui.add(
                                egui::TextEdit::singleline(&mut self.graph_token)
                                    .password(true)
                                    .hint_text("Paste Microsoft Graph Bearer token...")
                                    .desired_width(480.0),
                            );
                            if ui.button("Load Cloud Notebooks").clicked() {
                                match transfer::graph_list_notebooks(&self.graph_token) {
                                    Ok(list) => {
                                        self.graph_status = format!("Found {} notebook(s).", list.len());
                                        self.graph_notebooks = list;
                                        self.transfer_error = None;
                                    }
                                    Err(e) => {
                                        self.transfer_error = Some(e);
                                    }
                                }
                            }
                            if !self.graph_status.is_empty() {
                                ui.label(&self.graph_status);
                            }
                            let mut chosen: Option<GraphNotebook> = None;
                            for nb in &self.graph_notebooks {
                                ui.horizontal(|ui| {
                                    ui.label(&nb.display_name);
                                    if ui.button("Import").clicked() {
                                        chosen = Some(nb.clone());
                                    }
                                });
                            }
                            if let Some(nb_meta) = chosen {
                                match transfer::graph_import_notebook(&self.graph_token, &nb_meta) {
                                    Ok((nb, report)) => {
                                        self.workspace.notebooks.push(nb);
                                        self.selected_nb = self.workspace.notebooks.len() - 1;
                                        self.selected_sec = 0;
                                        self.selected_page = 0;
                                        self.dirty = true;
                                        self.transfer_report = Some(report);
                                        self.transfer_error = None;
                                    }
                                    Err(e) => {
                                        self.transfer_error = Some(e);
                                    }
                                }
                            }
                        }
                        TransferTab::Demo => {
                            ui.label("Generate a realistic sample OneNote HTML export in memory and transfer it into a new RustNote notebook to preview the conversion.");
                            ui.add_space(6.0);
                            if ui.button(RichText::new("Run Sample OneNote Transfer").strong()).clicked() {
                                let (nb, report) = transfer::import_demo_sample();
                                self.workspace.notebooks.push(nb);
                                self.selected_nb = self.workspace.notebooks.len() - 1;
                                self.selected_sec = 0;
                                self.selected_page = 0;
                                self.dirty = true;
                                self.set_status(report.summary());
                                self.transfer_report = Some(report);
                                self.transfer_error = None;
                            }
                        }
                    }

                    if let Some(ref err) = self.transfer_error {
                        ui.add_space(8.0);
                        ui.colored_label(Color32::from_rgb(200, 35, 35), format!("Error: {err}"));
                    }
                    if let Some(ref report) = self.transfer_report {
                        ui.add_space(8.0);
                        ui.separator();
                        ui.colored_label(Color32::from_rgb(22, 130, 62), report.summary());
                        if !report.warnings.is_empty() {
                            ui.collapsing(format!("Warnings ({})", report.warnings.len()), |ui| {
                                for w in &report.warnings {
                                    ui.label(RichText::new(format!("• {w}")).size(11.5));
                                }
                            });
                        }
                    }
                });
            self.transfer_open = open;
        }
    }
}

impl eframe::App for RustNoteApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if let Some(exit_at) = self.smoke_exit_at {
            if Instant::now() >= exit_at {
                println!("SMOKE_OK touchbar_supported={}", touchbar::is_supported());
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }
            ctx.request_repaint_after(Duration::from_millis(40));
        }

        // Drain native macOS Touch Bar events every frame
        for action in touchbar::drain_actions() {
            self.apply_touchbar_action(action);
        }

        self.handle_shortcuts(ctx);

        // Gentle autosave (debounced every 2 seconds when dirty)
        if self.dirty {
            let should_save = self
                .last_save
                .map(|t| t.elapsed() >= Duration::from_secs(2))
                .unwrap_or(true);
            if should_save {
                self.save_now();
            } else {
                ctx.request_repaint_after(Duration::from_millis(500));
            }
        }

        self.render_header(ctx);
        self.render_touchbar_strip(ctx);
        self.render_sections_rail(ctx);
        self.render_pages_rail(ctx);
        self.render_canvas(ctx);
        self.render_dialogs(ctx);

        // Silence unused field warning if drag handle handles it directly
        let _ = self.dragging_block;
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if self.dirty {
            self.save_now();
        }
    }
}

fn draw_paper_background(painter: &egui::Painter, rect: Rect, bg: &PageBackground) {
    let line_c = Color32::from_rgb(232, 236, 244);
    match bg {
        PageBackground::Blank => {}
        PageBackground::Ruled => {
            let mut y = rect.min.y + 32.0;
            while y < rect.max.y {
                painter.line_segment([Pos2::new(rect.min.x, y), Pos2::new(rect.max.x, y)], Stroke::new(1.0_f32, line_c));
                y += 28.0;
            }
        }
        PageBackground::Grid => {
            let mut y = rect.min.y + 24.0;
            while y < rect.max.y {
                painter.line_segment([Pos2::new(rect.min.x, y), Pos2::new(rect.max.x, y)], Stroke::new(1.0_f32, line_c));
                y += 28.0;
            }
            let mut x = rect.min.x + 24.0;
            while x < rect.max.x {
                painter.line_segment([Pos2::new(x, rect.min.y), Pos2::new(x, rect.max.y)], Stroke::new(1.0_f32, line_c));
                x += 28.0;
            }
        }
        PageBackground::Dots => {
            let dot_c = Color32::from_rgb(208, 212, 224);
            let mut y = rect.min.y + 24.0;
            while y < rect.max.y {
                let mut x = rect.min.x + 24.0;
                while x < rect.max.x {
                    painter.circle_filled(Pos2::new(x, y), 1.4, dot_c);
                    x += 28.0;
                }
                y += 28.0;
            }
        }
    }
}

fn draw_ink_stroke(painter: &egui::Painter, origin: Pos2, stroke: &InkStroke) {
    if stroke.points.len() < 2 {
        return;
    }
    let mut color = parse_hex_color(&stroke.color);
    if stroke.highlighter {
        color = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 95);
    }
    let pts: Vec<Pos2> = stroke
        .points
        .iter()
        .map(|[x, y]| Pos2::new(origin.x + *x, origin.y + *y))
        .collect();
    painter.add(egui::Shape::line(pts, Stroke::new(stroke.width, color)));
}

pub fn parse_hex_color(hex: &str) -> Color32 {
    let clean = hex.trim().trim_start_matches('#');
    if clean.len() == 6 {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&clean[0..2], 16),
            u8::from_str_radix(&clean[2..4], 16),
            u8::from_str_radix(&clean[4..6], 16),
        ) {
            return Color32::from_rgb(r, g, b);
        }
    }
    ONENOTE_PURPLE
}

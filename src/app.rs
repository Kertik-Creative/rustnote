use crate::ui_theme::{self, Icon, Theme};
use chrono::Utc;
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Id, Layout, Pos2, Rect, RichText,
    ScrollArea, Sense, Stroke, StrokeKind, Vec2,
};
use rustnote::crash_report::{self, CrashReport};
use rustnote::model::{
    BlockKind, InkStroke, NoteBlock, Notebook, Page, PageBackground, Section, TextStyle,
    TodoItem, Workspace, SECTION_COLORS,
};
use rustnote::storage;
use rustnote::touchbar::{self, TouchBarAction};
use rustnote::transfer::{self, GraphNotebook, TransferReport};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActiveTool {
    Select,
    Ink,
    Highlighter,
    Eraser,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TransferTab {
    Files,
    Graph,
    Demo,
}

const COLOR_SWATCHES: &[(&str, TouchBarAction)] = &[
    ("#7719AA", TouchBarAction::ColorPurple),
    ("#2563EB", TouchBarAction::ColorBlue),
    ("#16A34A", TouchBarAction::ColorGreen),
    ("#D97706", TouchBarAction::ColorAmber),
    ("#DC2626", TouchBarAction::ColorRed),
];

pub struct RustNoteApp {
    data_dir: PathBuf,
    workspace: Workspace,
    selected_nb: usize,
    selected_sec: usize,
    selected_page: usize,

    dark_mode: bool,
    theme: Theme,
    search_query: String,
    focus_search: bool,
    active_tool: ActiveTool,
    active_color_hex: String,
    ink_width: f32,
    current_stroke: Option<InkStroke>,
    focused_block: Option<Uuid>,

    new_notebook_open: bool,
    new_notebook_name: String,
    new_section_open: bool,
    new_section_name: String,
    rename_section_idx: Option<usize>,
    rename_section_name: String,
    adding_tag: bool,
    new_tag_text: String,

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

    pending_crash: Option<(PathBuf, CrashReport)>,
    smoke_exit_at: Option<Instant>,
}

impl RustNoteApp {
    pub fn new(cc: &eframe::CreationContext<'_>, smoke_exit_ms: Option<u64>) -> Self {
        ui_theme::configure_fonts(&cc.egui_ctx);
        let theme = Theme::light();
        theme.apply(&cc.egui_ctx);

        let data_dir = storage::default_data_dir();
        let workspace = storage::load_workspace(&data_dir);
        let touchbar_attached = touchbar::attach();
        touchbar::set_active_tool(TouchBarAction::ToolText);

        let smoke_exit_at = smoke_exit_ms.map(|ms| Instant::now() + Duration::from_millis(ms));
        let pending_crash = if smoke_exit_ms.is_none() {
            crash_report::latest_unreviewed_report("rustnote")
        } else {
            None
        };

        Self {
            data_dir,
            workspace,
            selected_nb: 0,
            selected_sec: 0,
            selected_page: 0,
            dark_mode: false,
            theme,
            search_query: String::new(),
            focus_search: false,
            active_tool: ActiveTool::Select,
            active_color_hex: "#7719AA".to_string(),
            ink_width: 2.6,
            current_stroke: None,
            focused_block: None,
            new_notebook_open: false,
            new_notebook_name: String::new(),
            new_section_open: false,
            new_section_name: String::new(),
            rename_section_idx: None,
            rename_section_name: String::new(),
            adding_tag: false,
            new_tag_text: String::new(),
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
                "Touch Bar ready".to_string()
            } else {
                "Saved".to_string()
            },
            status_until: Some(Instant::now() + Duration::from_secs(4)),
            pending_crash,
            smoke_exit_at,
        }
    }

    fn toggle_theme(&mut self, ctx: &egui::Context) {
        self.dark_mode = !self.dark_mode;
        self.theme = Theme::for_mode(self.dark_mode);
        self.theme.apply(ctx);
    }

    fn set_status(&mut self, msg: impl Into<String>) {
        self.status_message = msg.into();
        self.status_until = Some(Instant::now() + Duration::from_secs(4));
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
        self.focused_block = sec.pages[0].blocks.first().map(|b| b.id);
        self.dirty = true;
        self.set_status("New page created");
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
        self.set_status("New section created");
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
        self.set_status("New notebook created");
    }

    fn add_block_kind(&mut self, kind: &str) {
        let accent = self.active_color_hex.clone();
        let page = self.current_page_mut();
        let y = page.next_block_y();
        let block = match kind {
            "heading" => NoteBlock::heading(36.0, y, 640.0, "New Heading", TextStyle::Heading2),
            "todo" => NoteBlock::todo(36.0, y, 420.0, vec![TodoItem::new("New task", false)]),
            "bullets" => NoteBlock::bullets(36.0, y, 460.0, vec!["Bullet point".to_string()]),
            "code" => NoteBlock::text(36.0, y, 580.0, "// code snippet", TextStyle::Code),
            "quote" => NoteBlock::text(36.0, y, 560.0, "Write a quote...", TextStyle::Quote),
            "table" => NoteBlock::table(
                36.0,
                y,
                560.0,
                vec!["Column 1".to_string(), "Column 2".to_string()],
                vec![vec!["Value".to_string(), "Value".to_string()]],
            ),
            "callout" => NoteBlock::callout(36.0, y, 560.0, "NOTE", "Important callout...", accent),
            _ => NoteBlock::text(36.0, y, 640.0, "", TextStyle::Body),
        };
        let new_id = block.id;
        page.blocks.push(block);
        page.updated_at = Utc::now();
        self.focused_block = Some(new_id);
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
                self.active_tool = ActiveTool::Select;
                touchbar::set_active_tool(action);
                self.add_block_kind("text");
            }
            TouchBarAction::ToolHeading => {
                self.active_tool = ActiveTool::Select;
                touchbar::set_active_tool(action);
                self.add_block_kind("heading");
            }
            TouchBarAction::ToolTodo => {
                self.active_tool = ActiveTool::Select;
                touchbar::set_active_tool(action);
                self.add_block_kind("todo");
            }
            TouchBarAction::ToolInk => {
                self.active_tool = ActiveTool::Ink;
                touchbar::set_active_tool(action);
                self.set_status("Ink active");
            }
            TouchBarAction::ToolHighlighter => {
                self.active_tool = ActiveTool::Highlighter;
                touchbar::set_active_tool(action);
                self.set_status("Highlighter active");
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
                    self.set_status(format!("Color {hex}"));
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
                ActiveTool::Select
            } else {
                touchbar::set_active_tool(TouchBarAction::ToolInk);
                ActiveTool::Ink
            };
        }
    }

    fn render_header(&mut self, ctx: &egui::Context) {
        let t = self.theme;
        egui::TopBottomPanel::top("header_bar")
            .exact_height(52.0)
            .frame(
                egui::Frame::NONE
                    .fill(t.header_bg)
                    .inner_margin(egui::Margin::symmetric(14, 8)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui_theme::paint_app_badge(ui, 28.0);
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new("RustNote")
                            .color(t.header_text)
                            .size(16.0)
                            .strong(),
                    );
                    ui.add_space(10.0);

                    // Custom styled Notebook selector pill (fixes washed-out gray ComboBox!)
                    let nb_id = Id::new("notebook_popup");
                    let current_nb_name = self.workspace.notebooks[self.selected_nb].name.clone();
                    let current_nb_color =
                        parse_hex_color(&self.workspace.notebooks[self.selected_nb].color);
                    let picker_resp = draw_notebook_picker(ui, &current_nb_name, current_nb_color, &t);
                    if picker_resp.clicked() {
                        ui.memory_mut(|m| m.toggle_popup(nb_id));
                    }
                    egui::popup::popup_below_widget(
                        ui,
                        nb_id,
                        &picker_resp,
                        egui::PopupCloseBehavior::CloseOnClick,
                        |ui| {
                            ui.set_min_width(210.0);
                            let names: Vec<(usize, String, String, usize)> = self
                                .workspace
                                .notebooks
                                .iter()
                                .enumerate()
                                .map(|(i, n)| (i, n.name.clone(), n.color.clone(), n.sections.len()))
                                .collect();
                            for (idx, name, col, sec_count) in names {
                                let selected = idx == self.selected_nb;
                                let row = ui.horizontal(|ui| {
                                    let (dot, _) =
                                        ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                                    ui.painter()
                                        .circle_filled(dot.center(), 4.5, parse_hex_color(&col));
                                    let label = ui.selectable_label(
                                        selected,
                                        format!("{name}  ({sec_count})"),
                                    );
                                    label.clicked()
                                });
                                if row.inner {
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
                        },
                    );

                    ui.add_space(6.0);
                    if ui_theme::pill_button(
                        ui,
                        Some(Icon::Transfer),
                        "OneNote Transfer",
                        30.0,
                        Color32::from_rgba_unmultiplied(255, 255, 255, 22),
                        t.header_pill_hover,
                        t.header_text,
                        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 55)),
                        7,
                    )
                    .clicked()
                    {
                        self.transfer_open = true;
                        self.transfer_error = None;
                    }

                    if ui_theme::pill_button(
                        ui,
                        Some(Icon::Export),
                        "Export MD",
                        30.0,
                        t.header_pill,
                        t.header_pill_hover,
                        t.header_text,
                        Stroke::NONE,
                        7,
                    )
                    .clicked()
                    {
                        if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                            match storage::export_workspace_markdown(&self.workspace, &dir) {
                                Ok(n) => self.set_status(format!("Exported {n} page(s)")),
                                Err(e) => self.set_status(format!("Export failed: {e}")),
                            }
                        }
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let tb_fill = if self.show_touchbar_preview {
                            t.header_pill_hover
                        } else {
                            t.header_pill
                        };
                        if ui_theme::pill_button(
                            ui,
                            Some(Icon::TouchBar),
                            "Touch Bar",
                            30.0,
                            tb_fill,
                            Color32::from_rgba_unmultiplied(255, 255, 255, 80),
                            t.header_text,
                            if self.show_touchbar_preview {
                                Stroke::new(
                                    1.0_f32,
                                    Color32::from_rgba_unmultiplied(255, 255, 255, 90),
                                )
                            } else {
                                Stroke::NONE
                            },
                            7,
                        )
                        .on_hover_text("Toggle Touch Bar preview strip")
                        .clicked()
                        {
                            self.show_touchbar_preview = !self.show_touchbar_preview;
                        }

                        let mode_icon = if self.dark_mode { Icon::Sun } else { Icon::Moon };
                        if ui_theme::pill_button(
                            ui,
                            Some(mode_icon),
                            "",
                            30.0,
                            t.header_pill,
                            t.header_pill_hover,
                            t.header_text,
                            Stroke::NONE,
                            7,
                        )
                        .on_hover_text(if self.dark_mode {
                            "Switch to Light Mode"
                        } else {
                            "Switch to Dark Mode"
                        })
                        .clicked()
                        {
                            self.toggle_theme(ctx);
                        }

                        // Rounded pill Search box with drawn magnifier icon
                        let search_frame = egui::Frame::NONE
                            .fill(Color32::from_rgba_unmultiplied(255, 255, 255, 28))
                            .stroke(Stroke::new(
                                1.0_f32,
                                Color32::from_rgba_unmultiplied(255, 255, 255, 50),
                            ))
                            .corner_radius(CornerRadius::same(15))
                            .inner_margin(egui::Margin::symmetric(10, 4));
                        search_frame.show(ui, |ui| {
                            ui.set_height(22.0);
                            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                let (ic_r, _) =
                                    ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                                ui_theme::paint_icon(
                                    ui.painter(),
                                    ic_r.center(),
                                    13.0,
                                    Icon::Search,
                                    t.header_muted,
                                );
                                let resp = ui.add(
                                    egui::TextEdit::singleline(&mut self.search_query)
                                        .hint_text(
                                            RichText::new("Search notes...").color(t.header_muted),
                                        )
                                        .text_color(t.header_text)
                                        .frame(false)
                                        .desired_width(155.0),
                                );
                                if self.focus_search {
                                    resp.request_focus();
                                    self.focus_search = false;
                                }
                                if !self.search_query.is_empty() {
                                    let (clr_r, clr_resp) =
                                        ui.allocate_exact_size(Vec2::splat(16.0), Sense::click());
                                    ui_theme::paint_icon(
                                        ui.painter(),
                                        clr_r.center(),
                                        11.0,
                                        Icon::Close,
                                        t.header_muted,
                                    );
                                    if clr_resp.clicked() {
                                        self.search_query.clear();
                                    }
                                }
                            });
                        });

                        // Compact status pill
                        if self.dirty {
                            ui.label(
                                RichText::new("Saving...")
                                    .color(Color32::from_rgb(255, 228, 150))
                                    .size(11.5),
                            );
                        } else if let Some(ref until) = self.status_until {
                            if Instant::now() < *until {
                                ui.label(
                                    RichText::new(&self.status_message)
                                        .color(t.header_muted)
                                        .size(11.5),
                                );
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
        let t = self.theme;
        egui::TopBottomPanel::bottom("touchbar_preview")
            .exact_height(46.0)
            .frame(
                egui::Frame::NONE
                    .fill(t.tb_bg)
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(38, 38, 46)))
                    .inner_margin(egui::Margin::symmetric(14, 7)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    let dot_color = if self.touchbar_attached {
                        Color32::from_rgb(63, 194, 112)
                    } else {
                        t.tb_muted
                    };
                    let (dr, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                    ui.painter().circle_filled(dr.center(), 3.5, dot_color);
                    let badge = if self.touchbar_attached {
                        "TOUCH BAR"
                    } else {
                        "PREVIEW"
                    };
                    ui.label(RichText::new(badge).color(t.tb_muted).size(10.0).strong());
                    ui.add_space(6.0);

                    let tb_stroke = Stroke::new(1.0_f32, t.tb_border);
                    let active_bg = Color32::from_rgb(0x77, 0x19, 0xAA);
                    let active_hov = Color32::from_rgb(0x8E, 0x26, 0xC6);

                    if ui_theme::pill_button(
                        ui,
                        Some(Icon::Plus),
                        "Page",
                        28.0,
                        active_bg,
                        active_hov,
                        Color32::WHITE,
                        Stroke::NONE,
                        7,
                    )
                    .clicked()
                    {
                        self.apply_touchbar_action(TouchBarAction::NewPage);
                    }
                    if ui_theme::pill_button(
                        ui,
                        Some(Icon::Plus),
                        "Section",
                        28.0,
                        t.tb_key,
                        t.tb_key_hover,
                        t.tb_text,
                        tb_stroke,
                        7,
                    )
                    .clicked()
                    {
                        self.apply_touchbar_action(TouchBarAction::NewSection);
                    }

                    ui.add_space(6.0);
                    for (ic, label, act, is_active) in [
                        (Icon::Text, "Text", TouchBarAction::ToolText, false),
                        (Icon::Heading, "H1", TouchBarAction::ToolHeading, false),
                        (Icon::Todo, "Todo", TouchBarAction::ToolTodo, false),
                        (
                            Icon::Ink,
                            "Ink",
                            TouchBarAction::ToolInk,
                            self.active_tool == ActiveTool::Ink,
                        ),
                        (
                            Icon::Highlighter,
                            "Hilite",
                            TouchBarAction::ToolHighlighter,
                            self.active_tool == ActiveTool::Highlighter,
                        ),
                    ] {
                        let fill = if is_active { active_bg } else { t.tb_key };
                        let hov = if is_active { active_hov } else { t.tb_key_hover };
                        let st = if is_active { Stroke::NONE } else { tb_stroke };
                        if ui_theme::pill_button(
                            ui,
                            Some(ic),
                            label,
                            28.0,
                            fill,
                            hov,
                            t.tb_text,
                            st,
                            7,
                        )
                        .clicked()
                        {
                            self.apply_touchbar_action(act);
                        }
                    }

                    ui.add_space(6.0);
                    for (hex, act) in COLOR_SWATCHES {
                        let c = parse_hex_color(hex);
                        let selected = self.active_color_hex.eq_ignore_ascii_case(hex);
                        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if selected {
                            ui.painter().circle_stroke(
                                rect.center(),
                                9.5,
                                Stroke::new(1.5_f32, Color32::WHITE),
                            );
                        }
                        ui.painter()
                            .circle_filled(rect.center(), if selected { 6.8 } else { 6.2 }, c);
                        if resp.clicked() {
                            self.apply_touchbar_action(*act);
                        }
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui_theme::pill_button(
                            ui,
                            Some(Icon::Save),
                            "Save",
                            28.0,
                            t.tb_key,
                            t.tb_key_hover,
                            t.tb_text,
                            tb_stroke,
                            7,
                        )
                        .clicked()
                        {
                            self.apply_touchbar_action(TouchBarAction::Save);
                        }
                        if ui_theme::pill_button(
                            ui,
                            Some(Icon::Transfer),
                            "Import",
                            28.0,
                            Color32::from_rgb(0x43, 0x38, 0xCA),
                            Color32::from_rgb(0x52, 0x46, 0xE2),
                            Color32::WHITE,
                            Stroke::NONE,
                            7,
                        )
                        .clicked()
                        {
                            self.apply_touchbar_action(TouchBarAction::OpenTransfer);
                        }
                        if ui_theme::pill_button(
                            ui,
                            Some(Icon::Search),
                            "Find",
                            28.0,
                            t.tb_key,
                            t.tb_key_hover,
                            t.tb_text,
                            tb_stroke,
                            7,
                        )
                        .clicked()
                        {
                            self.apply_touchbar_action(TouchBarAction::Search);
                        }
                    });
                });
            });
    }

    fn render_sections_rail(&mut self, ctx: &egui::Context) {
        let t = self.theme;
        egui::SidePanel::left("sections_rail")
            .resizable(true)
            .default_width(196.0)
            .width_range(155.0..=270.0)
            .frame(
                egui::Frame::NONE
                    .fill(t.rail_bg)
                    .stroke(Stroke::new(1.0_f32, t.border))
                    .inner_margin(egui::Margin::same(10)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("SECTIONS")
                            .size(11.0)
                            .strong()
                            .color(t.text_muted),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui_theme::pill_button(
                            ui,
                            Some(Icon::Plus),
                            "",
                            24.0,
                            Color32::TRANSPARENT,
                            t.brand_soft,
                            t.text_secondary,
                            Stroke::NONE,
                            6,
                        )
                        .on_hover_text("New Section (Cmd+Shift+N)")
                        .clicked()
                        {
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
                let mut rename_req: Option<(usize, String)> = None;
                ScrollArea::vertical().id_salt("sec_scroll").show(ui, |ui| {
                    for (idx, name, color_hex, count) in &sec_info {
                        let selected = *idx == self.selected_sec;
                        let accent = parse_hex_color(color_hex);
                        let (rect, resp) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 36.0),
                            Sense::click(),
                        );
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        let bg = if selected {
                            t.card_hover_bg
                        } else if resp.hovered() {
                            t.brand_soft.gamma_multiply(0.55)
                        } else {
                            Color32::TRANSPARENT
                        };
                        ui.painter().rect_filled(rect, CornerRadius::same(7), bg);
                        if selected {
                            ui.painter().rect_stroke(
                                rect,
                                CornerRadius::same(7),
                                Stroke::new(1.0_f32, t.border),
                                StrokeKind::Inside,
                            );
                        }
                        // Crisp OneNote colored vertical bar
                        let bar = Rect::from_min_size(
                            Pos2::new(rect.min.x + 2.0, rect.min.y + 6.0),
                            Vec2::new(4.0, rect.height() - 12.0),
                        );
                        ui.painter().rect_filled(bar, CornerRadius::same(2), accent);

                        ui.painter().text(
                            Pos2::new(rect.min.x + 14.0, rect.center().y),
                            Align2::LEFT_CENTER,
                            name,
                            FontId::proportional(13.0),
                            if selected {
                                t.text_primary
                            } else {
                                t.text_secondary
                            },
                        );

                        // Count pill badge
                        let badge_rect = Rect::from_center_size(
                            Pos2::new(rect.max.x - 16.0, rect.center().y),
                            Vec2::new(22.0, 18.0),
                        );
                        ui.painter().rect_filled(
                            badge_rect,
                            CornerRadius::same(9),
                            if selected { t.brand_soft } else { t.border },
                        );
                        ui.painter().text(
                            badge_rect.center(),
                            Align2::CENTER_CENTER,
                            format!("{count}"),
                            FontId::proportional(10.5),
                            if selected { t.brand } else { t.text_muted },
                        );

                        if resp.clicked() {
                            self.selected_sec = *idx;
                            self.selected_page = 0;
                        }
                        resp.context_menu(|ui| {
                            if ui.button("Rename Section").clicked() {
                                rename_req = Some((*idx, name.clone()));
                                ui.close_menu();
                            }
                            if ui.button("Delete Section").clicked() && sec_info.len() > 1 {
                                delete_idx = Some(*idx);
                                ui.close_menu();
                            }
                        });
                        ui.add_space(3.0);
                    }
                });

                if let Some((idx, nm)) = rename_req {
                    self.rename_section_idx = Some(idx);
                    self.rename_section_name = nm;
                }
                if let Some(idx) = delete_idx {
                    self.workspace.notebooks[self.selected_nb].sections.remove(idx);
                    self.clamp_indices();
                    self.dirty = true;
                }
            });
    }

    fn render_pages_rail(&mut self, ctx: &egui::Context) {
        let t = self.theme;
        egui::SidePanel::left("pages_rail")
            .resizable(true)
            .default_width(240.0)
            .width_range(185.0..=340.0)
            .frame(
                egui::Frame::NONE
                    .fill(t.pages_bg)
                    .stroke(Stroke::new(1.0_f32, t.border))
                    .inner_margin(egui::Margin::same(10)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("PAGES")
                            .size(11.0)
                            .strong()
                            .color(t.text_muted),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui_theme::pill_button(
                            ui,
                            Some(Icon::Plus),
                            "Page",
                            25.0,
                            t.brand,
                            t.brand_dark,
                            Color32::WHITE,
                            Stroke::NONE,
                            6,
                        )
                        .on_hover_text("New Page (Cmd+N)")
                        .clicked()
                        {
                            self.add_page();
                        }
                    });
                });
                ui.add_space(6.0);

                let q = self.search_query.trim().to_lowercase();
                let pages_meta: Vec<(usize, String, String, String, bool, Option<String>)> = self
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
                            p.updated_at.format("%b %d").to_string(),
                            p.pinned,
                            p.source.as_ref().map(|s| s.format.clone()),
                        )
                    })
                    .collect();

                let mut delete_idx: Option<usize> = None;
                let mut toggle_pin: Option<usize> = None;
                let total_pages = self.workspace.notebooks[self.selected_nb].sections
                    [self.selected_sec]
                    .pages
                    .len();

                ScrollArea::vertical().id_salt("pages_scroll").show(ui, |ui| {
                    for (idx, title, snippet, date_str, pinned, source_fmt) in &pages_meta {
                        let selected = *idx == self.selected_page;
                        let bg = if selected {
                            t.brand_soft
                        } else {
                            Color32::TRANSPARENT
                        };
                        let border = if selected {
                            Stroke::new(1.0_f32, t.brand_border)
                        } else {
                            Stroke::NONE
                        };

                        let card = egui::Frame::NONE
                            .fill(bg)
                            .corner_radius(CornerRadius::same(8))
                            .stroke(border)
                            .inner_margin(egui::Margin::symmetric(10, 8));

                        let inner = card.show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                if *pinned {
                                    let (sr, _) =
                                        ui.allocate_exact_size(Vec2::splat(13.0), Sense::hover());
                                    ui_theme::paint_icon(
                                        ui.painter(),
                                        sr.center(),
                                        12.0,
                                        Icon::PinFilled,
                                        t.brand,
                                    );
                                }
                                let display_title = if title.trim().is_empty() {
                                    "Untitled Page"
                                } else {
                                    title.as_str()
                                };
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(display_title)
                                            .size(13.0)
                                            .strong()
                                            .color(t.text_primary),
                                    )
                                    .truncate(),
                                );
                            });
                            ui.add_space(2.0);
                            ui.label(
                                RichText::new(snippet)
                                    .size(11.5)
                                    .color(t.text_secondary),
                            );
                            ui.add_space(3.0);
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(date_str)
                                        .size(10.0)
                                        .color(t.text_muted),
                                );
                                if let Some(fmt) = source_fmt {
                                    egui::Frame::NONE
                                        .fill(t.brand_soft)
                                        .corner_radius(CornerRadius::same(4))
                                        .inner_margin(egui::Margin::symmetric(5, 1))
                                        .show(ui, |ui| {
                                            ui.label(
                                                RichText::new(fmt)
                                                    .size(9.5)
                                                    .color(t.brand),
                                            );
                                        });
                                }
                            });
                        });

                        let resp = inner.response.interact(Sense::click());
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            if !selected {
                                ui.painter().rect_stroke(
                                    inner.response.rect,
                                    CornerRadius::same(8),
                                    Stroke::new(1.0_f32, t.border),
                                    StrokeKind::Inside,
                                );
                            }
                        }
                        if resp.clicked() {
                            self.selected_page = *idx;
                            self.focused_block = None;
                        }
                        resp.context_menu(|ui| {
                            if ui
                                .button(if *pinned { "Unpin Page" } else { "Pin Page" })
                                .clicked()
                            {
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
                        ui.add_space(16.0);
                        ui.vertical_centered(|ui| {
                            ui.label(
                                RichText::new("No matching pages")
                                    .italics()
                                    .color(t.text_muted),
                            );
                        });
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

    fn render_ribbon(&mut self, ui: &mut egui::Ui) {
        let t = self.theme;
        egui::Frame::NONE
            .fill(t.ribbon_bg)
            .stroke(Stroke::new(1.0_f32, t.border))
            .inner_margin(egui::Margin::symmetric(14, 7))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    // Insert block buttons with crisp vector icons
                    let insert_items = [
                        (Icon::Text, "Text", "text"),
                        (Icon::Heading, "Heading", "heading"),
                        (Icon::Todo, "To-Do", "todo"),
                        (Icon::Bullets, "Bullets", "bullets"),
                        (Icon::Code, "Code", "code"),
                        (Icon::Quote, "Quote", "quote"),
                        (Icon::Table, "Table", "table"),
                        (Icon::Callout, "Callout", "callout"),
                    ];
                    for (ic, label, kind) in insert_items {
                        if ui_theme::pill_button(
                            ui,
                            Some(ic),
                            label,
                            27.0,
                            Color32::TRANSPARENT,
                            t.brand_soft,
                            t.text_primary,
                            Stroke::NONE,
                            6,
                        )
                        .clicked()
                        {
                            self.active_tool = ActiveTool::Select;
                            self.add_block_kind(kind);
                        }
                    }

                    ui.separator();

                    // Mode / drawing tool buttons
                    for (ic, label, tool) in [
                        (Icon::Cursor, "Select", ActiveTool::Select),
                        (Icon::Ink, "Ink", ActiveTool::Ink),
                        (Icon::Highlighter, "Hilite", ActiveTool::Highlighter),
                        (Icon::Eraser, "Erase", ActiveTool::Eraser),
                    ] {
                        let active = self.active_tool == tool;
                        let fill = if active { t.brand } else { Color32::TRANSPARENT };
                        let hov = if active { t.brand_dark } else { t.brand_soft };
                        let fg = if active { Color32::WHITE } else { t.text_primary };
                        if ui_theme::pill_button(
                            ui,
                            Some(ic),
                            label,
                            27.0,
                            fill,
                            hov,
                            fg,
                            Stroke::NONE,
                            6,
                        )
                        .clicked()
                        {
                            self.active_tool = tool;
                            match tool {
                                ActiveTool::Ink => touchbar::set_active_tool(TouchBarAction::ToolInk),
                                ActiveTool::Highlighter => {
                                    touchbar::set_active_tool(TouchBarAction::ToolHighlighter)
                                }
                                _ => touchbar::set_active_tool(TouchBarAction::ToolText),
                            }
                        }
                    }

                    if matches!(
                        self.active_tool,
                        ActiveTool::Ink | ActiveTool::Highlighter | ActiveTool::Eraser
                    ) {
                        ui.separator();
                        for (hex, act) in COLOR_SWATCHES {
                            let c = parse_hex_color(hex);
                            let selected = self.active_color_hex.eq_ignore_ascii_case(hex);
                            let (r, resp) =
                                ui.allocate_exact_size(Vec2::splat(20.0), Sense::click());
                            if selected {
                                ui.painter().circle_stroke(
                                    r.center(),
                                    8.5,
                                    Stroke::new(1.5_f32, t.text_primary),
                                );
                            }
                            ui.painter().circle_filled(r.center(), 6.0, c);
                            if resp.clicked() {
                                self.apply_touchbar_action(*act);
                            }
                        }
                        ui.add(egui::Slider::new(&mut self.ink_width, 1.0..=14.0).show_value(false));
                        if ui_theme::pill_button(
                            ui,
                            Some(Icon::Undo),
                            "",
                            26.0,
                            Color32::TRANSPARENT,
                            t.brand_soft,
                            t.text_secondary,
                            Stroke::NONE,
                            6,
                        )
                        .on_hover_text("Undo last stroke")
                        .clicked()
                        {
                            self.current_page_mut().ink_strokes.pop();
                            self.dirty = true;
                        }
                        if ui_theme::pill_button(
                            ui,
                            Some(Icon::Trash),
                            "",
                            26.0,
                            Color32::TRANSPARENT,
                            t.brand_soft,
                            t.danger,
                            Stroke::NONE,
                            6,
                        )
                        .on_hover_text("Clear all ink")
                        .clicked()
                        {
                            self.current_page_mut().ink_strokes.clear();
                            self.dirty = true;
                        }
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let bg = self.current_page_mut().background.clone();
                        egui::ComboBox::from_id_salt("paper_combo")
                            .selected_text(format!("{bg:?} Paper"))
                            .width(118.0)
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
                });
            });
    }

    fn render_canvas(&mut self, ctx: &egui::Context) {
        let t = self.theme;
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(t.canvas_bg))
            .show(ctx, |ui| {
                self.render_ribbon(ui);

                // Page header (Title, Pin, Meta, Tags)
                self.clamp_indices();
                let (nb_i, sec_i, page_i) =
                    (self.selected_nb, self.selected_sec, self.selected_page);
                let (title_changed, pin_clicked, remove_tag) = {
                    let page = &mut self.workspace.notebooks[nb_i].sections[sec_i].pages[page_i];
                    let adding_tag = &mut self.adding_tag;
                    let new_tag_text = &mut self.new_tag_text;
                    let mut changed = false;
                    let mut pin_tog = false;
                    let mut rm_tag: Option<usize> = None;

                    egui::Frame::NONE
                        .fill(t.canvas_bg)
                        .inner_margin(egui::Margin {
                            left: 36,
                            right: 28,
                            top: 16,
                            bottom: 10,
                        })
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let resp = ui.add(
                                    egui::TextEdit::singleline(&mut page.title)
                                        .font(FontId::proportional(28.0))
                                        .text_color(t.text_primary)
                                        .frame(false)
                                        .desired_width((ui.available_width() - 60.0).max(200.0))
                                        .hint_text("Page title..."),
                                );
                                if resp.changed() {
                                    changed = true;
                                    page.updated_at = Utc::now();
                                }
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    let ic = if page.pinned {
                                        Icon::PinFilled
                                    } else {
                                        Icon::Pin
                                    };
                                    let fg = if page.pinned { t.brand } else { t.text_muted };
                                    if ui_theme::pill_button(
                                        ui,
                                        Some(ic),
                                        "",
                                        28.0,
                                        if page.pinned {
                                            t.brand_soft
                                        } else {
                                            Color32::TRANSPARENT
                                        },
                                        t.brand_soft,
                                        fg,
                                        Stroke::NONE,
                                        7,
                                    )
                                    .on_hover_text(if page.pinned { "Unpin page" } else { "Pin page" })
                                    .clicked()
                                    {
                                        pin_tog = true;
                                    }
                                });
                            });

                            ui.add_space(4.0);
                            let meta = format!(
                                "Updated {}  |  {} block(s)  |  {} stroke(s)",
                                page.updated_at.format("%Y-%m-%d %H:%M"),
                                page.blocks.len(),
                                page.ink_strokes.len()
                            );
                            let src = page
                                .source
                                .as_ref()
                                .map(|s| format!("{} ({})", s.format, s.origin));
                            let tags = page.tags.clone();

                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new(&meta).size(11.0).color(t.text_muted));
                                if let Some(ref s) = src {
                                    egui::Frame::NONE
                                        .fill(t.brand_soft)
                                        .corner_radius(CornerRadius::same(4))
                                        .inner_margin(egui::Margin::symmetric(6, 2))
                                        .show(ui, |ui| {
                                            ui.label(
                                                RichText::new(format!("Imported: {s}"))
                                                    .size(10.5)
                                                    .color(t.brand),
                                            );
                                        });
                                }
                                for (i, tag) in tags.iter().enumerate() {
                                    egui::Frame::NONE
                                        .fill(t.rail_bg)
                                        .stroke(Stroke::new(1.0_f32, t.border))
                                        .corner_radius(CornerRadius::same(10))
                                        .inner_margin(egui::Margin::symmetric(7, 1))
                                        .show(ui, |ui| {
                                            ui.horizontal(|ui| {
                                                ui.label(
                                                    RichText::new(format!("#{tag}"))
                                                        .size(10.5)
                                                        .color(t.text_secondary),
                                                );
                                                let (xr, xresp) = ui.allocate_exact_size(
                                                    Vec2::splat(11.0),
                                                    Sense::click(),
                                                );
                                                ui_theme::paint_icon(
                                                    ui.painter(),
                                                    xr.center(),
                                                    9.0,
                                                    Icon::Close,
                                                    t.text_muted,
                                                );
                                                if xresp.clicked() {
                                                    rm_tag = Some(i);
                                                }
                                            });
                                        });
                                }
                                if *adding_tag {
                                    let te = ui.add(
                                        egui::TextEdit::singleline(new_tag_text)
                                            .id(Id::new("new_tag_input"))
                                            .hint_text("tag")
                                            .desired_width(72.0),
                                    );
                                    if te.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                        let cleaned = new_tag_text.trim().to_string();
                                        if !cleaned.is_empty() && !page.tags.contains(&cleaned) {
                                            page.tags.push(cleaned);
                                            changed = true;
                                        }
                                        new_tag_text.clear();
                                        *adding_tag = false;
                                    } else if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                                        new_tag_text.clear();
                                        *adding_tag = false;
                                    }
                                } else if ui_theme::pill_button(
                                    ui,
                                    Some(Icon::Tag),
                                    "+ tag",
                                    20.0,
                                    Color32::TRANSPARENT,
                                    t.brand_soft,
                                    t.text_muted,
                                    Stroke::NONE,
                                    8,
                                )
                                .clicked()
                                {
                                    *adding_tag = true;
                                    new_tag_text.clear();
                                    ui.ctx().memory_mut(|m| m.request_focus(Id::new("new_tag_input")));
                                }
                            });
                        });
                    (changed, pin_tog, rm_tag)
                };
                if title_changed {
                    self.dirty = true;
                }
                if pin_clicked {
                    let p = self.current_page_mut();
                    p.pinned = !p.pinned;
                    self.dirty = true;
                }
                if let Some(i) = remove_tag {
                    let p = self.current_page_mut();
                    if i < p.tags.len() {
                        p.tags.remove(i);
                        self.dirty = true;
                    }
                }

                // Hairline divider under page header
                let div_y = ui.cursor().min.y;
                ui.painter().line_segment(
                    [
                        Pos2::new(ui.max_rect().min.x + 28.0, div_y),
                        Pos2::new(ui.max_rect().max.x - 28.0, div_y),
                    ],
                    Stroke::new(1.0_f32, t.border),
                );
                ui.add_space(2.0);

                // Freeform Canvas
                let draw_mode = matches!(
                    self.active_tool,
                    ActiveTool::Ink | ActiveTool::Highlighter | ActiveTool::Eraser
                );
                let is_highlighter = self.active_tool == ActiveTool::Highlighter;
                let is_eraser = self.active_tool == ActiveTool::Eraser;
                let active_color = self.active_color_hex.clone();
                let ink_width = self.ink_width;

                ScrollArea::both().id_salt("canvas_scroll").show(ui, |ui| {
                    let max_block_right = self
                        .current_page_mut()
                        .blocks
                        .iter()
                        .map(|b| b.x + b.width + 60.0)
                        .fold(960.0_f32, f32::max);
                    let canvas_size = Vec2::new(
                        ui.available_width().max(max_block_right),
                        self.current_page_mut()
                            .next_block_y()
                            .max(ui.available_height())
                            .max(720.0)
                            + 160.0,
                    );
                    let (canvas_rect, canvas_resp) = ui.allocate_exact_size(
                        canvas_size,
                        if draw_mode { Sense::drag() } else { Sense::hover() },
                    );
                    if draw_mode && canvas_resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
                    }

                    let bg_mode = self.current_page_mut().background.clone();
                    draw_paper_background(ui.painter(), canvas_rect, &bg_mode, &t);

                    let mut dirty = false;
                    let mut delete_block_id: Option<Uuid> = None;
                    let (nb_i, sec_i, page_i) =
                        (self.selected_nb, self.selected_sec, self.selected_page);
                    let page = &mut self.workspace.notebooks[nb_i].sections[sec_i].pages[page_i];
                    let active_stroke_ref = &mut self.current_stroke;
                    let focused_ref = &mut self.focused_block;
                    let origin = canvas_rect.min;
                    let pointer_pos = ui.input(|i| i.pointer.hover_pos());

                    for block in &mut page.blocks {
                        let block_pos = Pos2::new(origin.x + block.x, origin.y + block.y);
                        let est_h = block.estimated_height();
                        let rect = Rect::from_min_size(block_pos, Vec2::new(block.width, est_h));
                        let hovered = pointer_pos.map(|p| rect.expand(6.0).contains(p)).unwrap_or(false);
                        let is_focused = *focused_ref == Some(block.id);
                        let show_chrome = hovered || is_focused;

                        let block_bg = match &block.kind {
                            BlockKind::Text { style: TextStyle::Code, .. } => t.code_bg,
                            BlockKind::Callout { accent, .. } => {
                                let c = parse_hex_color(accent);
                                Color32::from_rgba_unmultiplied(
                                    c.r(),
                                    c.g(),
                                    c.b(),
                                    if t.dark { 40 } else { 22 },
                                )
                            }
                            BlockKind::Text { .. } if !show_chrome => Color32::TRANSPARENT,
                            _ => t.card_bg,
                        };
                        let block_stroke = if is_focused {
                            Stroke::new(1.2_f32, t.brand_border)
                        } else if show_chrome {
                            Stroke::new(1.0_f32, t.border_strong)
                        } else if matches!(
                            block.kind,
                            BlockKind::Table { .. } | BlockKind::Text { style: TextStyle::Code, .. }
                        ) {
                            Stroke::new(1.0_f32, t.border)
                        } else {
                            Stroke::NONE
                        };

                        let block_id = Id::new(("block_area", block.id));
                        ui.allocate_new_ui(
                            egui::UiBuilder::new().id_salt(block_id).max_rect(rect),
                            |ui| {
                                let frame_resp = egui::Frame::NONE
                                    .fill(block_bg)
                                    .stroke(block_stroke)
                                    .corner_radius(CornerRadius::same(8))
                                    .inner_margin(egui::Margin::from(egui::Margin {
                                        left: 12,
                                        right: 12,
                                        top: 6,
                                        bottom: 10,
                                    }))
                                    .show(ui, |ui| {
                                        ui.set_width((block.width - 24.0).max(160.0));

                                        // Slim floating-feeling drag grip bar (visible on hover/focus)
                                        ui.horizontal(|ui| {
                                            let grip_color = if show_chrome {
                                                t.text_muted
                                            } else {
                                                Color32::TRANSPARENT
                                            };
                                            let (gr, gresp) = ui.allocate_exact_size(
                                                Vec2::new(20.0, 14.0),
                                                Sense::drag(),
                                            );
                                            ui_theme::paint_icon(
                                                ui.painter(),
                                                gr.center(),
                                                12.0,
                                                Icon::Grip,
                                                grip_color,
                                            );
                                            if gresp.hovered() {
                                                ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                                            }
                                            if gresp.dragged() {
                                                let delta = gresp.drag_delta();
                                                block.x = (block.x + delta.x).max(8.0);
                                                block.y = (block.y + delta.y).max(8.0);
                                                *focused_ref = Some(block.id);
                                                dirty = true;
                                            }

                                            // Quick style switcher for text blocks when hovered/focused
                                            if show_chrome {
                                                if let BlockKind::Text { style, .. } = &mut block.kind {
                                                    for (lbl, st) in [
                                                        ("P", TextStyle::Body),
                                                        ("H1", TextStyle::Heading1),
                                                        ("H2", TextStyle::Heading2),
                                                        ("Q", TextStyle::Quote),
                                                        ("</>", TextStyle::Code),
                                                    ] {
                                                        let on = *style == st;
                                                        let fg = if on { t.brand } else { t.text_muted };
                                                        let resp = ui.add(
                                                            egui::Label::new(
                                                                RichText::new(lbl)
                                                                    .size(10.0)
                                                                    .strong()
                                                                    .color(fg),
                                                            )
                                                            .sense(Sense::click()),
                                                        );
                                                        if resp.clicked() {
                                                            *style = st;
                                                            dirty = true;
                                                        }
                                                    }
                                                }
                                            }

                                            ui.with_layout(
                                                Layout::right_to_left(Align::Center),
                                                |ui| {
                                                    let del_col = if show_chrome {
                                                        t.text_muted
                                                    } else {
                                                        Color32::TRANSPARENT
                                                    };
                                                    let (dr, dresp) = ui.allocate_exact_size(
                                                        Vec2::splat(16.0),
                                                        Sense::click(),
                                                    );
                                                    ui_theme::paint_icon(
                                                        ui.painter(),
                                                        dr.center(),
                                                        10.0,
                                                        Icon::Close,
                                                        if dresp.hovered() { t.danger } else { del_col },
                                                    );
                                                    if dresp.clicked() {
                                                        delete_block_id = Some(block.id);
                                                    }
                                                },
                                            );
                                        });

                                        // Block body
                                        match &mut block.kind {
                                            BlockKind::Text { text, style, .. } => {
                                                let font = match style {
                                                    TextStyle::Heading1 => FontId::proportional(22.0),
                                                    TextStyle::Heading2 => FontId::proportional(18.0),
                                                    TextStyle::Heading3 => FontId::proportional(15.5),
                                                    TextStyle::Code => FontId::monospace(12.5),
                                                    _ => FontId::proportional(14.0),
                                                };
                                                let is_quote = *style == TextStyle::Quote;
                                                let inner_resp = ui.horizontal(|ui| {
                                                    if is_quote {
                                                        let (bar, _) = ui.allocate_exact_size(
                                                            Vec2::new(4.0, 26.0),
                                                            Sense::hover(),
                                                        );
                                                        ui.painter().rect_filled(
                                                            bar,
                                                            CornerRadius::same(2),
                                                            t.brand,
                                                        );
                                                    }
                                                    let te = ui.add(
                                                        egui::TextEdit::multiline(text)
                                                            .font(font)
                                                            .text_color(if is_quote {
                                                                t.text_secondary
                                                            } else {
                                                                t.text_primary
                                                            })
                                                            .frame(false)
                                                            .desired_width(f32::INFINITY)
                                                            .desired_rows(1)
                                                            .hint_text("Start typing..."),
                                                    );
                                                    if te.has_focus() {
                                                        *focused_ref = Some(block.id);
                                                    }
                                                    te.changed()
                                                });
                                                if inner_resp.inner {
                                                    dirty = true;
                                                }
                                            }
                                            BlockKind::Todo { items } => {
                                                let mut remove_i = None;
                                                for (i, item) in items.iter_mut().enumerate() {
                                                    ui.horizontal(|ui| {
                                                        let (cb_r, cb_resp) = ui.allocate_exact_size(
                                                            Vec2::splat(16.0),
                                                            Sense::click(),
                                                        );
                                                        if item.done {
                                                            ui.painter().rect_filled(
                                                                cb_r,
                                                                CornerRadius::same(4),
                                                                t.brand,
                                                            );
                                                            ui_theme::paint_icon(
                                                                ui.painter(),
                                                                cb_r.center(),
                                                                11.0,
                                                                Icon::Check,
                                                                Color32::WHITE,
                                                            );
                                                        } else {
                                                            ui.painter().rect_stroke(
                                                                cb_r,
                                                                CornerRadius::same(4),
                                                                Stroke::new(1.3_f32, t.border_strong),
                                                                StrokeKind::Inside,
                                                            );
                                                        }
                                                        if cb_resp.clicked() {
                                                            item.done = !item.done;
                                                            dirty = true;
                                                        }
                                                        let txt_color = if item.done {
                                                            t.text_muted
                                                        } else {
                                                            t.text_primary
                                                        };
                                                        if ui
                                                            .add(
                                                                egui::TextEdit::singleline(&mut item.text)
                                                                    .text_color(txt_color)
                                                                    .frame(false)
                                                                    .desired_width(
                                                                        ui.available_width() - 24.0,
                                                                    ),
                                                            )
                                                            .changed()
                                                        {
                                                            dirty = true;
                                                        }
                                                        if show_chrome {
                                                            let (xr, xresp) = ui.allocate_exact_size(
                                                                Vec2::splat(14.0),
                                                                Sense::click(),
                                                            );
                                                            ui_theme::paint_icon(
                                                                ui.painter(),
                                                                xr.center(),
                                                                9.0,
                                                                Icon::Close,
                                                                t.text_muted,
                                                            );
                                                            if xresp.clicked() {
                                                                remove_i = Some(i);
                                                            }
                                                        }
                                                    });
                                                }
                                                if let Some(i) = remove_i {
                                                    items.remove(i);
                                                    dirty = true;
                                                }
                                                if show_chrome
                                                    && ui_theme::pill_button(
                                                        ui,
                                                        Some(Icon::Plus),
                                                        "Add item",
                                                        22.0,
                                                        Color32::TRANSPARENT,
                                                        t.brand_soft,
                                                        t.text_muted,
                                                        Stroke::NONE,
                                                        5,
                                                    )
                                                    .clicked()
                                                {
                                                    items.push(TodoItem::new("", false));
                                                    dirty = true;
                                                }
                                            }
                                            BlockKind::BulletList { items } => {
                                                let mut remove_i = None;
                                                for (i, item) in items.iter_mut().enumerate() {
                                                    ui.horizontal(|ui| {
                                                        let (br, _) = ui.allocate_exact_size(
                                                            Vec2::splat(10.0),
                                                            Sense::hover(),
                                                        );
                                                        ui.painter().circle_filled(
                                                            br.center(),
                                                            2.8,
                                                            t.brand,
                                                        );
                                                        if ui
                                                            .add(
                                                                egui::TextEdit::singleline(item)
                                                                    .frame(false)
                                                                    .desired_width(
                                                                        ui.available_width() - 24.0,
                                                                    ),
                                                            )
                                                            .changed()
                                                        {
                                                            dirty = true;
                                                        }
                                                        if show_chrome {
                                                            let (xr, xresp) = ui.allocate_exact_size(
                                                                Vec2::splat(14.0),
                                                                Sense::click(),
                                                            );
                                                            ui_theme::paint_icon(
                                                                ui.painter(),
                                                                xr.center(),
                                                                9.0,
                                                                Icon::Close,
                                                                t.text_muted,
                                                            );
                                                            if xresp.clicked() {
                                                                remove_i = Some(i);
                                                            }
                                                        }
                                                    });
                                                }
                                                if let Some(i) = remove_i {
                                                    items.remove(i);
                                                    dirty = true;
                                                }
                                                if show_chrome
                                                    && ui_theme::pill_button(
                                                        ui,
                                                        Some(Icon::Plus),
                                                        "Add bullet",
                                                        22.0,
                                                        Color32::TRANSPARENT,
                                                        t.brand_soft,
                                                        t.text_muted,
                                                        Stroke::NONE,
                                                        5,
                                                    )
                                                    .clicked()
                                                {
                                                    items.push(String::new());
                                                    dirty = true;
                                                }
                                            }
                                            BlockKind::Table { headers, rows } => {
                                                let col_w = ((block.width - 48.0)
                                                    / headers.len().max(1) as f32)
                                                    .clamp(80.0, 220.0);
                                                egui::Grid::new(("tbl", block.id))
                                                    .striped(true)
                                                    .spacing(Vec2::new(6.0, 4.0))
                                                    .show(ui, |ui| {
                                                        for h in headers.iter_mut() {
                                                            if ui
                                                                .add(
                                                                    egui::TextEdit::singleline(h)
                                                                        .font(FontId::proportional(12.5))
                                                                        .text_color(t.brand)
                                                                        .desired_width(col_w),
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
                                                                        egui::TextEdit::singleline(
                                                                            cell,
                                                                        )
                                                                        .desired_width(col_w),
                                                                    )
                                                                    .changed()
                                                                {
                                                                    dirty = true;
                                                                }
                                                            }
                                                            ui.end_row();
                                                        }
                                                    });
                                                if show_chrome {
                                                    ui.horizontal(|ui| {
                                                        if ui.small_button("+ Row").clicked() {
                                                            rows.push(vec![
                                                                String::new();
                                                                headers.len().max(2)
                                                            ]);
                                                            dirty = true;
                                                        }
                                                        if ui.small_button("+ Column").clicked() {
                                                            headers.push("Column".to_string());
                                                            for r in rows.iter_mut() {
                                                                r.push(String::new());
                                                            }
                                                            dirty = true;
                                                        }
                                                    });
                                                }
                                            }
                                            BlockKind::Callout { label, text, accent } => {
                                                let accent_c = parse_hex_color(accent);
                                                ui.label(
                                                    RichText::new(label.as_str())
                                                        .size(10.5)
                                                        .strong()
                                                        .color(accent_c),
                                                );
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

                                // Left accent stripe for Callouts
                                if let BlockKind::Callout { accent, .. } = &block.kind {
                                    let fr = frame_resp.response.rect;
                                    let bar = Rect::from_min_size(
                                        Pos2::new(fr.min.x, fr.min.y + 4.0),
                                        Vec2::new(4.0, (fr.height() - 8.0).max(8.0)),
                                    );
                                    ui.painter().rect_filled(
                                        bar,
                                        CornerRadius::same(2),
                                        parse_hex_color(accent),
                                    );
                                }
                            },
                        );

                        // Right-edge resize handle when hovered/focused
                        if show_chrome {
                            let resize_rect = Rect::from_center_size(
                                Pos2::new(rect.max.x, rect.center().y),
                                Vec2::new(10.0, 28.0),
                            );
                            let r_resp = ui.interact(
                                resize_rect,
                                Id::new(("resize", block.id)),
                                Sense::drag(),
                            );
                            if r_resp.hovered() || r_resp.dragged() {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                                ui.painter().rect_filled(
                                    Rect::from_center_size(resize_rect.center(), Vec2::new(3.0, 22.0)),
                                    CornerRadius::same(2),
                                    t.brand,
                                );
                            }
                            if r_resp.dragged() {
                                block.width = (block.width + r_resp.drag_delta().x).clamp(220.0, 1100.0);
                                dirty = true;
                            }
                        }
                    }

                    if let Some(id) = delete_block_id {
                        page.blocks.retain(|b| b.id != id);
                        dirty = true;
                    }

                    // Render ink strokes
                    let painter = ui.painter();
                    for stroke in &page.ink_strokes {
                        draw_ink_stroke(painter, origin, stroke);
                    }
                    if let Some(ref active) = *active_stroke_ref {
                        draw_ink_stroke(painter, origin, active);
                    }

                    // Ink / Highlighter / Eraser interaction
                    if draw_mode {
                        if let Some(pos) = canvas_resp.interact_pointer_pos() {
                            let local = [pos.x - origin.x, pos.y - origin.y];
                            if is_eraser {
                                if canvas_resp.dragged() || canvas_resp.drag_started() {
                                    let radius = (ink_width * 4.0).max(12.0);
                                    let before = page.ink_strokes.len();
                                    page.ink_strokes.retain(|s| {
                                        !s.points.iter().any(|p| {
                                            let dx = p[0] - local[0];
                                            let dy = p[1] - local[1];
                                            dx * dx + dy * dy <= radius * radius
                                        })
                                    });
                                    if page.ink_strokes.len() != before {
                                        dirty = true;
                                    }
                                }
                            } else if canvas_resp.drag_started() {
                                *active_stroke_ref = Some(InkStroke {
                                    id: Uuid::new_v4(),
                                    color: active_color.clone(),
                                    width: if is_highlighter {
                                        ink_width * 4.5
                                    } else {
                                        ink_width
                                    },
                                    highlighter: is_highlighter,
                                    points: vec![local],
                                });
                            } else if canvas_resp.dragged() {
                                if let Some(ref mut s) = *active_stroke_ref {
                                    s.points.push(local);
                                }
                            }
                        }
                        if !is_eraser && canvas_resp.drag_stopped() {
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
        let t = self.theme;
        if self.new_notebook_open {
            egui::Window::new("New Notebook")
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.label("Notebook name:");
                    ui.add(egui::TextEdit::singleline(&mut self.new_notebook_name).desired_width(240.0));
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui_theme::pill_button(
                            ui,
                            None,
                            "Create",
                            28.0,
                            t.brand,
                            t.brand_dark,
                            Color32::WHITE,
                            Stroke::NONE,
                            6,
                        )
                        .clicked()
                        {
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
                    ui.add(egui::TextEdit::singleline(&mut self.new_section_name).desired_width(240.0));
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui_theme::pill_button(
                            ui,
                            None,
                            "Create",
                            28.0,
                            t.brand,
                            t.brand_dark,
                            Color32::WHITE,
                            Stroke::NONE,
                            6,
                        )
                        .clicked()
                        {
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

        if let Some(sec_idx) = self.rename_section_idx {
            let mut close = false;
            egui::Window::new("Rename Section")
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.rename_section_name).desired_width(240.0));
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui_theme::pill_button(
                            ui,
                            None,
                            "Save",
                            28.0,
                            t.brand,
                            t.brand_dark,
                            Color32::WHITE,
                            Stroke::NONE,
                            6,
                        )
                        .clicked()
                        {
                            let trimmed = self.rename_section_name.trim().to_string();
                            if !trimmed.is_empty()
                                && sec_idx < self.workspace.notebooks[self.selected_nb].sections.len()
                            {
                                self.workspace.notebooks[self.selected_nb].sections[sec_idx].name = trimmed;
                                self.dirty = true;
                            }
                            close = true;
                        }
                        if ui.button("Cancel").clicked() {
                            close = true;
                        }
                    });
                });
            if close {
                self.rename_section_idx = None;
            }
        }

        if self.transfer_open {
            let mut open = self.transfer_open;
            egui::Window::new("OneNote -> RustNote Transfer Tool")
                .open(&mut open)
                .default_width(620.0)
                .resizable(true)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        for (tab, lbl) in [
                            (TransferTab::Files, "Files & Folders"),
                            (TransferTab::Graph, "Microsoft Graph"),
                            (TransferTab::Demo, "Quick Demo"),
                        ] {
                            let active = self.transfer_tab == tab;
                            if ui_theme::pill_button(
                                ui,
                                None,
                                lbl,
                                28.0,
                                if active { t.brand } else { t.rail_bg },
                                if active { t.brand_dark } else { t.brand_soft },
                                if active { Color32::WHITE } else { t.text_primary },
                                Stroke::NONE,
                                7,
                            )
                            .clicked()
                            {
                                self.transfer_tab = tab;
                            }
                        }
                    });
                    ui.add_space(6.0);
                    ui.separator();
                    ui.add_space(6.0);

                    match self.transfer_tab {
                        TransferTab::Files => {
                            ui.label(
                                RichText::new("Supported formats:")
                                    .size(11.5)
                                    .color(t.text_muted),
                            );
                            ui.horizontal_wrapped(|ui| {
                                for ext in [".one", ".html", ".mht", ".docx", ".md", ".txt", ".zip", "Folder"] {
                                    egui::Frame::NONE
                                        .fill(t.brand_soft)
                                        .corner_radius(CornerRadius::same(4))
                                        .inner_margin(egui::Margin::symmetric(6, 2))
                                        .show(ui, |ui| {
                                            ui.label(RichText::new(ext).size(10.5).color(t.brand));
                                        });
                                }
                            });
                            ui.add_space(8.0);
                            ui.horizontal(|ui| {
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.transfer_path_input)
                                        .hint_text("/path/to/OneNote export...")
                                        .desired_width(360.0),
                                );
                                if ui.button("File...").clicked() {
                                    if let Some(p) = rfd::FileDialog::new().pick_file() {
                                        self.transfer_path_input = p.display().to_string();
                                    }
                                }
                                if ui.button("Folder...").clicked() {
                                    if let Some(p) = rfd::FileDialog::new().pick_folder() {
                                        self.transfer_path_input = p.display().to_string();
                                    }
                                }
                            });
                            ui.horizontal(|ui| {
                                ui.label("Notebook name (optional):");
                                ui.text_edit_singleline(&mut self.transfer_notebook_name);
                            });
                            ui.add_space(8.0);
                            if ui_theme::pill_button(
                                ui,
                                Some(Icon::Transfer),
                                "Transfer to RustNote",
                                32.0,
                                t.brand,
                                t.brand_dark,
                                Color32::WHITE,
                                Stroke::NONE,
                                7,
                            )
                            .clicked()
                            {
                                let p = PathBuf::from(self.transfer_path_input.trim());
                                let name_opt = if self.transfer_notebook_name.trim().is_empty() {
                                    None
                                } else {
                                    Some(self.transfer_notebook_name.as_str())
                                };
                                match transfer::import_path(&p, name_opt) {
                                    Ok((nb, report)) => {
                                        if report.pages_imported == 0 || nb.sections.is_empty() {
                                            let detail = if report.warnings.is_empty() {
                                                "No supported notes were found to import.".to_string()
                                            } else {
                                                report.warnings.join("\n")
                                            };
                                            self.transfer_error = Some(detail);
                                            self.transfer_report = Some(report);
                                        } else {
                                            self.workspace.notebooks.push(nb);
                                            self.workspace.ensure_non_empty();
                                            self.selected_nb = self.workspace.notebooks.len() - 1;
                                            self.selected_sec = 0;
                                            self.selected_page = 0;
                                            self.dirty = true;
                                            self.set_status(report.summary());
                                            self.transfer_report = Some(report);
                                            self.transfer_error = None;
                                        }
                                    }
                                    Err(e) => {
                                        self.transfer_error = Some(e.to_string());
                                        self.transfer_report = None;
                                    }
                                }
                            }
                        }
                        TransferTab::Graph => {
                            ui.label("Connect directly to Microsoft OneNote via Graph API using a temporary Bearer token (never saved to disk).");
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
                                        if report.pages_imported == 0 || nb.sections.is_empty() {
                                            let detail = if report.warnings.is_empty() {
                                                "No pages were returned for this notebook.".to_string()
                                            } else {
                                                report.warnings.join("\n")
                                            };
                                            self.transfer_error = Some(detail);
                                            self.transfer_report = Some(report);
                                        } else {
                                            self.workspace.notebooks.push(nb);
                                            self.workspace.ensure_non_empty();
                                            self.selected_nb = self.workspace.notebooks.len() - 1;
                                            self.selected_sec = 0;
                                            self.selected_page = 0;
                                            self.dirty = true;
                                            self.transfer_report = Some(report);
                                            self.transfer_error = None;
                                        }
                                    }
                                    Err(e) => {
                                        self.transfer_error = Some(e);
                                    }
                                }
                            }
                        }
                        TransferTab::Demo => {
                            ui.label("Generate a sample OneNote HTML export in memory and transfer it into a new RustNote notebook to preview the conversion.");
                            ui.add_space(8.0);
                            if ui_theme::pill_button(
                                ui,
                                Some(Icon::Transfer),
                                "Run Sample OneNote Transfer",
                                32.0,
                                t.brand,
                                t.brand_dark,
                                Color32::WHITE,
                                Stroke::NONE,
                                7,
                            )
                            .clicked()
                            {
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
                        ui.colored_label(t.danger, format!("Error: {err}"));
                    }
                    if let Some(ref report) = self.transfer_report {
                        ui.add_space(8.0);
                        egui::Frame::NONE
                            .fill(Color32::from_rgba_unmultiplied(22, 138, 66, 22))
                            .stroke(Stroke::new(1.0_f32, t.success))
                            .corner_radius(CornerRadius::same(7))
                            .inner_margin(egui::Margin::same(10))
                            .show(ui, |ui| {
                                ui.colored_label(t.success, report.summary());
                                if !report.warnings.is_empty() {
                                    ui.collapsing(
                                        RichText::new(format!("Warnings ({})", report.warnings.len()))
                                            .color(t.warning),
                                        |ui| {
                                            for w in &report.warnings {
                                                ui.label(
                                                    RichText::new(format!("- {w}"))
                                                        .size(11.5)
                                                        .color(t.warning),
                                                );
                                            }
                                        },
                                    );
                                }
                            });
                    }
                });
            self.transfer_open = open;
        }

        if let Some((ref crash_path, ref report)) = self.pending_crash.clone() {
            let mut dismiss = false;
            egui::Window::new("Crash Report Detected")
                .collapsible(false)
                .resizable(true)
                .default_width(520.0)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.label(
                        RichText::new(format!(
                            "RustNote v{} crashed during a previous session ({}).",
                            report.version, report.timestamp
                        ))
                        .strong()
                        .color(t.danger),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(format!("{} ({})", report.message, report.location))
                            .size(12.0)
                            .color(t.text_secondary),
                    );
                    ui.add_space(6.0);
                    ui.collapsing("View Backtrace", |ui| {
                        ScrollArea::vertical().max_height(160.0).show(ui, |ui| {
                            ui.add(
                                egui::TextEdit::multiline(&mut report.backtrace.clone())
                                    .font(FontId::monospace(10.5))
                                    .desired_width(f32::INFINITY)
                                    .interactive(false),
                            );
                        });
                    });
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui_theme::pill_button(
                            ui,
                            None,
                            "Report on GitHub",
                            28.0,
                            t.brand,
                            t.brand_dark,
                            Color32::WHITE,
                            Stroke::NONE,
                            6,
                        )
                        .clicked()
                        {
                            let url = crash_report::github_issue_url(report);
                            #[cfg(target_os = "macos")]
                            let _ = std::process::Command::new("open").arg(&url).spawn();
                            #[cfg(target_os = "linux")]
                            let _ = std::process::Command::new("xdg-open").arg(&url).spawn();
                            self.set_status("Opened GitHub crash report");
                            dismiss = true;
                        }
                        if ui.button("Copy Report").clicked() {
                            ctx.copy_text(report.to_markdown());
                            self.set_status("Crash report copied to clipboard");
                        }
                        if ui.button("Dismiss").clicked() {
                            dismiss = true;
                        }
                    });
                });
            if dismiss {
                crash_report::mark_reviewed(crash_path);
                self.pending_crash = None;
            }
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

        for action in touchbar::drain_actions() {
            self.apply_touchbar_action(action);
        }

        self.handle_shortcuts(ctx);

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

        self.clamp_indices();
        self.render_header(ctx);
        self.render_touchbar_strip(ctx);
        self.render_sections_rail(ctx);
        self.render_pages_rail(ctx);
        self.render_canvas(ctx);
        self.render_dialogs(ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if self.dirty {
            self.save_now();
        }
    }
}

fn draw_notebook_picker(
    ui: &mut egui::Ui,
    name: &str,
    accent: Color32,
    t: &Theme,
) -> egui::Response {
    let font = FontId::proportional(13.0);
    let galley = ui
        .painter()
        .layout_no_wrap(name.to_string(), font, t.header_text);
    let w = (12.0 + 10.0 + 8.0 + galley.size().x + 10.0 + 14.0 + 12.0).max(165.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 30.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let fill = if resp.hovered() {
        t.header_pill_hover
    } else {
        t.header_pill
    };
    ui.painter().rect_filled(rect, CornerRadius::same(7), fill);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(7),
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 50)),
        StrokeKind::Inside,
    );
    ui.painter().circle_filled(
        Pos2::new(rect.min.x + 15.0, rect.center().y),
        4.5,
        accent,
    );
    ui.painter().galley(
        Pos2::new(rect.min.x + 28.0, rect.center().y - galley.size().y * 0.5),
        galley,
        t.header_text,
    );
    ui_theme::paint_icon(
        ui.painter(),
        Pos2::new(rect.max.x - 16.0, rect.center().y),
        11.0,
        Icon::ChevronDown,
        t.header_text,
    );
    resp
}

fn draw_paper_background(painter: &egui::Painter, rect: Rect, bg: &PageBackground, t: &Theme) {
    match bg {
        PageBackground::Blank => {}
        PageBackground::Ruled => {
            let mut y = rect.min.y + 32.0;
            while y < rect.max.y {
                painter.line_segment(
                    [Pos2::new(rect.min.x, y), Pos2::new(rect.max.x, y)],
                    Stroke::new(1.0_f32, t.paper_line),
                );
                y += 30.0;
            }
        }
        PageBackground::Grid => {
            let mut y = rect.min.y + 24.0;
            while y < rect.max.y {
                painter.line_segment(
                    [Pos2::new(rect.min.x, y), Pos2::new(rect.max.x, y)],
                    Stroke::new(1.0_f32, t.paper_line),
                );
                y += 28.0;
            }
            let mut x = rect.min.x + 24.0;
            while x < rect.max.x {
                painter.line_segment(
                    [Pos2::new(x, rect.min.y), Pos2::new(x, rect.max.y)],
                    Stroke::new(1.0_f32, t.paper_line),
                );
                x += 28.0;
            }
        }
        PageBackground::Dots => {
            let mut y = rect.min.y + 24.0;
            while y < rect.max.y {
                let mut x = rect.min.x + 24.0;
                while x < rect.max.x {
                    painter.circle_filled(Pos2::new(x, y), 1.4, t.paper_dot);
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
    if clean.len() == 6 && clean.is_ascii() {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&clean[0..2], 16),
            u8::from_str_radix(&clean[2..4], 16),
            u8::from_str_radix(&clean[4..6], 16),
        ) {
            return Color32::from_rgb(r, g, b);
        }
    }
    Color32::from_rgb(0x77, 0x19, 0xAA)
}

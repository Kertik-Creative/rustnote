use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const SECTION_COLORS: &[&str] = &[
    "#7719AA", // OneNote Purple
    "#2563EB", // Cobalt Blue
    "#0D9488", // Teal
    "#16A34A", // Green
    "#D97706", // Amber
    "#DC2626", // Crimson
    "#DB2777", // Magenta
    "#4F46E5", // Indigo
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Workspace {
    pub version: u32,
    pub notebooks: Vec<Notebook>,
    pub updated_at: DateTime<Utc>,
}

impl Default for Workspace {
    fn default() -> Self {
        Self::new_starter()
    }
}

impl Workspace {
    pub fn new_starter() -> Self {
        let now = Utc::now();
        let welcome_page = Page {
            id: Uuid::new_v4(),
            title: "Welcome to RustNote".to_string(),
            created_at: now,
            updated_at: now,
            tags: vec!["welcome".to_string(), "guide".to_string()],
            pinned: true,
            background: PageBackground::Ruled,
            source: None,
            blocks: vec![
                NoteBlock::heading(40.0, 24.0, 620.0, "Welcome to RustNote", TextStyle::Heading1),
                NoteBlock::callout(
                    40.0,
                    88.0,
                    620.0,
                    "ONE-NOTE IN RUST",
                    "Fast, offline-first notebook workspace with freeform blocks, ink drawing, built-in OneNote transfer tool, and native macOS Touch Bar controls.",
                    "#7719AA",
                ),
                NoteBlock::todo(
                    40.0,
                    205.0,
                    360.0,
                    vec![
                        TodoItem::new("Try the Touch Bar tools (+ Page, Text, H1, Todo, Ink)", false),
                        TodoItem::new("Click 'OneNote Transfer' (Cmd+I) to import OneNote notes", false),
                        TodoItem::new("Drag any note block anywhere on this canvas", false),
                        TodoItem::new("Switch to Ink or Highlighter mode to sketch", false),
                    ],
                ),
                NoteBlock::text(
                    425.0,
                    205.0,
                    290.0,
                    "Shortcuts:\n- Cmd+N        New Page\n- Cmd+Shift+N  New Section\n- Cmd+F        Search\n- Cmd+I        OneNote Transfer\n- Cmd+D        Toggle Ink\n- Cmd+S        Save Now",
                    TextStyle::Code,
                ),
            ],
            ink_strokes: Vec::new(),
        };

        let meeting_page = Page {
            id: Uuid::new_v4(),
            title: "Project Kickoff Notes".to_string(),
            created_at: now,
            updated_at: now,
            tags: vec!["work".to_string()],
            pinned: false,
            background: PageBackground::Grid,
            source: None,
            blocks: vec![
                NoteBlock::heading(40.0, 24.0, 560.0, "Project Kickoff Notes", TextStyle::Heading1),
                NoteBlock::bullets(
                    40.0,
                    90.0,
                    560.0,
                    vec![
                        "Goal: migrate all existing OneNote notebooks into RustNote".to_string(),
                        "Keep sections color-coded and pages searchable".to_string(),
                        "Use Touch Bar for quick ink, highlighter, and page creation".to_string(),
                    ],
                ),
                NoteBlock::table(
                    40.0,
                    215.0,
                    560.0,
                    vec!["Milestone".to_string(), "Owner".to_string(), "Status".to_string()],
                    vec![
                        vec!["Export OneNote HTML / .one".to_string(), "You".to_string(), "Ready".to_string()],
                        vec!["Run RustNote Transfer".to_string(), "Built-in".to_string(), "Ready".to_string()],
                    ],
                ),
            ],
            ink_strokes: Vec::new(),
        };

        let ideas_page = Page {
            id: Uuid::new_v4(),
            title: "Quick Ideas".to_string(),
            created_at: now,
            updated_at: now,
            tags: vec!["ideas".to_string()],
            pinned: false,
            background: PageBackground::Dots,
            source: None,
            blocks: vec![
                NoteBlock::heading(40.0, 24.0, 520.0, "Quick Ideas", TextStyle::Heading1),
                NoteBlock::text(
                    40.0,
                    90.0,
                    520.0,
                    "Capture raw thoughts here, drag them into clusters, or switch to Ink mode to sketch diagrams directly on top.",
                    TextStyle::Body,
                ),
            ],
            ink_strokes: Vec::new(),
        };

        Self {
            version: 1,
            updated_at: now,
            notebooks: vec![Notebook {
                id: Uuid::new_v4(),
                name: "Personal Notebook".to_string(),
                color: "#7719AA".to_string(),
                created_at: now,
                updated_at: now,
                sections: vec![
                    Section {
                        id: Uuid::new_v4(),
                        name: "Quick Notes".to_string(),
                        color: "#7719AA".to_string(),
                        created_at: now,
                        updated_at: now,
                        pages: vec![welcome_page, ideas_page],
                    },
                    Section {
                        id: Uuid::new_v4(),
                        name: "Meetings".to_string(),
                        color: "#2563EB".to_string(),
                        created_at: now,
                        updated_at: now,
                        pages: vec![meeting_page],
                    },
                ],
            }],
        }
    }

    pub fn ensure_non_empty(&mut self) {
        if self.notebooks.is_empty() {
            *self = Self::new_starter();
        }
        for nb in &mut self.notebooks {
            if nb.sections.is_empty() {
                nb.sections.push(Section::new("General", "#7719AA"));
            }
            for sec in &mut nb.sections {
                if sec.pages.is_empty() {
                    sec.pages.push(Page::new("Untitled Page"));
                }
            }
        }
    }

    pub fn total_pages(&self) -> usize {
        self.notebooks
            .iter()
            .flat_map(|n| &n.sections)
            .map(|s| s.pages.len())
            .sum()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Notebook {
    pub id: Uuid,
    pub name: String,
    pub color: String,
    pub sections: Vec<Section>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl Notebook {
    pub fn new(name: impl Into<String>, color: impl Into<String>) -> Self {
        let now = Utc::now();
        Self {
            id: Uuid::new_v4(),
            name: name.into(),
            color: color.into(),
            sections: vec![Section::new("General", "#7719AA")],
            created_at: now,
            updated_at: now,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Section {
    pub id: Uuid,
    pub name: String,
    pub color: String,
    pub pages: Vec<Page>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl Section {
    pub fn new(name: impl Into<String>, color: impl Into<String>) -> Self {
        let now = Utc::now();
        Self {
            id: Uuid::new_v4(),
            name: name.into(),
            color: color.into(),
            pages: vec![Page::new("Untitled Page")],
            created_at: now,
            updated_at: now,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum PageBackground {
    Blank,
    Ruled,
    Grid,
    Dots,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportSource {
    pub format: String,
    pub origin: String,
    pub imported_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Page {
    pub id: Uuid,
    pub title: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub tags: Vec<String>,
    pub pinned: bool,
    pub background: PageBackground,
    pub blocks: Vec<NoteBlock>,
    pub ink_strokes: Vec<InkStroke>,
    #[serde(default)]
    pub source: Option<ImportSource>,
}

impl Page {
    pub fn new(title: impl Into<String>) -> Self {
        let now = Utc::now();
        let title_str = title.into();
        Self {
            id: Uuid::new_v4(),
            title: title_str.clone(),
            created_at: now,
            updated_at: now,
            tags: Vec::new(),
            pinned: false,
            background: PageBackground::Ruled,
            blocks: vec![NoteBlock::text(40.0, 28.0, 620.0, "", TextStyle::Body)],
            ink_strokes: Vec::new(),
            source: None,
        }
    }

    pub fn snippet(&self) -> String {
        fn truncate_words(s: &str, max_chars: usize) -> String {
            let clean: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
            if clean.chars().count() <= max_chars {
                return clean;
            }
            let prefix: String = clean.chars().take(max_chars).collect();
            if let Some(last_space) = prefix.rfind(' ') {
                if last_space > max_chars / 2 {
                    return format!("{}...", prefix[..last_space].trim_end());
                }
            }
            format!("{}...", prefix.trim_end())
        }

        for block in &self.blocks {
            match &block.kind {
                BlockKind::Text { text, .. } => {
                    let trimmed = text.trim();
                    if !trimmed.is_empty() && trimmed != self.title {
                        return truncate_words(trimmed, 68);
                    }
                }
                BlockKind::Todo { items } => {
                    if let Some(first) = items.first() {
                        let mark = if first.done { "[x]" } else { "[ ]" };
                        return truncate_words(&format!("{mark} {}", first.text.trim()), 68);
                    }
                }
                BlockKind::BulletList { items } => {
                    if let Some(first) = items.first() {
                        return truncate_words(&format!("- {}", first.trim()), 68);
                    }
                }
                BlockKind::Callout { text, .. } => {
                    let trimmed = text.trim();
                    if !trimmed.is_empty() {
                        return truncate_words(trimmed, 68);
                    }
                }
                BlockKind::Table { headers, .. } => {
                    if !headers.is_empty() {
                        return truncate_words(&format!("Table: {}", headers.join(" | ")), 68);
                    }
                }
            }
        }
        if !self.ink_strokes.is_empty() {
            return format!("{} ink stroke(s)", self.ink_strokes.len());
        }
        "Empty page".to_string()
    }

    pub fn matches_query(&self, query_lower: &str) -> bool {
        if query_lower.is_empty() {
            return true;
        }
        if self.title.to_lowercase().contains(query_lower) {
            return true;
        }
        if self.tags.iter().any(|t| t.to_lowercase().contains(query_lower)) {
            return true;
        }
        for block in &self.blocks {
            if block.matches_query(query_lower) {
                return true;
            }
        }
        false
    }

    pub fn next_block_y(&self) -> f32 {
        self.blocks
            .iter()
            .map(|b| b.y + b.estimated_height())
            .fold(24.0_f32, f32::max)
            + 18.0
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum TextStyle {
    Heading1,
    Heading2,
    Heading3,
    Body,
    Quote,
    Code,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TodoItem {
    pub text: String,
    pub done: bool,
}

impl TodoItem {
    pub fn new(text: impl Into<String>, done: bool) -> Self {
        Self {
            text: text.into(),
            done,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum BlockKind {
    Text {
        text: String,
        style: TextStyle,
        #[serde(default)]
        bold: bool,
        #[serde(default)]
        italic: bool,
        #[serde(default)]
        color: Option<String>,
    },
    Todo {
        items: Vec<TodoItem>,
    },
    BulletList {
        items: Vec<String>,
    },
    Table {
        headers: Vec<String>,
        rows: Vec<Vec<String>>,
    },
    Callout {
        label: String,
        text: String,
        accent: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NoteBlock {
    pub id: Uuid,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub kind: BlockKind,
}

impl NoteBlock {
    pub fn text(x: f32, y: f32, width: f32, text: impl Into<String>, style: TextStyle) -> Self {
        Self {
            id: Uuid::new_v4(),
            x,
            y,
            width,
            kind: BlockKind::Text {
                text: text.into(),
                style,
                bold: false,
                italic: false,
                color: None,
            },
        }
    }

    pub fn heading(x: f32, y: f32, width: f32, text: impl Into<String>, style: TextStyle) -> Self {
        Self {
            id: Uuid::new_v4(),
            x,
            y,
            width,
            kind: BlockKind::Text {
                text: text.into(),
                style,
                bold: true,
                italic: false,
                color: None,
            },
        }
    }

    pub fn todo(x: f32, y: f32, width: f32, items: Vec<TodoItem>) -> Self {
        Self {
            id: Uuid::new_v4(),
            x,
            y,
            width,
            kind: BlockKind::Todo { items },
        }
    }

    pub fn bullets(x: f32, y: f32, width: f32, items: Vec<String>) -> Self {
        Self {
            id: Uuid::new_v4(),
            x,
            y,
            width,
            kind: BlockKind::BulletList { items },
        }
    }

    pub fn table(x: f32, y: f32, width: f32, headers: Vec<String>, rows: Vec<Vec<String>>) -> Self {
        Self {
            id: Uuid::new_v4(),
            x,
            y,
            width,
            kind: BlockKind::Table { headers, rows },
        }
    }

    pub fn callout(
        x: f32,
        y: f32,
        width: f32,
        label: impl Into<String>,
        text: impl Into<String>,
        accent: impl Into<String>,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            x,
            y,
            width,
            kind: BlockKind::Callout {
                label: label.into(),
                text: text.into(),
                accent: accent.into(),
            },
        }
    }

    pub fn estimated_height(&self) -> f32 {
        match &self.kind {
            BlockKind::Text { text, style, .. } => {
                let line_h = match style {
                    TextStyle::Heading1 => 34.0,
                    TextStyle::Heading2 => 28.0,
                    TextStyle::Heading3 => 24.0,
                    _ => 20.0,
                };
                let lines = text.lines().count().max(1) as f32;
                (lines * line_h + 28.0).max(48.0)
            }
            BlockKind::Todo { items } => (items.len().max(1) as f32 * 26.0 + 36.0).max(62.0),
            BlockKind::BulletList { items } => (items.len().max(1) as f32 * 24.0 + 36.0).max(60.0),
            BlockKind::Table { rows, .. } => ((rows.len() + 1) as f32 * 28.0 + 32.0).max(84.0),
            BlockKind::Callout { text, .. } => {
                let lines = text.lines().count().max(2) as f32;
                (lines * 20.0 + 52.0).max(84.0)
            }
        }
    }

    pub fn matches_query(&self, query_lower: &str) -> bool {
        match &self.kind {
            BlockKind::Text { text, .. } => text.to_lowercase().contains(query_lower),
            BlockKind::Todo { items } => {
                items.iter().any(|i| i.text.to_lowercase().contains(query_lower))
            }
            BlockKind::BulletList { items } => {
                items.iter().any(|i| i.to_lowercase().contains(query_lower))
            }
            BlockKind::Table { headers, rows } => {
                headers.iter().any(|h| h.to_lowercase().contains(query_lower))
                    || rows.iter().any(|r| r.iter().any(|c| c.to_lowercase().contains(query_lower)))
            }
            BlockKind::Callout { label, text, .. } => {
                label.to_lowercase().contains(query_lower)
                    || text.to_lowercase().contains(query_lower)
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InkStroke {
    pub id: Uuid,
    pub color: String,
    pub width: f32,
    pub highlighter: bool,
    pub points: Vec<[f32; 2]>,
}

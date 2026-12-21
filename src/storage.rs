use crate::model::{BlockKind, Page, TextStyle, Workspace};
use chrono::Utc;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub fn default_data_dir() -> PathBuf {
    if let Ok(override_dir) = std::env::var("RUSTNOTE_DATA_DIR") {
        let trimmed = override_dir.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        #[cfg(target_os = "macos")]
        {
            return PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join("RustNote");
        }
        #[cfg(target_os = "linux")]
        {
            if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
                if !xdg.trim().is_empty() {
                    return PathBuf::from(xdg).join("rustnote");
                }
            }
            return PathBuf::from(home).join(".local").join("share").join("rustnote");
        }
        #[cfg(not(any(target_os = "macos", target_os = "linux")))]
        {
            return PathBuf::from(home).join(".rustnote");
        }
    }
    PathBuf::from(".rustnote")
}

pub fn workspace_path(dir: &Path) -> PathBuf {
    dir.join("workspace.rustnote.json")
}

pub fn load_workspace(dir: &Path) -> Workspace {
    let path = workspace_path(dir);
    if let Ok(raw) = fs::read_to_string(&path) {
        if let Ok(mut ws) = serde_json::from_str::<Workspace>(&raw) {
            ws.ensure_non_empty();
            return ws;
        }
    }
    let ws = Workspace::new_starter();
    let _ = save_workspace(dir, &ws);
    ws
}

pub fn save_workspace(dir: &Path, ws: &Workspace) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let path = workspace_path(dir);
    let tmp = dir.join("workspace.rustnote.json.tmp");
    let mut copy = ws.clone();
    copy.updated_at = Utc::now();
    let json = serde_json::to_string_pretty(&copy)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    fs::write(&tmp, json)?;
    fs::rename(&tmp, &path)?;
    Ok(())
}

/// Export a single page to clean Markdown.
pub fn page_to_markdown(page: &Page) -> String {
    let mut out = String::new();
    out.push_str(&format!("# {}\n\n", page.title));
    if !page.tags.is_empty() {
        out.push_str(&format!("Tags: {}\n\n", page.tags.join(", ")));
    }
    for block in &page.blocks {
        match &block.kind {
            BlockKind::Text { text, style, .. } => match style {
                TextStyle::Heading1 => out.push_str(&format!("# {}\n\n", text.trim())),
                TextStyle::Heading2 => out.push_str(&format!("## {}\n\n", text.trim())),
                TextStyle::Heading3 => out.push_str(&format!("### {}\n\n", text.trim())),
                TextStyle::Quote => {
                    for line in text.lines() {
                        out.push_str(&format!("> {}\n", line));
                    }
                    out.push('\n');
                }
                TextStyle::Code => {
                    out.push_str(&format!("```\n{}\n```\n\n", text));
                }
                TextStyle::Body => out.push_str(&format!("{}\n\n", text.trim())),
            },
            BlockKind::Todo { items } => {
                for item in items {
                    let box_char = if item.done { "x" } else { " " };
                    out.push_str(&format!("- [{}] {}\n", box_char, item.text));
                }
                out.push('\n');
            }
            BlockKind::BulletList { items } => {
                for item in items {
                    out.push_str(&format!("- {}\n", item));
                }
                out.push('\n');
            }
            BlockKind::Table { headers, rows } => {
                if !headers.is_empty() {
                    out.push_str(&format!("| {} |\n", headers.join(" | ")));
                    let sep = headers.iter().map(|_| "---").collect::<Vec<_>>().join(" | ");
                    out.push_str(&format!("| {} |\n", sep));
                }
                for row in rows {
                    out.push_str(&format!("| {} |\n", row.join(" | ")));
                }
                out.push('\n');
            }
            BlockKind::Callout { label, text, .. } => {
                out.push_str(&format!("> **{}**: {}\n\n", label, text));
            }
        }
    }
    out
}

/// Export the entire workspace as a nested folder of Markdown files.
pub fn export_workspace_markdown(ws: &Workspace, target_dir: &Path) -> io::Result<usize> {
    fs::create_dir_all(target_dir)?;
    let mut count = 0usize;
    for nb in &ws.notebooks {
        let nb_dir = target_dir.join(sanitize_filename(&nb.name));
        fs::create_dir_all(&nb_dir)?;
        for sec in &nb.sections {
            let sec_dir = nb_dir.join(sanitize_filename(&sec.name));
            fs::create_dir_all(&sec_dir)?;
            for (idx, page) in sec.pages.iter().enumerate() {
                let name = format!("{:02}-{}.md", idx + 1, sanitize_filename(&page.title));
                fs::write(sec_dir.join(name), page_to_markdown(page))?;
                count += 1;
            }
        }
    }
    Ok(count)
}

pub fn sanitize_filename(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' || c == ' ' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = cleaned.trim().trim_matches('.');
    if trimmed.is_empty() {
        "untitled".to_string()
    } else {
        trimmed.chars().take(64).collect()
    }
}

use crate::model::{
    BlockKind, ImportSource, NoteBlock, Notebook, Page, PageBackground, Section, TextStyle,
    TodoItem, SECTION_COLORS,
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Read};
use std::path::Path;
use std::process::{Command, Stdio};
use uuid::Uuid;

/// MS-ONESTORE section file header GUID (little-endian bytes of {7B5C52E4-D88C-4DA7-AEB1-5378D02996D3}).
const ONE_FILE_MAGIC: [u8; 16] = [
    0xE4, 0x52, 0x5C, 0x7B, 0x8C, 0xD8, 0xA7, 0x4D,
    0xAE, 0xB1, 0x53, 0x78, 0xD0, 0x29, 0x96, 0xD3,
];

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TransferReport {
    pub notebook_name: String,
    pub sections_created: usize,
    pub pages_imported: usize,
    pub blocks_created: usize,
    pub skipped_files: Vec<String>,
    pub warnings: Vec<String>,
}

impl TransferReport {
    pub fn summary(&self) -> String {
        format!(
            "Imported '{}' — {} section(s), {} page(s), {} block(s), {} skipped, {} warning(s)",
            self.notebook_name,
            self.sections_created,
            self.pages_imported,
            self.blocks_created,
            self.skipped_files.len(),
            self.warnings.len()
        )
    }
}

/// Transfer a file (`.one`, `.html`, `.htm`, `.mht`, `.mhtml`, `.docx`, `.md`, `.txt`, `.zip`)
/// or an entire exported folder hierarchy into a new RustNote `Notebook`.
pub fn import_path(path: &Path, notebook_name_override: Option<&str>) -> io::Result<(Notebook, TransferReport)> {
    if !path.exists() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("Path does not exist: {}", path.display()),
        ));
    }

    let default_name = path
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("Imported from OneNote");
    let nb_name = notebook_name_override
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(default_name)
        .to_string();

    let mut report = TransferReport {
        notebook_name: nb_name.clone(),
        ..Default::default()
    };

    let mut sections_map: BTreeMap<String, Vec<Page>> = BTreeMap::new();

    if path.is_dir() {
        collect_dir(path, path, 0, &mut sections_map, &mut report)?;
    } else if is_ext(path, &["zip"]) {
        import_zip(path, &mut sections_map, &mut report)?;
    } else if is_ext(path, &["onepkg"]) {
        // .onepkg archives can be ZIP-compatible in some exports; try reading as zip first, else explain clearly.
        if let Err(_) = import_zip(path, &mut sections_map, &mut report) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "This .onepkg file uses Microsoft's proprietary cabinet format. Open it in OneNote and export pages/sections as HTML, MHT, DOCX, or individual .one files.",
            ));
        }
    } else {
        let section_name = path
            .parent()
            .and_then(|p| p.file_name())
            .and_then(|s| s.to_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("Imported Notes")
            .to_string();
        if let Some(page) = import_single_file(path, &mut report) {
            sections_map.entry(section_name).or_default().push(page);
        }
    }

    let now = Utc::now();
    let mut sections = Vec::new();
    for (idx, (sec_name, pages)) in sections_map.into_iter().enumerate() {
        if pages.is_empty() {
            continue;
        }
        report.blocks_created += pages.iter().map(|p| p.blocks.len()).sum::<usize>();
        report.pages_imported += pages.len();
        sections.push(Section {
            id: Uuid::new_v4(),
            name: sec_name,
            color: SECTION_COLORS[idx % SECTION_COLORS.len()].to_string(),
            pages,
            created_at: now,
            updated_at: now,
        });
    }

    if sections.is_empty() {
        report.warnings.push(
            "No supported note files were found (.one, .html, .htm, .mht, .mhtml, .docx, .md, .txt, .zip)."
                .to_string(),
        );
    }

    report.sections_created = sections.len();

    let notebook = Notebook {
        id: Uuid::new_v4(),
        name: nb_name,
        color: "#4F46E5".to_string(),
        sections,
        created_at: now,
        updated_at: now,
    };

    Ok((notebook, report))
}

fn collect_dir(
    root: &Path,
    dir: &Path,
    depth: usize,
    sections_map: &mut BTreeMap<String, Vec<Page>>,
    report: &mut TransferReport,
) -> io::Result<()> {
    if depth > 32 {
        report.warnings.push(format!("Skipped deeply nested folder: {}", dir.display()));
        return Ok(());
    }
    let mut entries: Vec<_> = fs::read_dir(dir)?.filter_map(|e| e.ok()).collect();
    entries.sort_by_key(|e| e.file_name());

    for entry in entries {
        let p = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') || name == "__MACOSX" {
            continue;
        }
        // Skip symlinks to prevent directory cycles.
        if let Ok(meta) = fs::symlink_metadata(&p) {
            if meta.file_type().is_symlink() {
                continue;
            }
        }
        if p.is_dir() {
            collect_dir(root, &p, depth + 1, sections_map, report)?;
        } else if is_ext(&p, &["zip"]) {
            if let Err(e) = import_zip(&p, sections_map, report) {
                report.warnings.push(format!("Failed reading zip {}: {e}", p.display()));
            }
        } else {
            let rel_parent = p
                .parent()
                .and_then(|parent| parent.strip_prefix(root).ok())
                .and_then(|rel| rel.components().next())
                .and_then(|c| c.as_os_str().to_str())
                .filter(|s| !s.is_empty())
                .unwrap_or("Imported Notes")
                .to_string();
            if let Some(page) = import_single_file(&p, report) {
                sections_map.entry(rel_parent).or_default().push(page);
            }
        }
    }
    Ok(())
}

fn import_zip(
    zip_path: &Path,
    sections_map: &mut BTreeMap<String, Vec<Page>>,
    report: &mut TransferReport,
) -> io::Result<()> {
    let file = fs::File::open(zip_path)?;
    let mut archive = zip::ZipArchive::new(file)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?;

    for i in 0..archive.len() {
        let entry = archive
            .by_index(i)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?;
        if entry.is_dir() {
            continue;
        }
        let name = entry.name().to_string();
        if name.contains("__MACOSX/") || name.starts_with('.') || name.contains("/.") {
            continue;
        }
        let mut bytes = Vec::new();
        const MAX_ZIP_ENTRY_BYTES: u64 = 64 * 1024 * 1024;
        if entry.size() > MAX_ZIP_ENTRY_BYTES {
            report.warnings.push(format!("Skipped oversized zip entry (>64 MB): {name}"));
            continue;
        }
        entry.take(MAX_ZIP_ENTRY_BYTES + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 > MAX_ZIP_ENTRY_BYTES {
            report.warnings.push(format!("Skipped oversized zip entry (>64 MB): {name}"));
            continue;
        }

        let virtual_path = Path::new(&name);
        let section_name = virtual_path
            .parent()
            .and_then(|p| p.components().next())
            .and_then(|c| c.as_os_str().to_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("Imported Zip")
            .to_string();

        if let Some(page) = import_bytes(virtual_path, &bytes, &name, report) {
            sections_map.entry(section_name).or_default().push(page);
        }
    }
    Ok(())
}

fn import_single_file(path: &Path, report: &mut TransferReport) -> Option<Page> {
    let bytes = match fs::read(path) {
        Ok(b) => b,
        Err(e) => {
            report.warnings.push(format!("Could not read {}: {e}", path.display()));
            return None;
        }
    };
    let origin = path.display().to_string();
    import_bytes(path, &bytes, &origin, report)
}

pub fn import_bytes(
    path: &Path,
    bytes: &[u8],
    origin: &str,
    report: &mut TransferReport,
) -> Option<Page> {
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("Imported Page");

    if is_ext(path, &["html", "htm"]) {
        let html = String::from_utf8_lossy(bytes);
        return Some(parse_onenote_html(&html, stem, origin, "OneNote HTML"));
    }
    if is_ext(path, &["mht", "mhtml"]) {
        let mht = String::from_utf8_lossy(bytes);
        let html = extract_html_from_mht(&mht);
        return Some(parse_onenote_html(&html, stem, origin, "OneNote MHT"));
    }
    if is_ext(path, &["one"]) {
        match parse_one_binary(bytes, stem, origin) {
            Ok((page, warnings)) => {
                report.warnings.extend(warnings);
                return Some(page);
            }
            Err(msg) => {
                report.warnings.push(format!("{origin}: {msg}"));
                return None;
            }
        }
    }
    if is_ext(path, &["docx"]) {
        match parse_docx_bytes(bytes, stem, origin) {
            Ok(page) => return Some(page),
            Err(msg) => {
                report.warnings.push(format!("{origin}: {msg}"));
                return None;
            }
        }
    }
    if is_ext(path, &["md", "markdown"]) {
        let text = String::from_utf8_lossy(bytes);
        return Some(parse_markdown(&text, stem, origin, "Markdown"));
    }
    if is_ext(path, &["txt"]) {
        let text = String::from_utf8_lossy(bytes);
        return Some(parse_plain_text(&text, stem, origin));
    }

    report.skipped_files.push(origin.to_string());
    None
}

fn is_ext(path: &Path, exts: &[&str]) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| exts.iter().any(|x| e.eq_ignore_ascii_case(x)))
        .unwrap_or(false)
}

/// Generates a realistic OneNote HTML export in memory and imports it as a demo notebook.
pub fn import_demo_sample() -> (Notebook, TransferReport) {
    let sample_html_1 = r#"<!DOCTYPE html>
<html><head><title>Weekly Planning (from OneNote)</title></head>
<body>
<h1>Weekly Planning</h1>
<p>Migrated automatically from OneNote HTML export into native RustNote blocks.</p>
<h2>Top Priorities</h2>
<ul>
<li>☐ Review Q1 roadmap slides</li>
<li>☑ Export architecture notes from OneNote</li>
<li>☐ Test Touch Bar ink &amp; highlighter tools</li>
</ul>
<table>
<tr><th>Task</th><th>Priority</th><th>Due</th></tr>
<tr><td>Design Review</td><td>High</td><td>Tuesday</td></tr>
<tr><td>Release Notes</td><td>Medium</td><td>Friday</td></tr>
</table>
</body></html>"#;

    let sample_html_2 = r#"<!DOCTYPE html>
<html><head><title>API Architecture Notes</title></head>
<body>
<h1>API Architecture Notes</h1>
<p>Local-first storage uses atomic JSON writes so notes are never corrupted on crash.</p>
<pre>GET /v1.0/me/onenote/notebooks
GET /v1.0/me/onenote/pages/{id}/content</pre>
<h2>Follow-ups</h2>
<ul>
<li>☐ Benchmark full-text search on 10,000 pages</li>
<li>☐ Export weekly Markdown backup</li>
</ul>
</body></html>"#;

    let now = Utc::now();
    let page1 = parse_onenote_html(sample_html_1, "Weekly Planning", "demo://Weekly Planning.html", "OneNote Demo");
    let page2 = parse_onenote_html(sample_html_2, "API Architecture Notes", "demo://API Architecture Notes.html", "OneNote Demo");
    let blocks_count = page1.blocks.len() + page2.blocks.len();

    let nb = Notebook {
        id: Uuid::new_v4(),
        name: "OneNote Import (Demo)".to_string(),
        color: "#0D9488".to_string(),
        created_at: now,
        updated_at: now,
        sections: vec![
            Section {
                id: Uuid::new_v4(),
                name: "Planning".to_string(),
                color: "#7719AA".to_string(),
                pages: vec![page1],
                created_at: now,
                updated_at: now,
            },
            Section {
                id: Uuid::new_v4(),
                name: "Engineering".to_string(),
                color: "#2563EB".to_string(),
                pages: vec![page2],
                created_at: now,
                updated_at: now,
            },
        ],
    };

    let report = TransferReport {
        notebook_name: nb.name.clone(),
        sections_created: 2,
        pages_imported: 2,
        blocks_created: blocks_count,
        skipped_files: Vec::new(),
        warnings: Vec::new(),
    };
    (nb, report)
}

// ---------------------------------------------------------------------------
// OneNote HTML / MHT parser
// ---------------------------------------------------------------------------

pub fn extract_html_from_mht(mht: &str) -> String {
    let start = if let Some(idx) = find_case_insensitive(mht, "<html") {
        idx
    } else if let Some(idx) = find_case_insensitive(mht, "<!doctype html") {
        idx
    } else {
        return mht.to_string();
    };
    let slice = &mht[start..];
    let slice = if let Some(end_idx) = find_case_insensitive(slice, "</html>") {
        &slice[..end_idx + 7]
    } else {
        slice
    };
    decode_quoted_printable(slice)
}

fn decode_quoted_printable(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'=' && i + 1 < bytes.len() {
            if bytes[i + 1] == b'\n' {
                i += 2;
                continue;
            }
            if bytes[i + 1] == b'\r' && i + 2 < bytes.len() && bytes[i + 2] == b'\n' {
                i += 3;
                continue;
            }
            if i + 2 < bytes.len() {
                if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                    out.push((hi << 4) | lo);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

pub fn parse_onenote_html(html: &str, fallback_title: &str, origin: &str, format: &str) -> Page {
    let cleaned = strip_tag_block(&strip_tag_block(html, "script"), "style");
    let title = extract_tag_inner(&cleaned, "title")
        .map(|t| decode_html_entities(&strip_html_tags(&t)).trim().to_string())
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| fallback_title.to_string());

    let mut blocks = Vec::new();
    let mut y = 24.0_f32;
    let body = extract_tag_inner(&cleaned, "body").unwrap_or_else(|| cleaned.clone());

    let mut cursor = body.as_str();
    while !cursor.is_empty() {
        let Some(lt) = cursor.find('<') else {
            let text = normalize_whitespace(&decode_html_entities(cursor));
            if !text.is_empty() {
                blocks.push(NoteBlock::text(40.0, y, 640.0, text, TextStyle::Body));
            }
            break;
        };

        let before = normalize_whitespace(&decode_html_entities(&cursor[..lt]));
        if !before.is_empty() {
            let b = NoteBlock::text(40.0, y, 640.0, before, TextStyle::Body);
            y += b.estimated_height() + 14.0;
            blocks.push(b);
        }

        let after_lt = &cursor[lt + 1..];
        let Some(gt) = after_lt.find('>') else {
            break;
        };
        let tag_header = after_lt[..gt].trim();
        let rest = &after_lt[gt + 1..];
        let tag_name = tag_header
            .split_whitespace()
            .next()
            .unwrap_or("")
            .trim_start_matches('/')
            .to_lowercase();

        if tag_header.starts_with('/') || tag_header.ends_with('/') {
            cursor = rest;
            continue;
        }

        let close_needle = format!("</{tag_name}");
        if matches!(
            tag_name.as_str(),
            "h1" | "h2" | "h3" | "p" | "pre" | "blockquote" | "ul" | "ol" | "table"
        ) {
            if let Some(close_rel) = find_case_insensitive(rest, &close_needle) {
                let inner = &rest[..close_rel];
                let after_close = rest[close_rel..]
                    .find('>')
                    .map(|g| &rest[close_rel + g + 1..])
                    .unwrap_or("");

                match tag_name.as_str() {
                    "h1" | "h2" | "h3" => {
                        let txt = normalize_whitespace(&decode_html_entities(&strip_html_tags(inner)));
                        if !txt.is_empty() {
                            let style = match tag_name.as_str() {
                                "h1" => TextStyle::Heading1,
                                "h2" => TextStyle::Heading2,
                                _ => TextStyle::Heading3,
                            };
                            let b = NoteBlock::heading(40.0, y, 640.0, txt, style);
                            y += b.estimated_height() + 12.0;
                            blocks.push(b);
                        }
                    }
                    "p" => {
                        let with_nl = replace_br_with_newline(inner);
                        let txt = decode_html_entities(&strip_html_tags(&with_nl)).trim().to_string();
                        if !txt.is_empty() {
                            let b = NoteBlock::text(40.0, y, 640.0, txt, TextStyle::Body);
                            y += b.estimated_height() + 12.0;
                            blocks.push(b);
                        }
                    }
                    "pre" => {
                        let txt = decode_html_entities(&strip_html_tags(inner)).trim().to_string();
                        if !txt.is_empty() {
                            let b = NoteBlock::text(40.0, y, 640.0, txt, TextStyle::Code);
                            y += b.estimated_height() + 12.0;
                            blocks.push(b);
                        }
                    }
                    "blockquote" => {
                        let txt = normalize_whitespace(&decode_html_entities(&strip_html_tags(inner)));
                        if !txt.is_empty() {
                            let b = NoteBlock::text(40.0, y, 640.0, txt, TextStyle::Quote);
                            y += b.estimated_height() + 12.0;
                            blocks.push(b);
                        }
                    }
                    "ul" | "ol" => {
                        let items = extract_all_tag_inner(inner, "li");
                        let mut todos = Vec::new();
                        let mut bullets = Vec::new();
                        for raw_item in items {
                            let clean = normalize_whitespace(&decode_html_entities(&strip_html_tags(&raw_item)));
                            if clean.is_empty() {
                                continue;
                            }
                            if let Some(rest_txt) = clean.strip_prefix('☐').or_else(|| clean.strip_prefix("[ ]")) {
                                todos.push(TodoItem::new(rest_txt.trim(), false));
                            } else if let Some(rest_txt) = clean
                                .strip_prefix('☑')
                                .or_else(|| clean.strip_prefix('✓'))
                                .or_else(|| clean.strip_prefix("[x]"))
                                .or_else(|| clean.strip_prefix("[X]"))
                            {
                                todos.push(TodoItem::new(rest_txt.trim(), true));
                            } else {
                                bullets.push(clean);
                            }
                        }
                        if !todos.is_empty() {
                            let b = NoteBlock::todo(40.0, y, 640.0, todos);
                            y += b.estimated_height() + 12.0;
                            blocks.push(b);
                        }
                        if !bullets.is_empty() {
                            let b = NoteBlock::bullets(40.0, y, 640.0, bullets);
                            y += b.estimated_height() + 12.0;
                            blocks.push(b);
                        }
                    }
                    "table" => {
                        let trs = extract_all_tag_inner(inner, "tr");
                        let mut headers = Vec::new();
                        let mut rows = Vec::new();
                        for tr in trs {
                            let ths = extract_all_tag_inner(&tr, "th");
                            if !ths.is_empty() && headers.is_empty() {
                                headers = ths
                                    .into_iter()
                                    .map(|c| normalize_whitespace(&decode_html_entities(&strip_html_tags(&c))))
                                    .collect();
                                continue;
                            }
                            let tds = extract_all_tag_inner(&tr, "td");
                            if !tds.is_empty() {
                                rows.push(
                                    tds.into_iter()
                                        .map(|c| normalize_whitespace(&decode_html_entities(&strip_html_tags(&c))))
                                        .collect(),
                                );
                            }
                        }
                        if !headers.is_empty() || !rows.is_empty() {
                            let b = NoteBlock::table(40.0, y, 640.0, headers, rows);
                            y += b.estimated_height() + 14.0;
                            blocks.push(b);
                        }
                    }
                    _ => {}
                }
                cursor = after_close;
                continue;
            }
        }
        cursor = rest;
    }

    if blocks.is_empty() {
        let fallback = normalize_whitespace(&decode_html_entities(&strip_html_tags(&body)));
        blocks.push(NoteBlock::text(40.0, 28.0, 640.0, fallback, TextStyle::Body));
    }

    let now = Utc::now();
    Page {
        id: Uuid::new_v4(),
        title,
        created_at: now,
        updated_at: now,
        tags: vec!["imported".to_string(), "onenote".to_string()],
        pinned: false,
        background: PageBackground::Ruled,
        blocks,
        ink_strokes: Vec::new(),
        source: Some(ImportSource {
            format: format.to_string(),
            origin: origin.to_string(),
            imported_at: now,
        }),
    }
}

// ---------------------------------------------------------------------------
// OneNote .one binary extractor (MS-ONESTORE best-effort text recovery)
// ---------------------------------------------------------------------------

pub fn parse_one_binary(bytes: &[u8], fallback_title: &str, origin: &str) -> Result<(Page, Vec<String>), String> {
    if bytes.is_empty() {
        return Err("Empty .one file".to_string());
    }
    let mut warnings = Vec::new();
    let has_magic = bytes.len() >= 16 && bytes[..16] == ONE_FILE_MAGIC;
    if !has_magic {
        warnings.push(format!(
            "{origin}: File does not start with standard MS-ONESTORE header magic; attempting best-effort text recovery."
        ));
    }

    // Check for password/encryption markers
    let ascii_lower = String::from_utf8_lossy(&bytes[..bytes.len().min(4096)]).to_lowercase();
    if ascii_lower.contains("encrypted") && !has_magic {
        return Err("Section appears encrypted; unlock in OneNote and export as HTML or PDF first.".to_string());
    }

    // Extract readable UTF-16LE runs (OneNote stores most rich text as UTF-16LE)
    let mut snippets = extract_utf16le_strings(bytes, 4);
    if snippets.is_empty() {
        snippets = extract_ascii_strings(bytes, 6);
    }

    // Filter obvious binary noise / XML schema URIs / GUIDs
    let filtered: Vec<String> = snippets
        .into_iter()
        .filter(|s| {
            let t = s.trim();
            t.len() >= 3
                && !t.starts_with("http://schemas.")
                && !t.starts_with("{")
                && !t.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
                && t.chars().any(|c| c.is_alphabetic())
        })
        .take(200)
        .collect();

    if filtered.is_empty() {
        return Err("No readable text found in .one section (it may be password-protected or ink-only). Export as HTML/MHT from OneNote for full fidelity.".to_string());
    }

    warnings.push(format!(
        "{origin}: Extracted {} text run(s) from binary .one file. For complete formatting/images, export as HTML/MHT or use Microsoft Graph import.",
        filtered.len()
    ));

    let title = filtered
        .first()
        .filter(|s| s.len() <= 72)
        .cloned()
        .unwrap_or_else(|| fallback_title.to_string());

    let mut blocks = vec![NoteBlock::heading(40.0, 24.0, 640.0, &title, TextStyle::Heading1)];
    let body = filtered.join("\n\n");
    blocks.push(NoteBlock::text(40.0, 86.0, 640.0, body, TextStyle::Body));

    let now = Utc::now();
    Ok((
        Page {
            id: Uuid::new_v4(),
            title,
            created_at: now,
            updated_at: now,
            tags: vec!["imported".to_string(), "one-binary".to_string()],
            pinned: false,
            background: PageBackground::Ruled,
            blocks,
            ink_strokes: Vec::new(),
            source: Some(ImportSource {
                format: "OneNote .one (best-effort)".to_string(),
                origin: origin.to_string(),
                imported_at: now,
            }),
        },
        warnings,
    ))
}

fn extract_utf16le_strings(bytes: &[u8], min_chars: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = Vec::new();
    let mut i = 0;
    while i + 1 < bytes.len() {
        let code = u16::from_le_bytes([bytes[i], bytes[i + 1]]);
        let ch = char::from_u32(code as u32);
        let ok = matches!(ch, Some(c) if (c.is_ascii_graphic() || c == ' ' || c == '\t' || (c.is_alphanumeric() && code < 0x2000)));
        if ok {
            cur.push(ch.unwrap());
        } else {
            if cur.len() >= min_chars {
                let s: String = cur.iter().collect();
                let t = s.trim();
                if !t.is_empty() && !out.last().map(|l: &String| l == t).unwrap_or(false) {
                    out.push(t.to_string());
                }
            }
            cur.clear();
        }
        i += 2;
    }
    if cur.len() >= min_chars {
        let s: String = cur.iter().collect();
        let t = s.trim();
        if !t.is_empty() {
            out.push(t.to_string());
        }
    }
    out
}

fn extract_ascii_strings(bytes: &[u8], min_chars: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for &b in bytes {
        if (0x20..=0x7E).contains(&b) {
            cur.push(b as char);
        } else {
            if cur.len() >= min_chars {
                out.push(cur.trim().to_string());
            }
            cur.clear();
        }
    }
    if cur.len() >= min_chars {
        out.push(cur.trim().to_string());
    }
    out
}

// ---------------------------------------------------------------------------
// .docx OOXML parser
// ---------------------------------------------------------------------------

pub fn parse_docx_bytes(bytes: &[u8], fallback_title: &str, origin: &str) -> Result<Page, String> {
    let reader = io::Cursor::new(bytes);
    let mut archive = zip::ZipArchive::new(reader).map_err(|e| format!("Invalid .docx archive: {e}"))?;
    let mut xml = String::new();
    archive
        .by_name("word/document.xml")
        .map_err(|_| "Missing word/document.xml inside .docx".to_string())?
        .read_to_string(&mut xml)
        .map_err(|e| format!("Failed reading document.xml: {e}"))?;

    let mut paragraphs = Vec::new();
    for p_inner in extract_all_tag_inner(&xml, "w:p") {
        let texts = extract_all_tag_inner(&p_inner, "w:t");
        let combined = decode_html_entities(&texts.join(""));
        let trimmed = combined.trim();
        if !trimmed.is_empty() {
            let is_heading = p_inner.contains("Heading1") || p_inner.contains("Heading2");
            paragraphs.push((trimmed.to_string(), is_heading));
        }
    }

    let title = paragraphs
        .first()
        .map(|(t, _)| t.chars().take(72).collect::<String>())
        .unwrap_or_else(|| fallback_title.to_string());

    let mut blocks = Vec::new();
    let mut y = 24.0_f32;
    for (text, is_heading) in paragraphs {
        let b = if is_heading {
            NoteBlock::heading(40.0, y, 640.0, text, TextStyle::Heading2)
        } else {
            NoteBlock::text(40.0, y, 640.0, text, TextStyle::Body)
        };
        y += b.estimated_height() + 10.0;
        blocks.push(b);
    }

    if blocks.is_empty() {
        blocks.push(NoteBlock::text(40.0, 28.0, 640.0, "", TextStyle::Body));
    }

    let now = Utc::now();
    Ok(Page {
        id: Uuid::new_v4(),
        title,
        created_at: now,
        updated_at: now,
        tags: vec!["imported".to_string(), "docx".to_string()],
        pinned: false,
        background: PageBackground::Ruled,
        blocks,
        ink_strokes: Vec::new(),
        source: Some(ImportSource {
            format: "OneNote DOCX Export".to_string(),
            origin: origin.to_string(),
            imported_at: now,
        }),
    })
}

// ---------------------------------------------------------------------------
// Markdown & plain text parsers
// ---------------------------------------------------------------------------

pub fn parse_markdown(md: &str, fallback_title: &str, origin: &str, format: &str) -> Page {
    let mut title = fallback_title.to_string();
    let mut title_set = false;
    let mut blocks = Vec::new();
    let mut y = 24.0_f32;
    let mut todos = Vec::new();
    let mut bullets = Vec::new();
    let mut para_buf = Vec::new();
    let mut in_code = false;
    let mut code_buf = Vec::new();

    let flush_lists = |todos: &mut Vec<TodoItem>,
                       bullets: &mut Vec<String>,
                       para: &mut Vec<String>,
                       blocks: &mut Vec<NoteBlock>,
                       y: &mut f32| {
        if !para.is_empty() {
            let b = NoteBlock::text(40.0, *y, 640.0, para.join("\n"), TextStyle::Body);
            *y += b.estimated_height() + 12.0;
            blocks.push(b);
            para.clear();
        }
        if !todos.is_empty() {
            let b = NoteBlock::todo(40.0, *y, 640.0, std::mem::take(todos));
            *y += b.estimated_height() + 12.0;
            blocks.push(b);
        }
        if !bullets.is_empty() {
            let b = NoteBlock::bullets(40.0, *y, 640.0, std::mem::take(bullets));
            *y += b.estimated_height() + 12.0;
            blocks.push(b);
        }
    };

    for line in md.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") {
            if in_code {
                let b = NoteBlock::text(40.0, y, 640.0, code_buf.join("\n"), TextStyle::Code);
                y += b.estimated_height() + 12.0;
                blocks.push(b);
                code_buf.clear();
                in_code = false;
            } else {
                flush_lists(&mut todos, &mut bullets, &mut para_buf, &mut blocks, &mut y);
                in_code = true;
            }
            continue;
        }
        if in_code {
            code_buf.push(line.to_string());
            continue;
        }
        if trimmed.is_empty() {
            flush_lists(&mut todos, &mut bullets, &mut para_buf, &mut blocks, &mut y);
            continue;
        }
        if let Some(h) = trimmed.strip_prefix("# ") {
            flush_lists(&mut todos, &mut bullets, &mut para_buf, &mut blocks, &mut y);
            if !title_set {
                title = h.trim().to_string();
                title_set = true;
            }
            let b = NoteBlock::heading(40.0, y, 640.0, h.trim(), TextStyle::Heading1);
            y += b.estimated_height() + 12.0;
            blocks.push(b);
        } else if let Some(h) = trimmed.strip_prefix("## ") {
            flush_lists(&mut todos, &mut bullets, &mut para_buf, &mut blocks, &mut y);
            let b = NoteBlock::heading(40.0, y, 640.0, h.trim(), TextStyle::Heading2);
            y += b.estimated_height() + 10.0;
            blocks.push(b);
        } else if let Some(h) = trimmed.strip_prefix("### ") {
            flush_lists(&mut todos, &mut bullets, &mut para_buf, &mut blocks, &mut y);
            let b = NoteBlock::heading(40.0, y, 640.0, h.trim(), TextStyle::Heading3);
            y += b.estimated_height() + 10.0;
            blocks.push(b);
        } else if let Some(rest) = trimmed.strip_prefix("- [ ] ").or_else(|| trimmed.strip_prefix("* [ ] ")) {
            todos.push(TodoItem::new(rest.trim(), false));
        } else if let Some(rest) = trimmed
            .strip_prefix("- [x] ")
            .or_else(|| trimmed.strip_prefix("- [X] "))
            .or_else(|| trimmed.strip_prefix("* [x] "))
        {
            todos.push(TodoItem::new(rest.trim(), true));
        } else if let Some(rest) = trimmed.strip_prefix("- ").or_else(|| trimmed.strip_prefix("* ")) {
            bullets.push(rest.trim().to_string());
        } else if let Some(q) = trimmed.strip_prefix("> ") {
            flush_lists(&mut todos, &mut bullets, &mut para_buf, &mut blocks, &mut y);
            let b = NoteBlock::text(40.0, y, 640.0, q.trim(), TextStyle::Quote);
            y += b.estimated_height() + 10.0;
            blocks.push(b);
        } else {
            para_buf.push(line.to_string());
        }
    }
    flush_lists(&mut todos, &mut bullets, &mut para_buf, &mut blocks, &mut y);

    if blocks.is_empty() {
        blocks.push(NoteBlock::text(40.0, 28.0, 640.0, "", TextStyle::Body));
    }

    let now = Utc::now();
    Page {
        id: Uuid::new_v4(),
        title,
        created_at: now,
        updated_at: now,
        tags: vec!["imported".to_string()],
        pinned: false,
        background: PageBackground::Ruled,
        blocks,
        ink_strokes: Vec::new(),
        source: Some(ImportSource {
            format: format.to_string(),
            origin: origin.to_string(),
            imported_at: now,
        }),
    }
}

pub fn parse_plain_text(text: &str, title: &str, origin: &str) -> Page {
    let now = Utc::now();
    Page {
        id: Uuid::new_v4(),
        title: title.to_string(),
        created_at: now,
        updated_at: now,
        tags: vec!["imported".to_string()],
        pinned: false,
        background: PageBackground::Ruled,
        blocks: vec![NoteBlock::text(40.0, 28.0, 640.0, text.trim(), TextStyle::Body)],
        ink_strokes: Vec::new(),
        source: Some(ImportSource {
            format: "Plain Text".to_string(),
            origin: origin.to_string(),
            imported_at: now,
        }),
    }
}

// ---------------------------------------------------------------------------
// Microsoft Graph OneNote API (live cloud transfer)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize)]
pub struct GraphListResponse<T> {
    #[serde(default = "Vec::new")]
    pub value: Vec<T>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GraphNotebook {
    pub id: String,
    #[serde(rename = "displayName")]
    pub display_name: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GraphSection {
    pub id: String,
    #[serde(rename = "displayName")]
    pub display_name: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GraphPage {
    pub id: String,
    pub title: Option<String>,
}

fn graph_get(url: &str, token: &str) -> Result<String, String> {
    if !url.starts_with("https://graph.microsoft.com/") {
        return Err("Refusing non-Graph HTTPS URL".to_string());
    }
    let clean_token = token.trim().replace(['\r', '\n'], "");
    if clean_token.is_empty() {
        return Err("Bearer token is empty".to_string());
    }
    let mut child = Command::new("curl")
        .args(["-fsSL", "--max-time", "20", "-H", "@-", url])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Failed to launch curl: {e}"))?;

    if let Some(mut stdin) = child.stdin.take() {
        use std::io::Write;
        let headers = format!("Authorization: Bearer {clean_token}\nAccept: application/json\n");
        let _ = stdin.write_all(headers.as_bytes());
    }
    let output = child
        .wait_with_output()
        .map_err(|e| format!("curl failed: {e}"))?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        return Err(format!("Microsoft Graph request failed: {}", err.trim()));
    }
    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

pub fn graph_list_notebooks(token: &str) -> Result<Vec<GraphNotebook>, String> {
    let raw = graph_get("https://graph.microsoft.com/v1.0/me/onenote/notebooks", token)?;
    let parsed: GraphListResponse<GraphNotebook> =
        serde_json::from_str(&raw).map_err(|e| format!("Invalid Graph notebooks JSON: {e}"))?;
    Ok(parsed.value)
}

pub fn graph_import_notebook(
    token: &str,
    notebook: &GraphNotebook,
) -> Result<(Notebook, TransferReport), String> {
    let sections_url = format!(
        "https://graph.microsoft.com/v1.0/me/onenote/notebooks/{}/sections",
        notebook.id
    );
    let sec_raw = graph_get(&sections_url, token)?;
    let sec_list: GraphListResponse<GraphSection> =
        serde_json::from_str(&sec_raw).map_err(|e| format!("Invalid Graph sections JSON: {e}"))?;

    let mut report = TransferReport {
        notebook_name: notebook.display_name.clone(),
        ..Default::default()
    };

    let now = Utc::now();
    let mut sections = Vec::new();
    for (idx, gs) in sec_list.value.into_iter().enumerate() {
        let pages_url = format!(
            "https://graph.microsoft.com/v1.0/me/onenote/sections/{}/pages",
            gs.id
        );
        let pages_raw = graph_get(&pages_url, token)?;
        let pages_list: GraphListResponse<GraphPage> = serde_json::from_str(&pages_raw)
            .map_err(|e| format!("Invalid Graph pages JSON: {e}"))?;

        let mut pages = Vec::new();
        for gp in pages_list.value {
            let content_url = format!(
                "https://graph.microsoft.com/v1.0/me/onenote/pages/{}/content",
                gp.id
            );
            match graph_get(&content_url, token) {
                Ok(html) => {
                    let fallback = gp.title.as_deref().unwrap_or("OneNote Page");
                    let page = parse_onenote_html(&html, fallback, &content_url, "OneNote Graph API");
                    report.blocks_created += page.blocks.len();
                    pages.push(page);
                }
                Err(e) => {
                    report.warnings.push(format!("Skipped page {}: {e}", gp.id));
                }
            }
        }
        report.pages_imported += pages.len();
        sections.push(Section {
            id: Uuid::new_v4(),
            name: gs.display_name,
            color: SECTION_COLORS[idx % SECTION_COLORS.len()].to_string(),
            pages,
            created_at: now,
            updated_at: now,
        });
    }
    report.sections_created = sections.len();

    let nb = Notebook {
        id: Uuid::new_v4(),
        name: notebook.display_name.clone(),
        color: "#7719AA".to_string(),
        sections,
        created_at: now,
        updated_at: now,
    };
    Ok((nb, report))
}

// ---------------------------------------------------------------------------
// Minimal HTML helpers (ASCII case-insensitive byte matching — UTF-8 safe!)
// ---------------------------------------------------------------------------

fn find_case_insensitive(haystack: &str, needle_lower_ascii: &str) -> Option<usize> {
    let h = haystack.as_bytes();
    let n = needle_lower_ascii.as_bytes();
    if n.is_empty() {
        return Some(0);
    }
    if n.len() > h.len() {
        return None;
    }
    for i in 0..=(h.len() - n.len()) {
        if h[i..i + n.len()]
            .iter()
            .zip(n.iter())
            .all(|(a, b)| a.to_ascii_lowercase() == *b)
        {
            return Some(i);
        }
    }
    None
}

fn strip_tag_block(html: &str, tag: &str) -> String {
    let open = format!("<{}", tag.to_ascii_lowercase());
    let close = format!("</{}>", tag.to_ascii_lowercase());
    let mut out = html.to_string();
    loop {
        let Some(start) = find_case_insensitive(&out, &open) else {
            break;
        };
        if let Some(end_rel) = find_case_insensitive(&out[start..], &close) {
            out.replace_range(start..start + end_rel + close.len(), "");
        } else {
            break;
        }
    }
    out
}

fn extract_tag_inner(html: &str, tag: &str) -> Option<String> {
    extract_all_tag_inner(html, tag).into_iter().next()
}

fn extract_all_tag_inner(html: &str, tag: &str) -> Vec<String> {
    let open = format!("<{}", tag.to_ascii_lowercase());
    let close = format!("</{}>", tag.to_ascii_lowercase());
    let mut out = Vec::new();
    let mut cursor = html;
    while !cursor.is_empty() {
        let Some(start) = find_case_insensitive(cursor, &open) else {
            break;
        };
        let after_open = &cursor[start + open.len()..];
        let Some(first_ch) = after_open.chars().next() else {
            break;
        };
        if first_ch != '>' && !first_ch.is_whitespace() && first_ch != '/' {
            cursor = after_open;
            continue;
        }
        let Some(gt) = after_open.find('>') else {
            break;
        };
        let inner_start = &after_open[gt + 1..];
        if let Some(end_rel) = find_case_insensitive(inner_start, &close) {
            out.push(inner_start[..end_rel].to_string());
            cursor = &inner_start[end_rel + close.len()..];
        } else {
            break;
        }
    }
    out
}

fn replace_br_with_newline(html: &str) -> String {
    let mut out = html.to_string();
    for needle in ["<br/>", "<br />", "<br>", "<BR>", "<BR/>", "<BR />"] {
        out = out.replace(needle, "\n");
    }
    out
}

fn strip_html_tags(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut in_tag = false;
    for ch in input.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out
}

fn decode_html_entities(input: &str) -> String {
    input
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&#9744;", "☐")
        .replace("&#9745;", "☑")
        .replace("&#x2610;", "☐")
        .replace("&#x2611;", "☑")
}

fn normalize_whitespace(input: &str) -> String {
    input.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[allow(dead_code)]
fn _unused_kind_check(_: &BlockKind) {}

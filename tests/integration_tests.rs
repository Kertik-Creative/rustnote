use rustnote::model::{BlockKind, Workspace};
use rustnote::storage;
use rustnote::touchbar::TouchBarAction;
use rustnote::transfer;
use std::fs;
use std::path::PathBuf;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rustnote_test_{name}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn test_onenote_html_transfer() {
    let html = r#"<!DOCTYPE html><html><head><title>Sprint Plan</title>
    <style>body { color: red; }</style><script>alert(1)</script></head>
    <body><h1>Sprint Goals</h1><p>Ship RustNote &amp; Touch Bar.</p>
    <ul><li>☐ Add ink tool</li><li>☑ Build parser</li></ul>
    <table><tr><th>Area</th><th>Owner</th></tr><tr><td>UI</td><td>Patrik</td></tr></table>
    </body></html>"#;

    let page = transfer::parse_onenote_html(html, "Fallback", "test.html", "OneNote HTML");
    assert_eq!(page.title, "Sprint Plan");
    assert!(page.blocks.iter().any(|b| matches!(&b.kind, BlockKind::Text { text, .. } if text.contains("Ship RustNote & Touch Bar."))));
    assert!(page.blocks.iter().any(|b| matches!(&b.kind, BlockKind::Todo { items } if items.len() == 2 && !items[0].done && items[1].done)));
    assert!(page.blocks.iter().any(|b| matches!(&b.kind, BlockKind::Table { headers, rows } if headers.len() == 2 && rows.len() == 1)));
}

#[test]
fn test_onenote_mht_extraction() {
    let mht = "MIME-Version: 1.0\r\nContent-Type: text/html\r\n\r\n<html><head><title>MHT Note</title></head><body><p>Hello=20World=3D!</p></body></html>";
    let html = transfer::extract_html_from_mht(mht);
    let page = transfer::parse_onenote_html(&html, "Fallback", "note.mht", "OneNote MHT");
    assert_eq!(page.title, "MHT Note");
    assert!(page.blocks.iter().any(|b| matches!(&b.kind, BlockKind::Text { text, .. } if text.contains("Hello World=!"))));
}

#[test]
fn test_one_binary_utf16le_extraction() {
    let mut bytes = vec![
        0xE4, 0x52, 0x5C, 0x7B, 0x8C, 0xD8, 0xA7, 0x4D,
        0xAE, 0xB1, 0x53, 0x78, 0xD0, 0x29, 0x96, 0xD3,
        0x00, 0x00,
    ];
    for ch in "Hello from OneNote binary section".encode_utf16() {
        bytes.extend_from_slice(&ch.to_le_bytes());
    }
    bytes.extend_from_slice(&[0x00, 0x00]);
    let (page, warnings) = transfer::parse_one_binary(&bytes, "Fallback", "notes.one").unwrap();
    assert!(!warnings.is_empty());
    assert!(page.title.contains("Hello from OneNote"));
}

#[test]
fn test_folder_import_and_storage_roundtrip() {
    let dir = temp_dir("folder");
    let sec_dir = dir.join("Architecture");
    fs::create_dir_all(&sec_dir).unwrap();
    fs::write(sec_dir.join("design.md"), "# Design\n\n- [ ] Draw diagram\n- Point A\n").unwrap();
    fs::write(sec_dir.join("raw.txt"), "Plain text note").unwrap();
    fs::write(sec_dir.join("ignore.bin"), [1, 2, 3]).unwrap();

    let (nb, report) = transfer::import_path(&dir, Some("My OneNote")).unwrap();
    assert_eq!(nb.name, "My OneNote");
    assert_eq!(report.sections_created, 1);
    assert_eq!(report.pages_imported, 2);
    assert_eq!(report.skipped_files.len(), 1);

    let data_dir = temp_dir("storage");
    let mut ws = Workspace::new_starter();
    ws.notebooks.push(nb);
    storage::save_workspace(&data_dir, &ws).unwrap();
    let loaded = storage::load_workspace(&data_dir);
    assert_eq!(loaded.notebooks.len(), 2);

    let export_dir = temp_dir("export");
    let exported = storage::export_workspace_markdown(&loaded, &export_dir).unwrap();
    assert!(exported >= 5);

    let _ = fs::remove_dir_all(&dir);
    let _ = fs::remove_dir_all(&data_dir);
    let _ = fs::remove_dir_all(&export_dir);
}

#[test]
fn test_demo_sample_and_touchbar_ids() {
    let (nb, report) = transfer::import_demo_sample();
    assert_eq!(nb.sections.len(), 2);
    assert_eq!(report.pages_imported, 2);

    for id in 1..=15 {
        let act = TouchBarAction::from_id(id).expect("valid action id");
        assert_eq!(act.to_id(), id);
    }
    assert!(TouchBarAction::from_id(999).is_none());
}

#[test]
fn test_utf8_case_folding_html_and_mht_no_panic() {
    // 'İ' (U+0130, 2 bytes) lowercases to 'i' + combining dot (3 bytes),
    // which previously panicked when slicing the original string with lowercase byte indices.
    let html = "<HTML><HEAD><TITLE>İstanbul Kelvin Notes</TITLE><STYLE>body{}</STYLE></HEAD><BODY><P>İstatistik &amp; Kelvin</P><UL><LI>☐ İtem 1</LI></UL></BODY></HTML>";
    let page = transfer::parse_onenote_html(html, "Fallback", "utf8.html", "OneNote HTML");
    assert!(page.title.contains("İstanbul"));
    assert!(page.blocks.iter().any(|b| matches!(&b.kind, BlockKind::Text { text, .. } if text.contains("İstatistik"))));

    let mht = "MIME-Version: 1.0\r\n\r\nİstanbul prefix <HTML><HEAD><TITLE>MHT İ</TITLE></HEAD><BODY><P>Kelvin=20test</P></BODY></HTML>";
    let extracted = transfer::extract_html_from_mht(mht);
    assert!(extracted.contains("Kelvin test"));
}

#[test]
fn test_empty_folder_and_bad_onepkg_do_not_panic() {
    let dir = temp_dir("empty_unsupported");
    fs::write(dir.join("notes.pdf"), b"%PDF-1.4 fake").unwrap();
    let (nb, report) = transfer::import_path(&dir, None).unwrap();
    assert_eq!(report.pages_imported, 0);
    assert!(nb.sections.is_empty());
    assert!(!report.warnings.is_empty());

    let onepkg = dir.join("backup.onepkg");
    fs::write(&onepkg, b"MSCF\x00\x00\x00\x00not a zip").unwrap();
    let err = transfer::import_path(&onepkg, None).unwrap_err();
    assert!(err.to_string().contains(".onepkg"));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn test_corrupt_one_and_docx_return_warnings() {
    let dir = temp_dir("corrupt_files");
    let bad_one = dir.join("empty.one");
    fs::write(&bad_one, b"").unwrap();
    let bad_docx = dir.join("bad.docx");
    fs::write(&bad_docx, b"not a zip archive").unwrap();
    let (_, report) = transfer::import_path(&dir, None).unwrap();
    assert_eq!(report.pages_imported, 0);
    assert!(report.warnings.len() >= 2);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn test_crash_report_write_scan_and_redact() {
    use rustnote::crash_report::{self, CrashReport};
    let dir = temp_dir("crash_reports");
    let home = std::env::var("HOME").unwrap_or_else(|_| "/Users/example".to_string());
    let rep = CrashReport {
        app_id: "rustnote".to_string(),
        app_name: "RustNote".to_string(),
        version: "0.1.3".to_string(),
        repo: "Kertik-Creative/rustnote".to_string(),
        timestamp: "2026-12-21T09:00:00Z".to_string(),
        os: "macos".to_string(),
        arch: "x86_64".to_string(),
        thread: "main".to_string(),
        message: crash_report::redact_home(&format!("boom at {home}/notes/test.one")),
        location: "src/transfer.rs:42:1".to_string(),
        backtrace: "frame 0".to_string(),
        reviewed: false,
    };
    assert!(!rep.message.contains(&home));
    let written = crash_report::write_report_to_dir(&dir, &rep).unwrap();
    let (found_path, found) = crash_report::latest_unreviewed_in_dir(&dir, "rustnote").unwrap();
    assert_eq!(found_path, written);
    assert_eq!(found.version, "0.1.3");
    assert!(crash_report::github_issue_url(&found).starts_with("https://github.com/Kertik-Creative/rustnote/issues/new?"));
    crash_report::mark_reviewed(&found_path);
    assert!(crash_report::latest_unreviewed_in_dir(&dir, "rustnote").is_none());
    let _ = fs::remove_dir_all(&dir);
}

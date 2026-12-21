use rustnote::storage;
use rustnote::transfer;
use std::path::PathBuf;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut from: Option<PathBuf> = None;
    let mut notebook: Option<String> = None;
    let mut dry_run = false;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--from" if i + 1 < args.len() => {
                from = Some(PathBuf::from(&args[i + 1]));
                i += 1;
            }
            "--notebook" if i + 1 < args.len() => {
                notebook = Some(args[i + 1].clone());
                i += 1;
            }
            "--dry-run" => dry_run = true,
            "-h" | "--help" => {
                println!("Usage: rustnote-transfer --from <path> [--notebook <name>] [--dry-run]");
                return;
            }
            other => {
                eprintln!("Unknown argument: {other}");
                std::process::exit(2);
            }
        }
        i += 1;
    }

    let Some(path) = from else {
        eprintln!("Missing required --from <path>. Use --help for usage.");
        std::process::exit(2);
    };

    match transfer::import_path(&path, notebook.as_deref()) {
        Ok((nb, report)) => {
            println!("{}", report.summary());
            for w in &report.warnings {
                println!("  warning: {w}");
            }
            if !report.skipped_files.is_empty() {
                println!("  skipped: {}", report.skipped_files.join(", "));
            }
            if dry_run {
                println!("(dry-run: workspace not modified)");
                return;
            }
            let dir = storage::default_data_dir();
            let mut ws = storage::load_workspace(&dir);
            ws.notebooks.push(nb);
            if let Err(e) = storage::save_workspace(&dir, &ws) {
                eprintln!("Failed to save workspace: {e}");
                std::process::exit(1);
            }
            println!("Saved to {}", storage::workspace_path(&dir).display());
        }
        Err(e) => {
            eprintln!("Transfer failed: {e}");
            std::process::exit(1);
        }
    }
}

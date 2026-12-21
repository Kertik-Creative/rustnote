use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::backtrace::Backtrace;
use std::fs;
use std::panic::PanicHookInfo;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrashReport {
    pub app_id: String,
    pub app_name: String,
    pub version: String,
    pub repo: String,
    pub timestamp: String,
    pub os: String,
    pub arch: String,
    pub thread: String,
    pub message: String,
    pub location: String,
    pub backtrace: String,
    #[serde(default)]
    pub reviewed: bool,
}

impl CrashReport {
    pub fn to_markdown(&self) -> String {
        format!(
            "### Crash Report — {} v{}\n\
- **Time:** {}\n\
- **Platform:** {} ({})\n\
- **Thread:** {}\n\
- **Location:** `{}`\n\
- **Message:** `{}`\n\n\
<details><summary>Backtrace</summary>\n\n```\n{}\n```\n\n</details>\n",
            self.app_name,
            self.version,
            self.timestamp,
            self.os,
            self.arch,
            self.thread,
            self.location,
            self.message,
            self.backtrace.chars().take(6000).collect::<String>()
        )
    }
}

pub fn shared_crash_dir() -> PathBuf {
    if let Ok(override_dir) = std::env::var("KERTIK_CRASH_DIR") {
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
                .join("KertikCrashReports");
        }
        #[cfg(target_os = "linux")]
        {
            if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
                if !xdg.trim().is_empty() {
                    return PathBuf::from(xdg).join("kertik-crash-reports");
                }
            }
            return PathBuf::from(home)
                .join(".local")
                .join("share")
                .join("kertik-crash-reports");
        }
        #[cfg(not(any(target_os = "macos", target_os = "linux")))]
        {
            return PathBuf::from(home).join(".kertik-crash-reports");
        }
    }
    std::env::temp_dir().join("kertik-crash-reports")
}

pub fn redact_home(input: &str) -> String {
    if let Ok(home) = std::env::var("HOME") {
        let trimmed = home.trim_end_matches('/');
        if !trimmed.is_empty() {
            return input.replace(trimmed, "~");
        }
    }
    input.to_string()
}

pub fn build_report_from_panic(
    app_id: &str,
    app_name: &str,
    version: &str,
    repo: &str,
    info: &PanicHookInfo<'_>,
) -> CrashReport {
    let payload = if let Some(s) = info.payload().downcast_ref::<&str>() {
        (*s).to_string()
    } else if let Some(s) = info.payload().downcast_ref::<String>() {
        s.clone()
    } else {
        "Unknown panic payload".to_string()
    };

    let location = info
        .location()
        .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
        .unwrap_or_else(|| "unknown".to_string());

    let thread = std::thread::current()
        .name()
        .unwrap_or("unnamed")
        .to_string();

    let bt = Backtrace::force_capture().to_string();

    CrashReport {
        app_id: app_id.to_string(),
        app_name: app_name.to_string(),
        version: version.to_string(),
        repo: repo.to_string(),
        timestamp: Utc::now().to_rfc3339(),
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        thread,
        message: redact_home(&payload),
        location: redact_home(&location),
        backtrace: redact_home(&bt),
        reviewed: false,
    }
}

pub fn write_report_to_dir(dir: &Path, report: &CrashReport) -> std::io::Result<PathBuf> {
    fs::create_dir_all(dir)?;
    let stamp = Utc::now().format("%Y%m%d-%H%M%S-%3f");
    let filename = format!("{}-{}.json", report.app_id, stamp);
    let path = dir.join(filename);
    let tmp = dir.join(format!("{}-{}.json.tmp", report.app_id, stamp));
    let json = serde_json::to_string_pretty(report)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    fs::write(&tmp, &json)?;
    fs::rename(&tmp, &path)?;
    Ok(path)
}

pub fn install_panic_hook(app_id: &'static str, app_name: &'static str, version: &'static str, repo: &'static str) {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let report = build_report_from_panic(app_id, app_name, version, repo, info);
        let dir = shared_crash_dir();
        if let Ok(path) = write_report_to_dir(&dir, &report) {
            eprintln!("[crash-reporter] Saved crash report to {}", path.display());
        }
        default_hook(info);
    }));
}

pub fn latest_unreviewed_report(app_id: &str) -> Option<(PathBuf, CrashReport)> {
    let dir = shared_crash_dir();
    latest_unreviewed_in_dir(&dir, app_id)
}

pub fn latest_unreviewed_in_dir(dir: &Path, app_id: &str) -> Option<(PathBuf, CrashReport)> {
    let entries = fs::read_dir(dir).ok()?;
    let prefix = format!("{app_id}-");
    let mut matches: Vec<(PathBuf, CrashReport)> = entries
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| {
            p.extension().and_then(|s| s.to_str()) == Some("json")
                && p.file_name()
                    .and_then(|s| s.to_str())
                    .map(|n| n.starts_with(&prefix))
                    .unwrap_or(false)
        })
        .filter_map(|p| {
            let raw = fs::read_to_string(&p).ok()?;
            let rep: CrashReport = serde_json::from_str(&raw).ok()?;
            if rep.reviewed {
                None
            } else {
                Some((p, rep))
            }
        })
        .collect();
    matches.sort_by(|a, b| b.1.timestamp.cmp(&a.1.timestamp));
    matches.into_iter().next()
}

pub fn mark_reviewed(path: &Path) {
    if let Ok(raw) = fs::read_to_string(path) {
        if let Ok(mut rep) = serde_json::from_str::<CrashReport>(&raw) {
            rep.reviewed = true;
            if let Ok(json) = serde_json::to_string_pretty(&rep) {
                let _ = fs::write(path, json);
            }
        }
    }
}

pub fn github_issue_url(report: &CrashReport) -> String {
    let title = format!("[Crash] {} v{}: {}", report.app_name, report.version, report.message.chars().take(72).collect::<String>());
    let body = report.to_markdown();
    let mut url = format!("https://github.com/{}/issues/new?title=", report.repo);
    url.push_str(&url_encode_component(&title));
    url.push_str("&body=");
    url.push_str(&url_encode_component(&body.chars().take(3500).collect::<String>()));
    url
}

fn url_encode_component(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

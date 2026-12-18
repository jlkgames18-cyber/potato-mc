//! Tiny rotating file logger: one file per day (+ size roll-over), last 7 days kept.
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

static DIR: Mutex<Option<PathBuf>> = Mutex::new(None);
const MAX_BYTES: u64 = 2 * 1024 * 1024;
const KEEP_FILES: usize = 14;

pub fn init(dir: PathBuf) {
    let _ = fs::create_dir_all(&dir);
    prune(&dir);
    if let Ok(mut g) = DIR.lock() {
        *g = Some(dir);
    }
}

fn prune(dir: &Path) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    let mut files: Vec<PathBuf> = rd
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .map(|n| n.starts_with("potatomc-"))
                .unwrap_or(false)
        })
        .collect();
    files.sort();
    files.reverse();
    for old in files.into_iter().skip(KEEP_FILES) {
        let _ = fs::remove_file(old);
    }
}

pub fn write(level: &str, msg: &str) {
    let now = chrono::Local::now();
    let line = format!("{} [{}] {}\n", now.format("%Y-%m-%d %H:%M:%S"), level, msg);
    let dir = DIR.lock().ok().and_then(|g| g.clone());
    let Some(dir) = dir else {
        eprint!("{line}");
        return;
    };
    let path = dir.join(format!("potatomc-{}.log", now.format("%Y-%m-%d")));
    if fs::metadata(&path).map(|m| m.len() > MAX_BYTES).unwrap_or(false) {
        let _ = fs::rename(&path, path.with_extension("log.1"));
    }
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&path) {
        let _ = f.write_all(line.as_bytes());
    }
}

#[macro_export]
macro_rules! log_info { ($($t:tt)*) => { $crate::logger::write("INFO", &format!($($t)*)) }; }
#[macro_export]
macro_rules! log_warn { ($($t:tt)*) => { $crate::logger::write("WARN", &format!($($t)*)) }; }
#[macro_export]
macro_rules! log_error { ($($t:tt)*) => { $crate::logger::write("ERROR", &format!($($t)*)) }; }

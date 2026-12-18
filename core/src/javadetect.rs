//! Finds installed Java runtimes (JRE/JDK) without spawning processes.
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Serialize, Clone, Debug)]
pub struct JavaInstall {
    pub path: String,
    pub version: String,
    pub major: u32,
    pub vendor: String,
}

fn bin_in(home: &Path) -> Option<PathBuf> {
    ["bin/java.exe", "bin/java"].iter().map(|p| home.join(p)).find(|p| p.exists())
}

fn release_info(home: &Path) -> (String, String) {
    let txt = std::fs::read_to_string(home.join("release")).unwrap_or_default();
    let get = |k: &str| {
        txt.lines()
            .find_map(|l| l.strip_prefix(&format!("{k}=")))
            .map(|v| v.trim().trim_matches('"').to_string())
            .unwrap_or_default()
    };
    (get("JAVA_VERSION"), get("IMPLEMENTOR"))
}

fn major_of(v: &str) -> u32 {
    let mut it = v.split(|c: char| c == '.' || c == '_' || c == '-' || c == '+');
    let first: u32 = it.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    if first == 1 {
        it.next().and_then(|s| s.parse().ok()).unwrap_or(8)
    } else {
        first
    }
}

fn scan(dir: &Path, depth: u32, out: &mut Vec<PathBuf>) {
    if let Some(b) = bin_in(dir) {
        out.push(b);
        return;
    }
    if depth == 0 {
        return;
    }
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            if e.path().is_dir() {
                scan(&e.path(), depth - 1, out);
            }
        }
    }
}

pub fn detect(extra_roots: &[PathBuf]) -> Vec<JavaInstall> {
    let mut roots: Vec<PathBuf> = extra_roots.to_vec();
    let env = |k: &str| std::env::var(k).ok().map(PathBuf::from);
    for pf in ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432"] {
        if let Some(p) = env(pf) {
            for sub in ["Java", "Eclipse Adoptium", "Microsoft", "Zulu", "Amazon Corretto", "BellSoft", "Semeru", "AdoptOpenJDK", "OpenJDK", "Eclipse Foundation"] {
                roots.push(p.join(sub));
            }
        }
    }
    if let Some(l) = env("LOCALAPPDATA") {
        roots.push(l.join("Programs").join("Eclipse Adoptium"));
        roots.push(l.join("Packages/Microsoft.4297127D64EC6_8wekyb3d8bbwe/LocalCache/Local/runtime"));
    }
    if let Some(a) = env("APPDATA") {
        roots.push(a.join(".minecraft").join("runtime"));
    }
    if let Some(u) = env("USERPROFILE").or_else(|| env("HOME")) {
        roots.push(u.join(".jdks"));
        roots.push(u.join(".sdkman/candidates/java"));
    }
    roots.push(PathBuf::from("/usr/lib/jvm"));
    roots.push(PathBuf::from("/Library/Java/JavaVirtualMachines"));

    let mut found: Vec<PathBuf> = vec![];
    for r in roots {
        if r.exists() {
            scan(&r, 5, &mut found);
        }
    }
    if let Some(h) = env("JAVA_HOME") {
        if let Some(b) = bin_in(&h) {
            found.push(b);
        }
    }
    if let Some(path) = std::env::var_os("PATH") {
        for d in std::env::split_paths(&path) {
            for n in ["java.exe", "java"] {
                let c = d.join(n);
                if c.exists() {
                    found.push(c);
                }
            }
        }
    }

    let mut seen = std::collections::HashSet::new();
    let mut out = vec![];
    for b in found {
        let real = std::fs::canonicalize(&b).unwrap_or(b.clone());
        if !seen.insert(real) {
            continue;
        }
        let home = b.parent().and_then(|p| p.parent()).map(Path::to_path_buf).unwrap_or_default();
        let (version, vendor) = release_info(&home);
        if version.is_empty() && vendor.is_empty() && b.starts_with("/usr/bin") {
            continue;
        }
        out.push(JavaInstall { path: b.to_string_lossy().into(), major: major_of(&version), version, vendor });
    }
    out.sort_by(|a, b| b.major.cmp(&a.major));
    out
}

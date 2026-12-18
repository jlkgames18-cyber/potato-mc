//! ProcessService: optional background-program closer (disabled by default).
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use sysinfo::{ProcessesToUpdate, System};
#[cfg(not(windows))]
use sysinfo::Signal;

/// Never offered for closing.
const PROTECTED: &[&str] = &[
    "system", "system idle process", "registry", "smss.exe", "csrss.exe", "wininit.exe", "winlogon.exe", "services.exe",
    "lsass.exe", "svchost.exe", "dwm.exe", "explorer.exe", "fontdrvhost.exe", "sihost.exe", "taskhostw.exe",
    "runtimebroker.exe", "ctfmon.exe", "searchhost.exe", "startmenuexperiencehost.exe", "shellexperiencehost.exe",
    "msmpeng.exe", "securityhealthservice.exe", "audiodg.exe", "conhost.exe", "wudfhost.exe", "dllhost.exe",
    "java.exe", "javaw.exe", "potatomc.exe", "potatomc-launcher.exe", "systemd", "init", "kthreadd",
];

#[derive(Serialize, Clone, Debug)]
pub struct ProcInfo {
    pub name: String,
    pub memory_mb: u64,
    pub count: usize,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ClosedProc {
    pub name: String,
    pub path: Option<PathBuf>,
}

fn is_protected(name: &str) -> bool {
    PROTECTED.contains(&name.to_lowercase().as_str())
}

/// Grouped by executable name, biggest memory users first.
pub fn list() -> Vec<ProcInfo> {
    let mut sys = System::new();
    sys.refresh_processes(ProcessesToUpdate::All, true);
    let me = std::process::id();
    let mut map: HashMap<String, (u64, usize)> = HashMap::new();
    for (pid, p) in sys.processes() {
        if pid.as_u32() == me {
            continue;
        }
        let name = p.name().to_string_lossy().to_string();
        if is_protected(&name) {
            continue;
        }
        let e = map.entry(name).or_insert((0, 0));
        e.0 += p.memory();
        e.1 += 1;
    }
    let mut v: Vec<ProcInfo> = map
        .into_iter()
        .map(|(name, (mem, count))| ProcInfo { name, memory_mb: mem / 1024 / 1024, count })
        .collect();
    v.sort_by(|a, b| b.memory_mb.cmp(&a.memory_mb));
    v
}

fn running(name: &str) -> Vec<(sysinfo::Pid, Option<PathBuf>)> {
    let mut sys = System::new();
    sys.refresh_processes(ProcessesToUpdate::All, true);
    sys.processes()
        .iter()
        .filter(|(_, p)| p.name().to_string_lossy().eq_ignore_ascii_case(name))
        .map(|(pid, p)| (*pid, p.exe().map(|e| e.to_path_buf())))
        .collect()
}

fn ask_close(name: &str, pids: &[sysinfo::Pid], force: bool) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = pids;
        let mut c = std::process::Command::new("taskkill");
        c.arg("/IM").arg(name);
        if force {
            c.arg("/F");
        }
        let _ = c.creation_flags(0x0800_0000).output();
    }
    #[cfg(not(windows))]
    {
        let _ = name;
        let mut sys = System::new();
        sys.refresh_processes(ProcessesToUpdate::All, true);
        for pid in pids {
            if let Some(p) = sys.process(*pid) {
                if force {
                    p.kill();
                } else {
                    p.kill_with(Signal::Term);
                }
            }
        }
    }
}

/// Graceful close first (no /F), forced after `timeout_secs`. Returns what was closed.
pub fn close(names: &[String], timeout_secs: u64) -> Vec<ClosedProc> {
    let mut closed = vec![];
    for name in names {
        if is_protected(name) {
            continue;
        }
        let procs = running(name);
        if procs.is_empty() {
            continue;
        }
        let path = procs.iter().find_map(|(_, p)| p.clone());
        let pids: Vec<_> = procs.iter().map(|(p, _)| *p).collect();
        crate::log_info!("closing {name} gracefully");
        ask_close(name, &pids, false);
        let deadline = Instant::now() + Duration::from_secs(timeout_secs);
        while Instant::now() < deadline && !running(name).is_empty() {
            std::thread::sleep(Duration::from_millis(300));
        }
        let left = running(name);
        if !left.is_empty() {
            crate::log_warn!("{name} did not exit in {timeout_secs}s; forcing");
            let pids: Vec<_> = left.iter().map(|(p, _)| *p).collect();
            ask_close(name, &pids, true);
        }
        closed.push(ClosedProc { name: name.clone(), path });
    }
    closed
}

pub fn relaunch(list: &[ClosedProc]) {
    for c in list {
        let Some(p) = &c.path else { continue };
        crate::log_info!("relaunching {}", c.name);
        let mut cmd = std::process::Command::new(p);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0000_0008); // DETACHED_PROCESS
        }
        let _ = cmd.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn();
    }
}

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    #[test]
    fn closes_graceful() {
        let mut child = std::process::Command::new("sleep").arg("30").spawn().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(300));
        let r = super::close(&["sleep".to_string()], 3);
        assert_eq!(r.len(), 1);
        let st = child.wait().unwrap();
        assert!(!st.success()); // terminated by signal
    }
    #[test]
    fn protected_not_listed() {
        assert!(super::list().iter().all(|p| !super::is_protected(&p.name)));
    }
}

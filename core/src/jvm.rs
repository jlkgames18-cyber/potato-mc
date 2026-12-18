//! JvmTuner: detect hardware and derive heap size + GC flags for low-end machines.
use serde::Serialize;
use sysinfo::System;

#[derive(Serialize, Clone, Debug)]
pub struct Hardware {
    pub total_ram_mb: u64,
    pub available_ram_mb: u64,
    pub cpu_cores: usize,
    pub cpu_name: String,
    pub gpu: Option<String>,
}

pub fn detect_hardware(with_gpu: bool) -> Hardware {
    let mut sys = System::new();
    sys.refresh_memory();
    sys.refresh_cpu_all();
    Hardware {
        total_ram_mb: sys.total_memory() / 1024 / 1024,
        available_ram_mb: sys.available_memory() / 1024 / 1024,
        cpu_cores: sys.cpus().len().max(1),
        cpu_name: sys.cpus().first().map(|c| c.brand().trim().to_string()).unwrap_or_default(),
        gpu: if with_gpu { detect_gpu() } else { None },
    }
}

#[cfg(windows)]
fn detect_gpu() -> Option<String> {
    use std::os::windows::process::CommandExt;
    let out = std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "(Get-CimInstance Win32_VideoController | Select-Object -ExpandProperty Name) -join '; '",
        ])
        .creation_flags(0x0800_0000)
        .output()
        .ok()?;
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (!s.is_empty()).then_some(s)
}

#[cfg(not(windows))]
fn detect_gpu() -> Option<String> {
    None
}

#[derive(Serialize, Clone, Debug)]
pub struct JvmPlan {
    pub xmx_mb: u32,
    pub xms_mb: u32,
    pub gc: String,
    pub flags: Vec<String>,
    pub notes: Vec<String>,
}

/// `ram_override_mb == 0` means automatic. A non-empty `custom_args` replaces GC flags.
pub fn tune(hw: &Hardware, java_major: u32, ram_override_mb: u32, custom_args: &str) -> JvmPlan {
    let total = hw.total_ram_mb as u32;
    let mut notes = vec![];

    let mut xmx: u32 = match total {
        0..=3072 => 1024,
        3073..=4608 => 1536,
        4609..=6656 => 2048,
        6657..=9216 => 3072,
        9217..=17408 => 4096,
        _ => 6144,
    };
    let cap = (hw.available_ram_mb * 70 / 100) as u32;
    if cap >= 768 && xmx > cap {
        xmx = cap;
        notes.push("heap reduced: little free RAM right now".into());
    }
    if ram_override_mb > 0 {
        xmx = ram_override_mb;
        notes.push("heap set manually".into());
    }
    xmx = xmx.max(512);
    let xms = (xmx / 2).max(512).min(xmx);

    let mut flags: Vec<String> = vec![format!("-Xms{xms}M"), format!("-Xmx{xmx}M")];
    let gc: &str;

    if !custom_args.trim().is_empty() {
        gc = "custom";
        let extra: Vec<String> = custom_args.split_whitespace().map(String::from).collect();
        if extra.iter().any(|a| a.starts_with("-Xmx")) {
            flags.clear();
        }
        flags.extend(extra);
        notes.push("custom JVM flags override auto-tuning".into());
    } else if hw.cpu_cores <= 2 {
        gc = "Serial";
        flags.extend(["-XX:+UseSerialGC", "-XX:+DisableExplicitGC", "-Xshare:auto"].map(String::from));
        notes.push("1-2 CPU cores: SerialGC avoids GC thread contention".into());
    } else if java_major >= 21 && total <= 4608 && hw.cpu_cores >= 4 {
        gc = "ZGC";
        flags.extend(["-XX:+UseZGC", "-XX:+ZGenerational", "-XX:+DisableExplicitGC", "-Xshare:auto"].map(String::from));
        notes.push("low RAM + Java 21: generational ZGC for short pauses".into());
    } else {
        gc = "G1";
        flags.extend(
            [
                "-XX:+UseG1GC",
                "-XX:+ParallelRefProcEnabled",
                "-XX:MaxGCPauseMillis=200",
                "-XX:+UnlockExperimentalVMOptions",
                "-XX:+DisableExplicitGC",
                "-XX:G1NewSizePercent=30",
                "-XX:G1MaxNewSizePercent=40",
                "-XX:G1HeapRegionSize=8M",
                "-XX:G1ReservePercent=20",
                "-XX:G1HeapWastePercent=5",
                "-XX:G1MixedGCCountTarget=4",
                "-XX:InitiatingHeapOccupancyPercent=15",
                "-XX:G1MixedGCLiveThresholdPercent=90",
                "-XX:G1RSetUpdatingPauseTimePercent=5",
                "-XX:SurvivorRatio=32",
                "-XX:+PerfDisableSharedMem",
                "-XX:MaxTenuringThreshold=1",
                "-Xshare:auto",
            ]
            .map(String::from),
        );
    }
    if let Some(g) = &hw.gpu {
        let l = g.to_lowercase();
        if l.contains("intel") || l.contains("vega") || l.contains("radeon graphics") {
            notes.push("integrated GPU detected: a lower render distance (6-8) is recommended".into());
        }
    }
    JvmPlan { xmx_mb: xmx, xms_mb: xms, gc: gc.into(), flags, notes }
}

#[derive(Serialize, Clone, Debug)]
pub struct Stats {
    pub total_mb: u64,
    pub used_mb: u64,
    pub cpu_pct: f32,
}

/// Live RAM / CPU usage for the dashboard.
pub fn stats() -> Stats {
    let mut sys = System::new();
    sys.refresh_memory();
    sys.refresh_cpu_usage();
    std::thread::sleep(std::time::Duration::from_millis(220));
    sys.refresh_cpu_usage();
    let total = sys.total_memory() / 1024 / 1024;
    let avail = sys.available_memory() / 1024 / 1024;
    Stats { total_mb: total, used_mb: total.saturating_sub(avail), cpu_pct: sys.global_cpu_usage() }
}

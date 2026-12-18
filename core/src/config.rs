use crate::error::Result;
use crate::paths::Paths;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct CloserConfig {
    pub enabled: bool,
    pub processes: Vec<String>,
    pub relaunch: bool,
    pub timeout_secs: u64,
}

impl Default for CloserConfig {
    fn default() -> Self {
        Self { enabled: false, processes: vec![], relaunch: true, timeout_secs: 8 }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Config {
    /// "" = auto-detect from system locale
    pub language: String,
    /// "offline" | "microsoft"
    pub account_kind: String,
    pub username: String,
    pub mc_version: String,
    /// vanilla | fabric | forge | neoforge
    pub loader: String,
    /// "" = latest stable
    pub loader_version: String,
    pub include_snapshots: bool,
    /// 0 = automatic
    pub ram_mb: u32,
    /// Advanced: replaces the auto-tuned JVM flags when non-empty.
    pub jvm_args: String,
    /// Advanced: use this java executable instead of the embedded JRE.
    pub java_path: String,
    pub ms_client_id: String,
    pub curseforge_key: String,
    pub closer: CloserConfig,
    /// Initial heap in MB, 0 = automatic.
    pub xms_mb: u32,
    pub width: u32,
    pub height: u32,
    pub fullscreen: bool,
    /// "keep" | "hide" | "close" the launcher while the game runs
    pub launcher_visibility: String,
    /// Bundle the Potato Client mod (Fabric 1.20.1).
    pub potato_client: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            language: String::new(),
            account_kind: "offline".into(),
            username: "Player".into(),
            mc_version: String::new(),
            loader: "fabric".into(),
            loader_version: String::new(),
            include_snapshots: false,
            ram_mb: 0,
            jvm_args: String::new(),
            java_path: String::new(),
            ms_client_id: option_env!("POTATOMC_MS_CLIENT_ID").unwrap_or("").into(),
            curseforge_key: String::new(),
            closer: CloserConfig::default(),
            xms_mb: 0,
            width: 854,
            height: 480,
            fullscreen: false,
            launcher_visibility: "keep".into(),
            potato_client: true,
        }
    }
}

impl Config {
    pub fn load(paths: &Paths) -> Self {
        match std::fs::read_to_string(paths.config_file()) {
            Ok(s) => serde_json::from_str(&s).unwrap_or_else(|e| {
                crate::log_warn!("config.json is corrupted ({e}); using defaults");
                // keep a backup of the broken file
                let _ = std::fs::rename(paths.config_file(), paths.root.join("config.json.bad"));
                Config::default()
            }),
            Err(_) => Config::default(),
        }
    }

    pub fn save(&self, paths: &Paths) -> Result<()> {
        std::fs::create_dir_all(&paths.root)?;
        let tmp = paths.root.join("config.json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(tmp, paths.config_file())?;
        Ok(())
    }
}

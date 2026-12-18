use std::path::PathBuf;

/// All on-disk locations. Root is `%APPDATA%\PotatoMc` on Windows.
#[derive(Clone, Debug)]
pub struct Paths {
    pub root: PathBuf,
}

impl Paths {
    pub fn new() -> Self {
        let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
        Self { root: base.join("PotatoMc") }
    }
    pub fn at(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }
    pub fn config_file(&self) -> PathBuf {
        self.root.join("config.json")
    }
    pub fn accounts_file(&self) -> PathBuf {
        self.root.join("accounts.json")
    }
    pub fn skins(&self) -> PathBuf {
        self.root.join("skins")
    }
    pub fn logs(&self) -> PathBuf {
        self.root.join("logs")
    }
    pub fn cache(&self) -> PathBuf {
        self.root.join("cache")
    }
    pub fn runtime(&self) -> PathBuf {
        self.root.join("runtime")
    }
    /// Shared Minecraft directory (versions / libraries / assets).
    pub fn game(&self) -> PathBuf {
        self.root.join("minecraft")
    }
    pub fn versions(&self) -> PathBuf {
        self.game().join("versions")
    }
    pub fn libraries(&self) -> PathBuf {
        self.game().join("libraries")
    }
    pub fn assets(&self) -> PathBuf {
        self.game().join("assets")
    }
    /// Per loader+version game directory (saves, mods, options).
    pub fn instance(&self, loader: &str, mc: &str) -> PathBuf {
        self.root.join("instances").join(format!("{loader}-{mc}"))
    }
    pub fn mods_dir(&self, loader: &str, mc: &str) -> PathBuf {
        self.instance(loader, mc).join("mods")
    }
}

impl Default for Paths {
    fn default() -> Self {
        Self::new()
    }
}

pub fn os_name() -> &'static str {
    if cfg!(windows) {
        "windows"
    } else if cfg!(target_os = "macos") {
        "osx"
    } else {
        "linux"
    }
}

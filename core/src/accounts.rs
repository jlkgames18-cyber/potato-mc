//! Multiple offline accounts + per-account skins. The same accounts.json is read by the in-game Potato Client mod.
use crate::bail;
use crate::error::Result;
use crate::paths::Paths;
use base64::Engine;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Account {
    pub name: String,
    pub slim: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Accounts {
    pub active: String,
    pub accounts: Vec<Account>,
}

pub fn valid_name(n: &str) -> bool {
    !n.is_empty() && n.len() <= 16 && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

impl Accounts {
    pub fn load(paths: &Paths) -> Self {
        std::fs::read_to_string(paths.accounts_file()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }

    pub fn save(&self, paths: &Paths) -> Result<()> {
        std::fs::create_dir_all(&paths.root)?;
        let tmp = paths.root.join("accounts.json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(tmp, paths.accounts_file())?;
        Ok(())
    }

    pub fn has(&self, name: &str) -> bool {
        self.accounts.iter().any(|a| a.name.eq_ignore_ascii_case(name))
    }

    pub fn add(&mut self, name: &str) -> Result<()> {
        let name = name.trim();
        if !valid_name(name) {
            bail!("invalid username: use 1-16 letters, digits or underscore");
        }
        if self.has(name) {
            bail!("this account already exists");
        }
        self.accounts.push(Account { name: name.into(), slim: false });
        if self.active.is_empty() {
            self.active = name.into();
        }
        Ok(())
    }

    pub fn remove(&mut self, name: &str) {
        self.accounts.retain(|a| !a.name.eq_ignore_ascii_case(name));
        if self.active.eq_ignore_ascii_case(name) {
            self.active = self.accounts.first().map(|a| a.name.clone()).unwrap_or_default();
        }
    }

    pub fn select(&mut self, name: &str) -> Result<()> {
        let Some(a) = self.accounts.iter().find(|a| a.name.eq_ignore_ascii_case(name)) else {
            bail!("unknown account");
        };
        self.active = a.name.clone();
        Ok(())
    }

    /// Make sure the legacy single username becomes an account too.
    pub fn ensure_from(&mut self, username: &str) {
        if self.accounts.is_empty() && valid_name(username) {
            let _ = self.add(username);
        }
    }
}

fn skin_path(paths: &Paths, name: &str) -> Result<std::path::PathBuf> {
    if !valid_name(name) {
        bail!("invalid account name");
    }
    Ok(paths.skins().join(format!("{name}.png")))
}

pub fn save_skin(paths: &Paths, name: &str, b64: &str) -> Result<()> {
    let bytes = base64::engine::general_purpose::STANDARD.decode(b64.trim()).map_err(|e| crate::Error::msg(e.to_string()))?;
    if bytes.len() < 33 || bytes.len() > 512 * 1024 || bytes[..8] != [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a] {
        bail!("the skin must be a PNG file");
    }
    let w = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let h = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    if w != 64 || h != 64 {
        bail!("the skin must be 64x64 pixels");
    }
    let p = skin_path(paths, name)?;
    std::fs::create_dir_all(paths.skins())?;
    std::fs::write(p, bytes)?;
    Ok(())
}

pub fn read_skin(paths: &Paths, name: &str) -> Option<String> {
    let bytes = std::fs::read(skin_path(paths, name).ok()?).ok()?;
    Some(base64::engine::general_purpose::STANDARD.encode(bytes))
}

pub fn delete_skin(paths: &Paths, name: &str) -> Result<()> {
    let p = skin_path(paths, name)?;
    if p.exists() {
        std::fs::remove_file(p)?;
    }
    Ok(())
}

//! Potato Client: the Fabric mod bundled inside the launcher binary.
use crate::error::Result;
use crate::mods::ModService;
use std::collections::HashSet;
use std::path::Path;

pub const JAR: &[u8] = include_bytes!("../assets/potato-client.jar");
pub const FILE: &str = "potato-client-1.0.0.jar";
pub const MC: &str = "1.20.1";

pub fn supported(loader: &str, mc: &str) -> bool {
    loader == "fabric" && mc == MC
}

/// Keep the instance mods folder in sync with the "Potato Client" setting.
pub async fn sync(mods: &ModService, dir: &Path, enabled: bool) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            if n.starts_with("potato-client-") && n != FILE {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
    let target = dir.join(FILE);
    if !enabled {
        let _ = std::fs::remove_file(&target);
        return Ok(());
    }
    let same = std::fs::metadata(&target).map(|m| m.len() == JAR.len() as u64).unwrap_or(false);
    if !same {
        std::fs::write(&target, JAR)?;
    }
    let has_api = std::fs::read_dir(dir)
        .map(|rd| rd.flatten().any(|e| e.file_name().to_string_lossy().to_lowercase().starts_with("fabric-api")))
        .unwrap_or(false);
    if !has_api {
        mods.install_project("fabric-api", MC, "fabric", dir, &mut HashSet::new()).await?;
    }
    Ok(())
}

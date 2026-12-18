//! Loader adapters. Add a new loader = new module implementing `LoaderAdapter` + one line in `get()`.
use crate::bail;
use crate::error::{Error, Result};
use crate::http::Progress;
use crate::java::JavaService;
use crate::paths::Paths;
use crate::version::{LaunchParams, VersionService};
use async_trait::async_trait;

mod fabric;
mod forge;
mod neoforge;
mod vanilla;

/// Dependency container handed to adapters.
#[derive(Clone)]
pub struct Ctx {
    pub paths: Paths,
    pub http: reqwest::Client,
    pub versions: VersionService,
    pub java: JavaService,
}

#[async_trait]
pub trait LoaderAdapter: Send + Sync {
    fn id(&self) -> &'static str;
    fn name(&self) -> &'static str;
    /// Loader versions for a Minecraft version, newest/recommended first.
    async fn loader_versions(&self, ctx: &Ctx, mc: &str) -> Result<Vec<String>>;
    /// Installs everything needed; returns the version id to launch.
    async fn install(&self, ctx: &Ctx, mc: &str, loader_version: Option<&str>, progress: &Progress) -> Result<String>;
    /// Spawns the game (default: shared launch pipeline).
    async fn launch(&self, ctx: &Ctx, version_id: &str, params: &LaunchParams) -> Result<tokio::process::Child> {
        ctx.versions.build_launch(version_id, params)?.spawn()
    }
}

pub fn get(id: &str) -> Option<Box<dyn LoaderAdapter>> {
    match id {
        "vanilla" => Some(Box::new(vanilla::Vanilla)),
        "fabric" => Some(Box::new(fabric::Fabric)),
        "forge" => Some(Box::new(forge::Forge)),
        "neoforge" => Some(Box::new(neoforge::NeoForge)),
        _ => None,
    }
}

pub fn all() -> Vec<(&'static str, &'static str)> {
    ["vanilla", "fabric", "forge", "neoforge"].iter().filter_map(|i| get(i)).map(|a| (a.id(), a.name())).collect()
}

pub fn require(id: &str) -> Result<Box<dyn LoaderAdapter>> {
    get(id).ok_or_else(|| Error::msg(format!("unknown loader '{id}'")))
}

/// Shared by Forge/NeoForge: run the official installer headlessly against the shared game dir.
pub(crate) async fn run_installer(ctx: &Ctx, mc: &str, url: &str, file: &str, progress: &Progress) -> Result<()> {
    let jar = ctx.paths.cache().join(file);
    crate::http::download_ex(&ctx.http, url, &jar, None, None, Some((progress, "Loader installer"))).await?;
    let java_major = ctx.versions.required_java(mc)?;
    let java = ctx.java.ensure(java_major, progress).await?;
    let game = ctx.paths.game();
    std::fs::create_dir_all(&game)?;
    let profiles = game.join("launcher_profiles.json");
    if !profiles.exists() {
        std::fs::write(&profiles, br#"{"profiles":{},"version":3}"#)?;
    }
    crate::http::emit(progress, "Running loader installer (may take a few minutes)", 0, 0);
    let mut cmd = tokio::process::Command::new(&java);
    cmd.arg("-jar").arg(&jar).arg("--installClient").arg(&game).current_dir(&game);
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000);
    let out = cmd.output().await.map_err(|e| Error::msg(format!("cannot run installer: {e}")))?;
    let text = format!("{}\n{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    crate::log_info!("installer output (tail): {}", text.lines().rev().take(15).collect::<Vec<_>>().join(" | "));
    if !out.status.success() {
        let tail: Vec<&str> = text.lines().rev().take(6).collect();
        bail!("loader installer failed: {}", tail.into_iter().rev().collect::<Vec<_>>().join(" / "));
    }
    Ok(())
}

pub(crate) fn find_installed(ctx: &Ctx, needle_all: &[&str]) -> Option<String> {
    let rd = std::fs::read_dir(ctx.paths.versions()).ok()?;
    rd.filter_map(|e| e.ok())
        .filter(|e| e.path().is_dir())
        .filter_map(|e| e.file_name().into_string().ok())
        .find(|n| needle_all.iter().all(|s| n.contains(s)) && ctx.versions.json_path(n).exists())
}

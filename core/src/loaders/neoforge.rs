use super::{run_installer, Ctx, LoaderAdapter};
use crate::bail;
use crate::error::Result;
use crate::http::{get_json, Progress};
use async_trait::async_trait;
use serde_json::Value;

pub struct NeoForge;

/// "1.21.1" -> "21.1.", "1.21" -> "21.0.", "1.20.4" -> "20.4."
fn version_prefix(mc: &str) -> Option<String> {
    let mut it = mc.split('.');
    if it.next()? != "1" {
        return None;
    }
    let major = it.next()?;
    let minor = it.next().unwrap_or("0");
    Some(format!("{major}.{minor}."))
}

#[async_trait]
impl LoaderAdapter for NeoForge {
    fn id(&self) -> &'static str {
        "neoforge"
    }
    fn name(&self) -> &'static str {
        "NeoForge"
    }

    async fn loader_versions(&self, ctx: &Ctx, mc: &str) -> Result<Vec<String>> {
        let Some(prefix) = version_prefix(mc) else { return Ok(vec![]) };
        let v: Value = get_json(&ctx.http, "https://maven.neoforged.net/api/maven/versions/releases/net/neoforged/neoforge").await?;
        let mut all: Vec<String> = v["versions"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .filter_map(|x| x.as_str().map(String::from))
            .filter(|s| s.starts_with(&prefix))
            .collect();
        all.reverse(); // API is oldest -> newest
        let (stable, beta): (Vec<String>, Vec<String>) = all.into_iter().partition(|s| !s.contains('-'));
        Ok(stable.into_iter().chain(beta).collect())
    }

    async fn install(&self, ctx: &Ctx, mc: &str, lv: Option<&str>, progress: &Progress) -> Result<String> {
        let ver = match lv.filter(|s| !s.is_empty()) {
            Some(l) => l.to_string(),
            None => match self.loader_versions(ctx, mc).await?.into_iter().next() {
                Some(l) => l,
                None => bail!("NeoForge is not available for Minecraft {mc} (supported: 1.20.2+)"),
            },
        };
        let id = format!("neoforge-{ver}");
        ctx.versions.install_vanilla(mc, progress).await?;
        if !ctx.versions.json_path(&id).exists() {
            let url = format!("https://maven.neoforged.net/releases/net/neoforged/neoforge/{ver}/neoforge-{ver}-installer.jar");
            run_installer(ctx, mc, &url, &format!("neoforge-{ver}-installer.jar"), progress).await?;
            if !ctx.versions.json_path(&id).exists() {
                bail!("NeoForge installer finished but profile '{id}' was not created");
            }
        }
        let merged = ctx.versions.load_merged(&id)?;
        ctx.versions.install_libraries(&merged, progress).await?;
        Ok(id)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn prefix() {
        assert_eq!(super::version_prefix("1.21.1").unwrap(), "21.1.");
        assert_eq!(super::version_prefix("1.21").unwrap(), "21.0.");
    }
}

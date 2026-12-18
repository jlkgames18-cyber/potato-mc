use super::{Ctx, LoaderAdapter};
use crate::bail;
use crate::error::Result;
use crate::http::{get_json, Progress};
use async_trait::async_trait;
use serde_json::Value;

pub struct Fabric;

#[async_trait]
impl LoaderAdapter for Fabric {
    fn id(&self) -> &'static str {
        "fabric"
    }
    fn name(&self) -> &'static str {
        "Fabric"
    }

    async fn loader_versions(&self, ctx: &Ctx, mc: &str) -> Result<Vec<String>> {
        let v: Value = get_json(&ctx.http, &format!("https://meta.fabricmc.net/v2/versions/loader/{mc}")).await?;
        let mut stable: Vec<String> = vec![];
        let mut other: Vec<String> = vec![];
        for e in v.as_array().cloned().unwrap_or_default() {
            let Some(ver) = e["loader"]["version"].as_str() else { continue };
            if e["loader"]["stable"].as_bool().unwrap_or(false) {
                stable.push(ver.into());
            } else {
                other.push(ver.into());
            }
        }
        stable.extend(other);
        Ok(stable)
    }

    async fn install(&self, ctx: &Ctx, mc: &str, lv: Option<&str>, progress: &Progress) -> Result<String> {
        let loader = match lv.filter(|s| !s.is_empty()) {
            Some(l) => l.to_string(),
            None => match self.loader_versions(ctx, mc).await?.into_iter().next() {
                Some(l) => l,
                None => bail!("Fabric does not support Minecraft {mc}"),
            },
        };
        ctx.versions.install_vanilla(mc, progress).await?;
        let text = ctx
            .http
            .get(format!("https://meta.fabricmc.net/v2/versions/loader/{mc}/{loader}/profile/json"))
            .send()
            .await?
            .error_for_status()?
            .text()
            .await?;
        let profile: Value = serde_json::from_str(&text)?;
        let Some(id) = profile["id"].as_str().map(String::from) else { bail!("invalid Fabric profile") };
        let p = ctx.versions.json_path(&id);
        std::fs::create_dir_all(p.parent().unwrap())?;
        std::fs::write(&p, text)?;
        let merged = ctx.versions.load_merged(&id)?;
        ctx.versions.install_libraries(&merged, progress).await?;
        Ok(id)
    }
}

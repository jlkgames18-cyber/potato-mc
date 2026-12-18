use super::{find_installed, run_installer, Ctx, LoaderAdapter};
use crate::bail;
use crate::error::Result;
use crate::http::Progress;
use async_trait::async_trait;

pub struct Forge;

const META: &str = "https://maven.minecraftforge.net/net/minecraftforge/forge/maven-metadata.xml";

pub(crate) fn xml_versions(xml: &str) -> Vec<String> {
    xml.split("<version>")
        .skip(1)
        .filter_map(|s| s.split("</version>").next())
        .map(|s| s.trim().to_string())
        .collect()
}

#[async_trait]
impl LoaderAdapter for Forge {
    fn id(&self) -> &'static str {
        "forge"
    }
    fn name(&self) -> &'static str {
        "Forge"
    }

    /// Returns versions like "47.2.0" (the part after "<mc>-"), newest first.
    async fn loader_versions(&self, ctx: &Ctx, mc: &str) -> Result<Vec<String>> {
        let xml = ctx.http.get(META).send().await?.error_for_status()?.text().await?;
        let prefix = format!("{mc}-");
        let mut v: Vec<String> = xml_versions(&xml)
            .into_iter()
            .filter_map(|s| s.strip_prefix(&prefix).map(String::from))
            .collect();
        v.reverse();
        // put the "recommended" build first when promotions are reachable
        if let Ok(r) = ctx.http.get("https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json").send().await {
            if let Ok(j) = r.json::<serde_json::Value>().await {
                let rec = j["promos"][format!("{mc}-recommended")].as_str().map(String::from);
                if let Some(rec) = rec {
                    if let Some(pos) = v.iter().position(|x| *x == rec) {
                        let item = v.remove(pos);
                        v.insert(0, item);
                    }
                }
            }
        }
        Ok(v)
    }

    async fn install(&self, ctx: &Ctx, mc: &str, lv: Option<&str>, progress: &Progress) -> Result<String> {
        let ver = match lv.filter(|s| !s.is_empty()) {
            Some(l) => l.to_string(),
            None => match self.loader_versions(ctx, mc).await?.into_iter().next() {
                Some(l) => l,
                None => bail!("Forge is not available for Minecraft {mc}"),
            },
        };
        if let Some(id) = find_installed(ctx, &["forge", &ver]) {
            ctx.versions.install_vanilla(mc, progress).await?;
            return Ok(id);
        }
        ctx.versions.install_vanilla(mc, progress).await?;
        let full = format!("{mc}-{ver}");
        let url = format!("https://maven.minecraftforge.net/net/minecraftforge/forge/{full}/forge-{full}-installer.jar");
        run_installer(ctx, mc, &url, &format!("forge-{full}-installer.jar"), progress).await?;
        let Some(id) = find_installed(ctx, &["forge", &ver]) else {
            bail!("Forge installer finished but no version profile was created");
        };
        let merged = ctx.versions.load_merged(&id)?;
        ctx.versions.install_libraries(&merged, progress).await?;
        Ok(id)
    }
}

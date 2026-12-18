use super::{Ctx, LoaderAdapter};
use crate::error::Result;
use crate::http::Progress;
use async_trait::async_trait;

pub struct Vanilla;

#[async_trait]
impl LoaderAdapter for Vanilla {
    fn id(&self) -> &'static str {
        "vanilla"
    }
    fn name(&self) -> &'static str {
        "Vanilla"
    }
    async fn loader_versions(&self, _ctx: &Ctx, _mc: &str) -> Result<Vec<String>> {
        Ok(vec![])
    }
    async fn install(&self, ctx: &Ctx, mc: &str, _lv: Option<&str>, progress: &Progress) -> Result<String> {
        ctx.versions.install_vanilla(mc, progress).await?;
        Ok(mc.to_string())
    }
}

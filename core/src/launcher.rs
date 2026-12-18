//! Core: dependency container + the end-to-end "Play" pipeline.
use crate::accounts::Accounts;
use crate::auth::{offline_session, AuthService, Session};
use crate::config::Config;
use crate::error::Result;
use crate::http::{self, emit, Progress};
use crate::java::JavaService;
use crate::jvm;
use crate::loaders::{self, Ctx};
use crate::mods::ModService;
use crate::paths::Paths;
use crate::process;
use crate::version::{LaunchParams, VersionService};
use crate::{bail, log_error, log_info};
use std::path::PathBuf;
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, BufReader};

/// (state, exit_code) — states: auth, install, java, closing, running, exited
pub type StateSink = Arc<dyn Fn(&str, Option<i32>) + Send + Sync>;

#[derive(Clone)]
pub struct Core {
    pub paths: Paths,
    pub ctx: Ctx,
    pub auth: AuthService,
    pub mods: ModService,
}

impl Core {
    pub fn new(paths: Paths) -> Self {
        crate::logger::init(paths.logs());
        let http = http::client();
        let versions = VersionService::new(paths.clone(), http.clone());
        let java = JavaService::new(paths.clone(), http.clone());
        Self {
            ctx: Ctx { paths: paths.clone(), http: http.clone(), versions, java },
            auth: AuthService::new(http.clone()),
            mods: ModService::new(http),
            paths,
        }
    }

    pub fn config(&self) -> Config {
        Config::load(&self.paths)
    }

    pub async fn session(&self, cfg: &Config) -> Result<Session> {
        if cfg.account_kind == "microsoft" {
            self.auth.session_from_stored(&cfg.ms_client_id).await
        } else {
            let acc = Accounts::load(&self.paths);
            let name = if acc.active.is_empty() { cfg.username.clone() } else { acc.active };
            offline_session(&name)
        }
    }

    pub async fn launch(&self, cfg: &Config, progress: Progress, state: StateSink) -> Result<()> {
        if cfg.mc_version.is_empty() {
            bail!("select a Minecraft version first");
        }
        let adapter = loaders::require(&cfg.loader)?;
        state("auth", None);
        let session = self.session(cfg).await?;

        state("install", None);
        let lv = (!cfg.loader_version.is_empty()).then_some(cfg.loader_version.as_str());
        let vid = adapter.install(&self.ctx, &cfg.mc_version, lv, &progress).await?;

        if cfg.loader == "fabric" && cfg.mc_version == crate::potato::MC {
            let dir = self.paths.mods_dir(&cfg.loader, &cfg.mc_version);
            if let Err(e) = crate::potato::sync(&self.mods, &dir, cfg.potato_client).await {
                crate::log_warn!("Potato Client sync failed: {e}");
            }
        }

        state("java", None);
        let major = self.ctx.versions.required_java(&vid)?;
        let java: PathBuf = if cfg.java_path.trim().is_empty() {
            self.ctx.java.ensure(major, &progress).await?
        } else {
            PathBuf::from(cfg.java_path.trim())
        };

        let hw = jvm::detect_hardware(false);
        let plan = jvm::tune(&hw, major, cfg.ram_mb, &cfg.jvm_args);
        log_info!("launching {vid} with Java {major}, heap {}M, gc {}", plan.xmx_mb, plan.gc);

        let closed = if cfg.closer.enabled && !cfg.closer.processes.is_empty() {
            state("closing", None);
            let (names, t) = (cfg.closer.processes.clone(), cfg.closer.timeout_secs.max(1));
            tokio::task::spawn_blocking(move || process::close(&names, t)).await.unwrap_or_default()
        } else {
            vec![]
        };

        let mut flags = plan.flags.clone();
        if cfg.xms_mb > 0 && !flags.is_empty() {
            flags.retain(|f| !f.starts_with("-Xms"));
            flags.insert(0, format!("-Xms{}M", cfg.xms_mb.min(plan.xmx_mb).max(128)));
        }
        flags.push(format!("-Dpotatomc.accounts={}", self.paths.accounts_file().to_string_lossy()));
        flags.push(format!("-Dpotatomc.skins={}", self.paths.skins().to_string_lossy()));
        let mut game_args: Vec<String> = vec![];
        if cfg.fullscreen {
            game_args.push("--fullscreen".into());
        } else if cfg.width >= 320 && cfg.height >= 240 {
            game_args.extend(["--width".to_string(), cfg.width.to_string(), "--height".to_string(), cfg.height.to_string()]);
        }
        let params = LaunchParams {
            session,
            java,
            jvm_flags: flags,
            game_dir: self.paths.instance(&cfg.loader, &cfg.mc_version),
            game_args,
        };
        let mut child = match adapter.launch(&self.ctx, &vid, &params).await {
            Ok(c) => c,
            Err(e) => {
                process::relaunch(&closed);
                return Err(e);
            }
        };
        emit(&progress, "Starting", 1, 1);
        state("running", None);

        let relaunch = cfg.closer.relaunch;
        tokio::spawn(async move {
            // drain output so the game never blocks on a full pipe; keep only error lines
            let mut tasks = vec![];
            if let Some(o) = child.stdout.take() {
                tasks.push(tokio::spawn(drain(BufReader::new(o))));
            }
            if let Some(e) = child.stderr.take() {
                tasks.push(tokio::spawn(drain(BufReader::new(e))));
            }
            let code = child.wait().await.ok().and_then(|s| s.code());
            for t in tasks {
                let _ = t.await;
            }
            log_info!("game exited with code {code:?}");
            if relaunch && !closed.is_empty() {
                let _ = tokio::task::spawn_blocking(move || process::relaunch(&closed)).await;
            }
            state("exited", code);
        });
        Ok(())
    }
}

async fn drain<R: tokio::io::AsyncRead + Unpin>(r: BufReader<R>) {
    let mut lines = r.lines();
    let mut kept = 0;
    while let Ok(Some(l)) = lines.next_line().await {
        if kept < 100 && (l.contains("Exception") || l.contains("[ERROR]") || l.contains("/ERROR]")) {
            kept += 1;
            log_error!("game: {l}");
        }
    }
}

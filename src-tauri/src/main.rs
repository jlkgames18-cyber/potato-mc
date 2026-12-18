#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use potatomc_core::auth::{self, DeviceCode};
use potatomc_core::config::Config;
use potatomc_core::error::Error;
use potatomc_core::http::Progress;
use potatomc_core::jvm::{self, Hardware, JvmPlan};
use potatomc_core::launcher::StateSink;
use potatomc_core::mods::{AddResult, ModHit, ModInfo, PackResult, UpdateInfo};
use potatomc_core::paths::Paths;
use potatomc_core::process::{self, ProcInfo};
use potatomc_core::version::ManifestEntry;
use potatomc_core::{bail, i18n, loaders, Core};
use serde::Serialize;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, State};

struct AppState {
    core: Core,
    device: Mutex<Option<DeviceCode>>,
    busy: Arc<AtomicBool>,
}

type R<T> = std::result::Result<T, Error>;

#[derive(Serialize)]
struct Init {
    config: Config,
    language: String,
    rtl: bool,
    langs: Vec<(&'static str, &'static str)>,
    loaders: Vec<(&'static str, &'static str)>,
    root: String,
}

fn mods_dir(st: &AppState, loader: &str, mc: &str) -> R<PathBuf> {
    let ok_mc = !mc.is_empty() && mc.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));
    if loaders::get(loader).is_none() || !ok_mc {
        bail!("invalid loader or version");
    }
    if loader == "vanilla" {
        bail!("vanilla does not support mods");
    }
    Ok(st.core.paths.mods_dir(loader, mc))
}

fn progress_sink(app: &AppHandle) -> Progress {
    let a = app.clone();
    Arc::new(move |p| {
        let _ = a.emit("progress", p);
    })
}

#[tauri::command]
fn get_init(st: State<'_, AppState>) -> Init {
    let config = st.core.config();
    let language = if config.language.is_empty() { i18n::detect() } else { config.language.clone() };
    Init {
        rtl: i18n::is_rtl(&language),
        language,
        config,
        langs: i18n::LANGS.to_vec(),
        loaders: loaders::all(),
        root: st.core.paths.root.to_string_lossy().into(),
    }
}

#[tauri::command]
fn get_locale(lang: String) -> String {
    i18n::get(&lang).to_string()
}

#[tauri::command]
fn save_config(st: State<'_, AppState>, config: Config) -> R<()> {
    config.save(&st.core.paths)
}

#[tauri::command]
async fn list_versions(st: State<'_, AppState>, include_snapshots: bool) -> R<Vec<ManifestEntry>> {
    st.core.ctx.versions.list_versions(include_snapshots).await
}

#[tauri::command]
async fn loader_versions(st: State<'_, AppState>, loader: String, mc: String) -> R<Vec<String>> {
    loaders::require(&loader)?.loader_versions(&st.core.ctx, &mc).await
}

#[tauri::command]
async fn hardware() -> R<Hardware> {
    tokio::task::spawn_blocking(|| jvm::detect_hardware(true)).await.map_err(|e| Error::msg(e.to_string()))
}

#[tauri::command]
async fn jvm_plan(st: State<'_, AppState>, config: Config) -> R<(Hardware, JvmPlan)> {
    let _ = &st;
    tokio::task::spawn_blocking(move || {
        let hw = jvm::detect_hardware(true);
        let plan = jvm::tune(&hw, 17, config.ram_mb, &config.jvm_args);
        (hw, plan)
    })
    .await
    .map_err(|e| Error::msg(e.to_string()))
}

#[tauri::command]
async fn launch(app: AppHandle, st: State<'_, AppState>) -> R<()> {
    if st.busy.swap(true, Ordering::SeqCst) {
        bail!("a launch is already in progress");
    }
    let cfg = st.core.config();
    let busy = st.busy.clone();
    let a = app.clone();
    let sink: StateSink = Arc::new(move |s, code| {
        if s == "exited" {
            busy.store(false, Ordering::SeqCst);
        }
        let _ = a.emit("game-state", serde_json::json!({ "state": s, "code": code }));
    });
    let r = st.core.launch(&cfg, progress_sink(&app), sink).await;
    if let Err(e) = &r {
        potatomc_core::log_error!("launch failed: {e}");
        st.busy.store(false, Ordering::SeqCst);
    }
    r
}

#[tauri::command]
fn open_logs(st: State<'_, AppState>) {
    let dir = st.core.paths.logs();
    let _ = std::fs::create_dir_all(&dir);
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer").arg(&dir).spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = std::process::Command::new("xdg-open").arg(&dir).spawn();
    }
}

// ---------- auth ----------

#[tauri::command]
async fn ms_start(st: State<'_, AppState>) -> R<DeviceCode> {
    let cfg = st.core.config();
    let dc = st.core.auth.start_device_code(&cfg.ms_client_id).await?;
    *st.device.lock().unwrap() = Some(dc.clone());
    Ok(dc)
}

#[tauri::command]
async fn ms_finish(st: State<'_, AppState>) -> R<String> {
    let dc = st.device.lock().unwrap().clone();
    let Some(dc) = dc else { bail!("no sign-in in progress") };
    let mut cfg = st.core.config();
    let s = st.core.auth.finish_device_code(&cfg.ms_client_id, &dc).await?;
    cfg.account_kind = "microsoft".into();
    cfg.username = s.username.clone();
    cfg.save(&st.core.paths)?;
    Ok(s.username)
}

#[tauri::command]
fn ms_logout(st: State<'_, AppState>) -> R<()> {
    auth::clear_refresh_token();
    let mut cfg = st.core.config();
    cfg.account_kind = "offline".into();
    cfg.save(&st.core.paths)
}

// ---------- mods ----------

#[tauri::command]
fn list_mods(st: State<'_, AppState>, loader: String, mc: String) -> R<Vec<ModInfo>> {
    st.core.mods.list(&mods_dir(&st, &loader, &mc)?)
}

#[tauri::command]
async fn search_mods(st: State<'_, AppState>, query: String, loader: String, mc: String, source: String) -> R<Vec<ModHit>> {
    mods_dir(&st, &loader, &mc)?;
    if source == "curseforge" {
        let key = st.core.config().curseforge_key;
        st.core.mods.cf_search(&key, &query, &mc, &loader).await
    } else {
        st.core.mods.search(&query, &mc, &loader, 20).await
    }
}

#[tauri::command]
async fn install_mod(st: State<'_, AppState>, project_id: String, source: String, loader: String, mc: String) -> R<Vec<String>> {
    let dir = mods_dir(&st, &loader, &mc)?;
    std::fs::create_dir_all(&dir)?;
    if source == "curseforge" {
        let key = st.core.config().curseforge_key;
        Ok(vec![st.core.mods.cf_install(&key, &project_id, &mc, &loader, &dir).await?])
    } else {
        st.core.mods.install_project(&project_id, &mc, &loader, &dir, &mut HashSet::new()).await
    }
}

#[tauri::command]
fn remove_mod(st: State<'_, AppState>, loader: String, mc: String, file: String) -> R<()> {
    st.core.mods.remove(&mods_dir(&st, &loader, &mc)?, &file)
}

#[tauri::command]
fn toggle_mod(st: State<'_, AppState>, loader: String, mc: String, file: String) -> R<String> {
    st.core.mods.toggle(&mods_dir(&st, &loader, &mc)?, &file)
}

#[tauri::command]
fn add_mod_files(st: State<'_, AppState>, loader: String, mc: String, paths: Vec<String>) -> R<Vec<AddResult>> {
    st.core.mods.add_files(&mods_dir(&st, &loader, &mc)?, &loader, &paths)
}

#[tauri::command]
async fn install_fps_pack(app: AppHandle, st: State<'_, AppState>, loader: String, mc: String) -> R<Vec<PackResult>> {
    let dir = mods_dir(&st, &loader, &mc)?;
    st.core.mods.install_fps_pack(&dir, &mc, &loader, &progress_sink(&app)).await
}

#[tauri::command]
async fn check_mod_updates(st: State<'_, AppState>, loader: String, mc: String) -> R<Vec<UpdateInfo>> {
    st.core.mods.check_updates(&mods_dir(&st, &loader, &mc)?, &mc, &loader).await
}

#[tauri::command]
async fn apply_mod_update(st: State<'_, AppState>, loader: String, mc: String, info: UpdateInfo) -> R<()> {
    st.core.mods.apply_update(&mods_dir(&st, &loader, &mc)?, &info).await
}

// ---------- background closer ----------

#[tauri::command]
async fn list_processes() -> R<Vec<ProcInfo>> {
    tokio::task::spawn_blocking(process::list).await.map_err(|e| Error::msg(e.to_string()))
}

fn main() {
    let core = Core::new(Paths::new());
    potatomc_core::log_info!("PotatoMc {} started", env!("CARGO_PKG_VERSION"));
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState { core, device: Mutex::new(None), busy: Arc::new(AtomicBool::new(false)) })
        .invoke_handler(tauri::generate_handler![
            get_init,
            get_locale,
            save_config,
            list_versions,
            loader_versions,
            hardware,
            jvm_plan,
            launch,
            open_logs,
            ms_start,
            ms_finish,
            ms_logout,
            list_mods,
            search_mods,
            install_mod,
            remove_mod,
            toggle_mod,
            add_mod_files,
            install_fps_pack,
            check_mod_updates,
            apply_mod_update,
            list_processes,
        ])
        .run(tauri::generate_context!())
        .expect("error while running PotatoMc");
}

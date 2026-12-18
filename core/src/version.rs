//! VersionService: Mojang manifest, client/libraries/assets download, launch command building.
use crate::auth::Session;
use crate::bail;
use crate::error::{Error, Result};
use crate::http::{download, download_ex, emit, get_json, Progress};
use crate::paths::{os_name, Paths};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

const MANIFEST_URL: &str = "https://launchermeta.mojang.com/mc/game/version_manifest_v2.json";
const MIN_VERSION: &str = "1.8.9";
pub const LAUNCHER_NAME: &str = "PotatoMc";
pub const LAUNCHER_VERSION: &str = "0.1.0";

#[derive(Deserialize, Serialize, Clone, Debug)]
pub struct ManifestEntry {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub url: String,
    #[serde(default)]
    pub sha1: String,
    #[serde(rename = "releaseTime", default)]
    pub release_time: String,
}

#[derive(Deserialize, Serialize)]
struct Manifest {
    versions: Vec<ManifestEntry>,
}

#[derive(Clone)]
pub struct VersionService {
    paths: Paths,
    http: reqwest::Client,
}

pub struct LaunchParams {
    pub session: Session,
    pub java: PathBuf,
    pub jvm_flags: Vec<String>,
    pub game_dir: PathBuf,
    pub game_args: Vec<String>,
}

pub struct LaunchSpec {
    pub java: PathBuf,
    pub args: Vec<String>,
    pub game_dir: PathBuf,
}

impl LaunchSpec {
    pub fn spawn(&self) -> Result<tokio::process::Child> {
        std::fs::create_dir_all(&self.game_dir)?;
        let mut cmd = tokio::process::Command::new(&self.java);
        cmd.args(&self.args)
            .current_dir(&self.game_dir)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .kill_on_drop(false);
        #[cfg(windows)]
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        cmd.spawn().map_err(|e| Error::msg(format!("cannot start Java ({}): {e}", self.java.display())))
    }
}

// ---------- rules / libraries ----------

pub fn rules_allow(rules: Option<&Value>) -> bool {
    let Some(arr) = rules.and_then(|r| r.as_array()) else { return true };
    if arr.is_empty() {
        return true;
    }
    let mut allowed = false;
    for r in arr {
        if rule_matches(r) {
            allowed = r["action"].as_str() == Some("allow");
        }
    }
    allowed
}

fn rule_matches(r: &Value) -> bool {
    if let Some(os) = r.get("os") {
        if let Some(n) = os.get("name").and_then(|v| v.as_str()) {
            if n != os_name() {
                return false;
            }
        }
        if let Some(a) = os.get("arch").and_then(|v| v.as_str()) {
            if !matches!(a, "x64" | "amd64" | "x86_64") {
                return false;
            }
        }
    }
    if let Some(f) = r.get("features").and_then(|f| f.as_object()) {
        if !f.is_empty() {
            return false; // we enable no optional launcher features
        }
    }
    true
}

#[derive(Debug, Clone)]
pub struct LibFile {
    pub path: String,
    pub url: String,
    pub sha1: Option<String>,
    pub size: Option<u64>,
    pub native: bool,
}

fn maven_path(name: &str) -> Option<String> {
    let (coords, ext) = match name.split_once('@') {
        Some((c, e)) => (c, e),
        None => (name, "jar"),
    };
    let p: Vec<&str> = coords.split(':').collect();
    if p.len() < 3 {
        return None;
    }
    let (g, a, v) = (p[0].replace('.', "/"), p[1], p[2]);
    let cls = p.get(3).map(|c| format!("-{c}")).unwrap_or_default();
    Some(format!("{g}/{a}/{v}/{a}-{v}{cls}.{ext}"))
}

pub fn lib_files(lib: &Value) -> Vec<LibFile> {
    if !rules_allow(lib.get("rules")) {
        return vec![];
    }
    let mut out = vec![];
    let name = lib["name"].as_str().unwrap_or_default();
    if let Some(a) = lib.pointer("/downloads/artifact") {
        let path = a["path"].as_str().map(String::from).or_else(|| maven_path(name));
        if let Some(path) = path {
            out.push(LibFile {
                path: path.clone(),
                url: a["url"].as_str().unwrap_or_default().into(),
                sha1: a["sha1"].as_str().map(String::from),
                size: a["size"].as_u64(),
                native: path.contains("natives-windows") || path.contains("natives-linux"),
            });
        }
    } else if lib.get("downloads").is_none() {
        if let Some(path) = maven_path(name) {
            let base = lib["url"].as_str().unwrap_or("https://libraries.minecraft.net/");
            let base = if base.ends_with('/') { base.to_string() } else { format!("{base}/") };
            out.push(LibFile {
                url: format!("{base}{path}"),
                path,
                sha1: lib["sha1"].as_str().map(String::from),
                size: None,
                native: false,
            });
        }
    }
    if let Some(key) = lib.pointer(&format!("/natives/{}", os_name())).and_then(|v| v.as_str()) {
        let key = key.replace("${arch}", "64");
        if let Some(c) = lib["downloads"]["classifiers"].get(&key) {
            if let Some(path) = c["path"].as_str() {
                out.push(LibFile {
                    path: path.into(),
                    url: c["url"].as_str().unwrap_or_default().into(),
                    sha1: c["sha1"].as_str().map(String::from),
                    size: c["size"].as_u64(),
                    native: true,
                });
            }
        }
    }
    out
}

fn lib_key(name: &str) -> String {
    let p: Vec<&str> = name.split(':').collect();
    match p.len() {
        0..=2 => name.to_string(),
        3 => format!("{}:{}", p[0], p[1]),
        _ => format!("{}:{}:{}", p[0], p[1], p[3]),
    }
}

struct DlItem {
    url: String,
    dest: PathBuf,
    sha1: Option<String>,
    size: Option<u64>,
}

impl VersionService {
    pub fn new(paths: Paths, http: reqwest::Client) -> Self {
        Self { paths, http }
    }

    // ---------- manifest ----------

    async fn manifest(&self) -> Result<Vec<ManifestEntry>> {
        let cache = self.paths.cache().join("version_manifest_v2.json");
        match get_json::<Manifest>(&self.http, MANIFEST_URL).await {
            Ok(m) => {
                let _ = std::fs::create_dir_all(self.paths.cache());
                let _ = std::fs::write(&cache, serde_json::to_vec(&m).unwrap_or_default());
                Ok(m.versions)
            }
            Err(e) => {
                crate::log_warn!("manifest fetch failed ({e}); trying cache");
                let s = std::fs::read_to_string(&cache)
                    .map_err(|_| Error::msg(format!("cannot reach Mojang and no cached version list: {e}")))?;
                Ok(serde_json::from_str::<Manifest>(&s)?.versions)
            }
        }
    }

    /// Releases (and optionally snapshots) from 1.8.9 up to the latest, newest first.
    pub async fn list_versions(&self, include_snapshots: bool) -> Result<Vec<ManifestEntry>> {
        let all = self.manifest().await?;
        let min_time = all.iter().find(|v| v.id == MIN_VERSION).map(|v| v.release_time.clone()).unwrap_or_default();
        Ok(all
            .into_iter()
            .filter(|v| v.release_time >= min_time && (v.kind == "release" || (include_snapshots && v.kind == "snapshot")))
            .collect())
    }

    // ---------- version json ----------

    pub fn json_path(&self, id: &str) -> PathBuf {
        self.paths.versions().join(id).join(format!("{id}.json"))
    }

    /// Reads `<id>.json`, recursively merging `inheritsFrom`.
    pub fn load_merged(&self, id: &str) -> Result<Value> {
        let p = self.json_path(id);
        let s = std::fs::read_to_string(&p).map_err(|e| Error::msg(format!("version '{id}' is not installed ({e})")))?;
        let mut child: Value = serde_json::from_str(&s)?;
        let Some(parent_id) = child["inheritsFrom"].as_str().map(String::from) else {
            child["_jarId"] = Value::String(id.into());
            return Ok(child);
        };
        let parent = self.load_merged(&parent_id)?;
        let mut m = parent.clone();
        for (k, v) in child.as_object().cloned().unwrap_or_default() {
            match k.as_str() {
                "libraries" | "arguments" => {}
                _ => {
                    m[&k] = v;
                }
            }
        }
        // libraries: child first, parent entries only if not already provided
        let mut libs: Vec<Value> = child["libraries"].as_array().cloned().unwrap_or_default();
        let mut seen: HashSet<String> = libs.iter().filter_map(|l| l["name"].as_str().map(lib_key)).collect();
        for l in parent["libraries"].as_array().cloned().unwrap_or_default() {
            if let Some(n) = l["name"].as_str() {
                if !seen.insert(lib_key(n)) {
                    continue;
                }
            }
            libs.push(l);
        }
        m["libraries"] = Value::Array(libs);
        // arguments: parent first, then child
        if child.get("arguments").is_some() || parent.get("arguments").is_some() {
            for kind in ["game", "jvm"] {
                let mut a = parent["arguments"][kind].as_array().cloned().unwrap_or_default();
                a.extend(child["arguments"][kind].as_array().cloned().unwrap_or_default());
                m["arguments"][kind] = Value::Array(a);
            }
        }
        Ok(m)
    }

    pub fn required_java(&self, id: &str) -> Result<u32> {
        Ok(self.load_merged(id)?["javaVersion"]["majorVersion"].as_u64().unwrap_or(8) as u32)
    }

    // ---------- install ----------

    pub async fn install_vanilla(&self, id: &str, progress: &Progress) -> Result<()> {
        let entries = self.manifest().await?;
        let Some(e) = entries.iter().find(|v| v.id == id) else {
            bail!("unknown Minecraft version '{id}'");
        };
        emit(progress, "Version metadata", 0, 1);
        let jp = self.json_path(id);
        download(&self.http, &e.url, &jp, if e.sha1.is_empty() { None } else { Some(&e.sha1) }, None).await?;
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&jp)?)?;

        if let Some(c) = v.pointer("/downloads/client") {
            let jar = self.paths.versions().join(id).join(format!("{id}.jar"));
            download_ex(
                &self.http,
                c["url"].as_str().unwrap_or_default(),
                &jar,
                c["sha1"].as_str(),
                c["size"].as_u64(),
                Some((progress, "Minecraft client")),
            )
            .await?;
        } else {
            bail!("version '{id}' has no client download");
        }
        self.install_libraries(&v, progress).await?;
        self.install_assets(&v, progress).await?;
        Ok(())
    }

    pub async fn install_libraries(&self, merged: &Value, progress: &Progress) -> Result<()> {
        let mut items = vec![];
        let mut seen = HashSet::new();
        for lib in merged["libraries"].as_array().cloned().unwrap_or_default() {
            for f in lib_files(&lib) {
                let dest = self.paths.libraries().join(&f.path);
                if f.url.is_empty() {
                    continue; // produced locally by a loader installer
                }
                if seen.insert(f.path.clone()) {
                    items.push(DlItem { url: f.url, dest, sha1: f.sha1, size: f.size });
                }
            }
        }
        self.download_many(items, "Libraries", progress).await
    }

    pub async fn install_assets(&self, v: &Value, progress: &Progress) -> Result<()> {
        // logging config
        if let Some(f) = v.pointer("/logging/client/file") {
            if let (Some(id), Some(url)) = (f["id"].as_str(), f["url"].as_str()) {
                let dest = self.paths.assets().join("log_configs").join(id);
                download(&self.http, url, &dest, f["sha1"].as_str(), f["size"].as_u64()).await?;
            }
        }
        let idx = &v["assetIndex"];
        let (Some(id), Some(url)) = (idx["id"].as_str(), idx["url"].as_str()) else {
            bail!("version has no asset index");
        };
        let ip = self.paths.assets().join("indexes").join(format!("{id}.json"));
        download(&self.http, url, &ip, idx["sha1"].as_str(), idx["size"].as_u64()).await?;
        let index: Value = serde_json::from_str(&std::fs::read_to_string(&ip)?)?;
        let mut seen = HashSet::new();
        let mut items = vec![];
        if let Some(objs) = index["objects"].as_object() {
            for (_name, o) in objs {
                let Some(hash) = o["hash"].as_str() else { continue };
                if !seen.insert(hash.to_string()) {
                    continue;
                }
                let sub = &hash[..2];
                items.push(DlItem {
                    url: format!("https://resources.download.minecraft.net/{sub}/{hash}"),
                    dest: self.paths.assets().join("objects").join(sub).join(hash),
                    sha1: Some(hash.to_string()),
                    size: o["size"].as_u64(),
                });
            }
        }
        self.download_many(items, "Assets", progress).await
    }

    async fn download_many(&self, items: Vec<DlItem>, stage: &str, progress: &Progress) -> Result<()> {
        let total = items.len() as u64;
        if total == 0 {
            return Ok(());
        }
        emit(progress, stage, 0, total);
        let http = self.http.clone();
        let mut stream = futures_util::stream::iter(items.into_iter().map(|it| {
            let http = http.clone();
            async move { download(&http, &it.url, &it.dest, it.sha1.as_deref(), it.size).await }
        }))
        .buffer_unordered(16);
        let mut done = 0u64;
        while let Some(r) = stream.next().await {
            r?;
            done += 1;
            if done % 8 == 0 || done == total {
                emit(progress, stage, done, total);
            }
        }
        Ok(())
    }

    // ---------- launch ----------

    fn extract_natives(&self, merged: &Value, dir: &Path) -> Result<()> {
        std::fs::create_dir_all(dir)?;
        for lib in merged["libraries"].as_array().cloned().unwrap_or_default() {
            for f in lib_files(&lib).into_iter().filter(|f| f.native) {
                let jar = self.paths.libraries().join(&f.path);
                let Ok(file) = std::fs::File::open(&jar) else { continue };
                let mut z = zip::ZipArchive::new(file)?;
                for i in 0..z.len() {
                    let mut e = z.by_index(i)?;
                    let name = e.name().to_string();
                    let lower = name.to_lowercase();
                    if e.is_dir() || name.starts_with("META-INF") || !(lower.ends_with(".dll") || lower.ends_with(".so")) {
                        continue;
                    }
                    let Some(file_name) = Path::new(&name).file_name() else { continue };
                    let out = dir.join(file_name);
                    if out.exists() {
                        continue;
                    }
                    let mut o = std::fs::File::create(out)?;
                    std::io::copy(&mut e, &mut o)?;
                }
            }
        }
        Ok(())
    }

    pub fn build_launch(&self, id: &str, p: &LaunchParams) -> Result<LaunchSpec> {
        let v = self.load_merged(id)?;
        let jar_id = v["_jarId"].as_str().unwrap_or(id).to_string();
        let natives = self.paths.versions().join(id).join("natives");
        self.extract_natives(&v, &natives)?;

        let sep = if cfg!(windows) { ";" } else { ":" };
        let mut cp: Vec<String> = vec![];
        for lib in v["libraries"].as_array().cloned().unwrap_or_default() {
            for f in lib_files(&lib).into_iter().filter(|f| !f.native || lib.get("natives").is_none()) {
                let full = self.paths.libraries().join(&f.path);
                let s = full.to_string_lossy().to_string();
                if !cp.contains(&s) {
                    cp.push(s);
                }
            }
        }
        cp.push(self.paths.versions().join(&jar_id).join(format!("{jar_id}.jar")).to_string_lossy().into());

        let assets_root = self.paths.assets();
        let mut vars: HashMap<&str, String> = HashMap::new();
        vars.insert("auth_player_name", p.session.username.clone());
        vars.insert("version_name", id.into());
        vars.insert("game_directory", p.game_dir.to_string_lossy().into());
        vars.insert("assets_root", assets_root.to_string_lossy().into());
        vars.insert("game_assets", assets_root.to_string_lossy().into());
        vars.insert("assets_index_name", v["assetIndex"]["id"].as_str().unwrap_or("legacy").into());
        vars.insert("auth_uuid", p.session.uuid.clone());
        vars.insert("auth_access_token", p.session.access_token.clone());
        vars.insert("auth_session", p.session.access_token.clone());
        vars.insert("clientid", "".into());
        vars.insert("auth_xuid", "0".into());
        vars.insert("user_type", p.session.user_type.clone());
        vars.insert("version_type", v["type"].as_str().unwrap_or("release").into());
        vars.insert("user_properties", "{}".into());
        vars.insert("natives_directory", natives.to_string_lossy().into());
        vars.insert("launcher_name", LAUNCHER_NAME.into());
        vars.insert("launcher_version", LAUNCHER_VERSION.into());
        vars.insert("classpath", cp.join(sep));
        vars.insert("classpath_separator", sep.into());
        vars.insert("library_directory", self.paths.libraries().to_string_lossy().into());
        vars.insert("resolution_width", "854".into());
        vars.insert("resolution_height", "480".into());

        let (jvm, game) = if v.get("arguments").is_some() {
            (collect_args(&v["arguments"]["jvm"], &vars), collect_args(&v["arguments"]["game"], &vars))
        } else {
            let legacy: Vec<String> = v["minecraftArguments"]
                .as_str()
                .unwrap_or_default()
                .split_whitespace()
                .map(|a| subst(a, &vars))
                .collect();
            (
                vec![
                    subst("-Djava.library.path=${natives_directory}", &vars),
                    subst("-Dminecraft.launcher.brand=${launcher_name}", &vars),
                    "-cp".into(),
                    subst("${classpath}", &vars),
                ],
                legacy,
            )
        };

        let mut args: Vec<String> = p.jvm_flags.clone();
        args.extend(jvm);
        if let (Some(arg), Some(fid)) = (v.pointer("/logging/client/argument").and_then(|a| a.as_str()), v.pointer("/logging/client/file/id").and_then(|a| a.as_str())) {
            let path = self.paths.assets().join("log_configs").join(fid);
            args.push(arg.replace("${path}", &path.to_string_lossy()));
        }
        let Some(main) = v["mainClass"].as_str() else { bail!("version json has no mainClass") };
        args.push(main.into());
        args.extend(game);
        args.extend(p.game_args.iter().cloned());
        Ok(LaunchSpec { java: p.java.clone(), args, game_dir: p.game_dir.clone() })
    }
}

fn subst(s: &str, vars: &HashMap<&str, String>) -> String {
    let mut out = s.to_string();
    for (k, v) in vars {
        let needle = format!("${{{k}}}");
        if out.contains(&needle) {
            out = out.replace(&needle, v);
        }
    }
    out
}

fn collect_args(arr: &Value, vars: &HashMap<&str, String>) -> Vec<String> {
    let mut out = vec![];
    for item in arr.as_array().cloned().unwrap_or_default() {
        match &item {
            Value::String(s) => out.push(subst(s, vars)),
            Value::Object(_) => {
                if !rules_allow(item.get("rules")) {
                    continue;
                }
                match &item["value"] {
                    Value::String(s) => out.push(subst(s, vars)),
                    Value::Array(a) => out.extend(a.iter().filter_map(|x| x.as_str()).map(|s| subst(s, vars))),
                    _ => {}
                }
            }
            _ => {}
        }
    }
    out
}

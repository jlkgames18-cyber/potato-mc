//! ModService: local mod management + Modrinth / CurseForge integration + FPS packs.
use crate::bail;
use crate::error::{Error, Result};
use crate::http::{download, emit, sha1_file_async, Progress};
use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::{Path, PathBuf};

const MR: &str = "https://api.modrinth.com/v2";
const CF: &str = "https://api.curseforge.com/v1";

#[derive(Clone)]
pub struct ModService {
    http: reqwest::Client,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct ModInfo {
    pub file_name: String,
    pub enabled: bool,
    pub name: String,
    pub version: String,
    pub description: String,
    pub icon: Option<String>,
    pub loader: Option<String>,
    pub size: u64,
}

#[derive(Serialize, Clone, Debug)]
pub struct ModHit {
    pub project_id: String,
    pub slug: String,
    pub title: String,
    pub description: String,
    pub icon_url: Option<String>,
    pub downloads: u64,
    pub author: String,
    pub source: String,
    pub categories: Vec<String>,
    pub updated: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct AddResult {
    pub file: String,
    pub ok: bool,
    pub message: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct PackResult {
    pub slug: String,
    pub status: String,
    pub detail: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct UpdateInfo {
    pub file_name: String,
    pub new_version: String,
    pub new_filename: String,
    pub url: String,
    pub sha1: String,
}

#[derive(Deserialize, Clone, Debug)]
struct MrFile {
    url: String,
    filename: String,
    #[serde(default)]
    primary: bool,
    #[serde(default)]
    hashes: HashMap<String, String>,
}
#[derive(Deserialize, Clone, Debug)]
struct MrDep {
    project_id: Option<String>,
    dependency_type: String,
}
#[derive(Deserialize, Clone, Debug)]
struct MrVersion {
    version_number: String,
    files: Vec<MrFile>,
    #[serde(default)]
    dependencies: Vec<MrDep>,
}
impl MrVersion {
    fn primary(&self) -> Option<&MrFile> {
        self.files.iter().find(|f| f.primary).or_else(|| self.files.first())
    }
}

pub fn fps_pack(loader: &str) -> &'static [&'static str] {
    match loader {
        "fabric" => &["sodium", "lithium", "ferrite-core", "krypton", "immediatelyfast", "entityculling"],
        "forge" => &["embeddium", "ferrite-core", "modernfix", "canary", "saturn"],
        "neoforge" => &["sodium", "ferrite-core", "modernfix", "immediatelyfast", "entityculling"],
        _ => &[],
    }
}

/// Reject path traversal: only plain file names are accepted from the UI.
fn safe_name(n: &str) -> Result<&str> {
    if n.is_empty() || n.contains('/') || n.contains('\\') || n.contains("..") {
        bail!("invalid file name");
    }
    Ok(n)
}

pub fn detect_jar_loader(path: &Path) -> Option<&'static str> {
    let mut z = zip::ZipArchive::new(std::fs::File::open(path).ok()?).ok()?;
    detect_in_zip(&mut z)
}

fn detect_in_zip<R: Read + std::io::Seek>(z: &mut zip::ZipArchive<R>) -> Option<&'static str> {
    let has = |z: &mut zip::ZipArchive<R>, n: &str| z.by_name(n).is_ok();
    if has(z, "fabric.mod.json") {
        Some("fabric")
    } else if has(z, "quilt.mod.json") {
        Some("quilt")
    } else if has(z, "META-INF/neoforge.mods.toml") {
        Some("neoforge")
    } else if has(z, "META-INF/mods.toml") || has(z, "mcmod.info") {
        Some("forge")
    } else {
        None
    }
}

fn read_entry<R: Read + std::io::Seek>(z: &mut zip::ZipArchive<R>, name: &str, max: u64) -> Option<Vec<u8>> {
    let f = z.by_name(name).ok()?;
    let mut buf = vec![];
    f.take(max).read_to_end(&mut buf).ok()?;
    Some(buf)
}

fn toml_field(text: &str, key: &str) -> Option<String> {
    let mut lines = text.lines();
    while let Some(l) = lines.next() {
        let t = l.trim();
        if let Some(rest) = t.strip_prefix(key) {
            let Some(val) = rest.trim_start().strip_prefix('=') else { continue };
            let val = val.trim();
            for q in ["'''", "\"\"\""] {
                if let Some(r) = val.strip_prefix(q) {
                    let mut s = r.to_string();
                    if let Some(end) = s.find(q) {
                        return Some(s[..end].trim().to_string());
                    }
                    for l2 in lines.by_ref() {
                        if let Some(end) = l2.find(q) {
                            s.push('\n');
                            s.push_str(&l2[..end]);
                            break;
                        }
                        s.push('\n');
                        s.push_str(l2);
                    }
                    return Some(s.trim().to_string());
                }
            }
            return Some(val.trim_matches(|c| c == '"' || c == '\'').to_string());
        }
    }
    None
}

fn jar_info(path: &Path) -> ModInfo {
    let file_name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let enabled = !file_name.ends_with(".disabled");
    let mut info = ModInfo {
        name: file_name.trim_end_matches(".disabled").trim_end_matches(".jar").to_string(),
        file_name,
        enabled,
        size: std::fs::metadata(path).map(|m| m.len()).unwrap_or(0),
        ..Default::default()
    };
    let Ok(f) = std::fs::File::open(path) else { return info };
    let Ok(mut z) = zip::ZipArchive::new(f) else { return info };
    info.loader = detect_in_zip(&mut z).map(String::from);
    let mut icon_path: Option<String> = None;
    if let Some(b) = read_entry(&mut z, "fabric.mod.json", 256 * 1024) {
        if let Ok(v) = serde_json::from_slice::<Value>(&b) {
            info.name = v["name"].as_str().unwrap_or(&info.name).to_string();
            info.version = v["version"].as_str().unwrap_or_default().to_string();
            info.description = v["description"].as_str().unwrap_or_default().to_string();
            icon_path = match &v["icon"] {
                Value::String(s) => Some(s.clone()),
                Value::Object(m) => m.values().filter_map(|x| x.as_str()).last().map(String::from),
                _ => None,
            };
        }
    } else if let Some(b) = read_entry(&mut z, "META-INF/neoforge.mods.toml", 256 * 1024)
        .or_else(|| read_entry(&mut z, "META-INF/mods.toml", 256 * 1024))
    {
        let t = String::from_utf8_lossy(&b).to_string();
        if let Some(n) = toml_field(&t, "displayName") {
            info.name = n;
        }
        if let Some(v) = toml_field(&t, "version") {
            info.version = v;
        }
        if let Some(d) = toml_field(&t, "description") {
            info.description = d;
        }
        icon_path = toml_field(&t, "logoFile");
    }
    if info.version.contains("${") {
        info.version.clear();
    }
    if let Some(ip) = icon_path {
        if let Some(bytes) = read_entry(&mut z, ip.trim_start_matches('/'), 200 * 1024) {
            if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
                info.icon = Some(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)));
            }
        }
    }
    info
}

impl ModService {
    pub fn new(http: reqwest::Client) -> Self {
        Self { http }
    }

    // ---------- local ----------

    pub fn list(&self, dir: &Path) -> Result<Vec<ModInfo>> {
        let mut out = vec![];
        let Ok(rd) = std::fs::read_dir(dir) else { return Ok(out) };
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            if n.ends_with(".jar") || n.ends_with(".jar.disabled") {
                out.push(jar_info(&e.path()));
            }
        }
        out.sort_by_key(|m| m.name.to_lowercase());
        Ok(out)
    }

    pub fn remove(&self, dir: &Path, file: &str) -> Result<()> {
        Ok(std::fs::remove_file(dir.join(safe_name(file)?))?)
    }

    /// Returns the new file name.
    pub fn toggle(&self, dir: &Path, file: &str) -> Result<String> {
        let file = safe_name(file)?;
        let new = match file.strip_suffix(".disabled") {
            Some(f) => f.to_string(),
            None => format!("{file}.disabled"),
        };
        std::fs::rename(dir.join(file), dir.join(&new))?;
        Ok(new)
    }

    /// Copy user-picked / dropped jars, checking they match the instance loader.
    pub fn add_files(&self, dir: &Path, loader: &str, files: &[String]) -> Result<Vec<AddResult>> {
        std::fs::create_dir_all(dir)?;
        let mut res = vec![];
        for f in files {
            let p = PathBuf::from(f);
            let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            if !name.to_lowercase().ends_with(".jar") {
                res.push(AddResult { file: name, ok: false, message: "not a .jar file".into() });
                continue;
            }
            let det = detect_jar_loader(&p);
            if let Some(d) = det {
                if d != loader {
                    res.push(AddResult { file: name, ok: false, message: format!("this is a {d} mod, current loader is {loader}") });
                    continue;
                }
            }
            match std::fs::copy(&p, dir.join(&name)) {
                Ok(_) => res.push(AddResult {
                    file: name,
                    ok: true,
                    message: if det.is_some() { "added".into() } else { "added (loader could not be detected)".into() },
                }),
                Err(e) => res.push(AddResult { file: name, ok: false, message: e.to_string() }),
            }
        }
        Ok(res)
    }

    // ---------- Modrinth ----------

    pub async fn search(&self, query: &str, mc: &str, loader: &str, limit: u32) -> Result<Vec<ModHit>> {
        self.browse(query, mc, loader, "", "relevance", 0, limit).await
    }

    /// Automatic catalogue: works with an empty query (popular mods first), plus category / sort / paging.
    #[allow(clippy::too_many_arguments)]
    pub async fn browse(&self, query: &str, mc: &str, loader: &str, category: &str, sort: &str, offset: u32, limit: u32) -> Result<Vec<ModHit>> {
        let mut f = vec![json!([format!("versions:{mc}")]), json!(["project_type:mod"]), json!([format!("categories:{loader}")])];
        if !category.is_empty() && category.chars().all(|c| c.is_ascii_lowercase() || c == '-') {
            f.push(json!([format!("categories:{category}")]));
        }
        let facets = Value::Array(f).to_string();
        let index = if ["relevance", "downloads", "follows", "newest", "updated"].contains(&sort) { sort } else { "relevance" };
        let v: Value = self
            .http
            .get(format!("{MR}/search"))
            .query(&[("query", query), ("facets", &facets), ("limit", &limit.to_string()), ("offset", &offset.to_string()), ("index", index)])
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        Ok(v["hits"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .map(|h| ModHit {
                project_id: h["project_id"].as_str().unwrap_or_default().into(),
                slug: h["slug"].as_str().unwrap_or_default().into(),
                title: h["title"].as_str().unwrap_or_default().into(),
                description: h["description"].as_str().unwrap_or_default().into(),
                icon_url: h["icon_url"].as_str().filter(|s| !s.is_empty()).map(String::from),
                downloads: h["downloads"].as_u64().unwrap_or(0),
                author: h["author"].as_str().unwrap_or_default().into(),
                source: "modrinth".into(),
                categories: h["display_categories"]
                    .as_array()
                    .map(|a| a.iter().filter_map(|c| c.as_str().map(String::from)).collect())
                    .unwrap_or_default(),
                updated: h["date_modified"].as_str().unwrap_or_default().chars().take(10).collect(),
            })
            .collect())
    }

    async fn latest(&self, project: &str, mc: &str, loader: &str) -> Result<Option<MrVersion>> {
        let r = self
            .http
            .get(format!("{MR}/project/{project}/version"))
            .query(&[("loaders", json!([loader]).to_string()), ("game_versions", json!([mc]).to_string())])
            .send()
            .await?;
        if r.status().as_u16() == 404 {
            return Ok(None);
        }
        let list: Vec<MrVersion> = r.error_for_status()?.json().await?;
        Ok(list.into_iter().next())
    }

    /// Install a project and its required dependencies. Returns installed file names.
    pub async fn install_project(
        &self,
        project: &str,
        mc: &str,
        loader: &str,
        dir: &Path,
        seen: &mut HashSet<String>,
    ) -> Result<Vec<String>> {
        let mut installed = vec![];
        let mut queue = vec![(project.to_string(), true)];
        while let Some((p, is_root)) = queue.pop() {
            if !seen.insert(p.clone()) {
                continue;
            }
            let Some(v) = self.latest(&p, mc, loader).await? else {
                if is_root {
                    bail!("'{p}' has no {loader} build for Minecraft {mc}");
                }
                continue;
            };
            let Some(f) = v.primary() else { continue };
            let name = safe_name(&f.filename)?.to_string();
            let dest = dir.join(&name);
            if !dest.exists() && !dir.join(format!("{name}.disabled")).exists() {
                download(&self.http, &f.url, &dest, f.hashes.get("sha1").map(|s| s.as_str()), None).await?;
                installed.push(name);
            }
            for d in &v.dependencies {
                if d.dependency_type == "required" {
                    if let Some(pid) = &d.project_id {
                        queue.push((pid.clone(), false));
                    }
                }
            }
        }
        Ok(installed)
    }

    pub async fn install_fps_pack(&self, dir: &Path, mc: &str, loader: &str, progress: &Progress) -> Result<Vec<PackResult>> {
        let pack = fps_pack(loader);
        if pack.is_empty() {
            bail!("no FPS pack for loader '{loader}'");
        }
        std::fs::create_dir_all(dir)?;
        let mut seen = HashSet::new();
        let mut out = vec![];
        for (i, slug) in pack.iter().enumerate() {
            emit(progress, &format!("FPS pack: {slug}"), i as u64, pack.len() as u64);
            let (status, detail) = match self.install_project(slug, mc, loader, dir, &mut seen).await {
                Ok(files) if files.is_empty() => ("installed", "already present".to_string()),
                Ok(files) => ("installed", files.join(", ")),
                Err(e) if e.to_string().contains("has no") => ("unavailable", e.to_string()),
                Err(e) => ("error", e.to_string()),
            };
            out.push(PackResult { slug: slug.to_string(), status: status.into(), detail });
        }
        emit(progress, "FPS pack", pack.len() as u64, pack.len() as u64);
        Ok(out)
    }

    pub async fn check_updates(&self, dir: &Path, mc: &str, loader: &str) -> Result<Vec<UpdateInfo>> {
        let mut by_hash: HashMap<String, String> = HashMap::new();
        if let Ok(rd) = std::fs::read_dir(dir) {
            for e in rd.flatten() {
                let n = e.file_name().to_string_lossy().to_string();
                if n.ends_with(".jar") || n.ends_with(".jar.disabled") {
                    if let Ok(h) = sha1_file_async(e.path()).await {
                        by_hash.insert(h, n);
                    }
                }
            }
        }
        if by_hash.is_empty() {
            return Ok(vec![]);
        }
        let hashes: Vec<&String> = by_hash.keys().collect();
        let r = self
            .http
            .post(format!("{MR}/version_files/update"))
            .json(&json!({"hashes": hashes, "algorithm": "sha1", "loaders": [loader], "game_versions": [mc]}))
            .send()
            .await?
            .error_for_status()?;
        let map: HashMap<String, MrVersion> = r.json().await?;
        let mut out = vec![];
        for (h, ver) in map {
            let (Some(f), Some(file_name)) = (ver.primary(), by_hash.get(&h)) else { continue };
            let new_sha = f.hashes.get("sha1").cloned().unwrap_or_default();
            if !new_sha.is_empty() && new_sha != h {
                out.push(UpdateInfo {
                    file_name: file_name.clone(),
                    new_version: ver.version_number.clone(),
                    new_filename: f.filename.clone(),
                    url: f.url.clone(),
                    sha1: new_sha,
                });
            }
        }
        Ok(out)
    }

    pub async fn apply_update(&self, dir: &Path, u: &UpdateInfo) -> Result<()> {
        let old = safe_name(&u.file_name)?;
        let new = safe_name(&u.new_filename)?;
        if !u.url.starts_with("https://cdn.modrinth.com/") {
            bail!("refusing to download from an untrusted host");
        }
        let was_disabled = old.ends_with(".disabled");
        let dest = dir.join(if was_disabled { format!("{new}.disabled") } else { new.to_string() });
        download(&self.http, &u.url, &dest, Some(&u.sha1), None).await?;
        if dir.join(old) != dest {
            let _ = std::fs::remove_file(dir.join(old));
        }
        Ok(())
    }

    // ---------- CurseForge (needs the user's API key) ----------

    fn cf_loader(loader: &str) -> u32 {
        match loader {
            "forge" => 1,
            "fabric" => 4,
            "neoforge" => 6,
            _ => 0,
        }
    }

    pub async fn cf_search(&self, key: &str, query: &str, mc: &str, loader: &str) -> Result<Vec<ModHit>> {
        if key.trim().is_empty() {
            bail!("CurseForge API key is not set (Settings → Advanced)");
        }
        let v: Value = self
            .http
            .get(format!("{CF}/mods/search"))
            .header("x-api-key", key)
            .query(&[
                ("gameId", "432"),
                ("classId", "6"),
                ("searchFilter", query),
                ("gameVersion", mc),
                ("modLoaderType", &Self::cf_loader(loader).to_string()),
                ("pageSize", "20"),
                ("sortField", "2"),
                ("sortOrder", "desc"),
            ])
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        Ok(v["data"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .map(|m| ModHit {
                project_id: m["id"].as_u64().unwrap_or(0).to_string(),
                slug: m["slug"].as_str().unwrap_or_default().into(),
                title: m["name"].as_str().unwrap_or_default().into(),
                description: m["summary"].as_str().unwrap_or_default().into(),
                icon_url: m["logo"]["thumbnailUrl"].as_str().map(String::from),
                downloads: m["downloadCount"].as_f64().unwrap_or(0.0) as u64,
                author: m["authors"][0]["name"].as_str().unwrap_or_default().into(),
                source: "curseforge".into(),
                categories: vec![],
                updated: String::new(),
            })
            .collect())
    }

    pub async fn cf_install(&self, key: &str, mod_id: &str, mc: &str, loader: &str, dir: &Path) -> Result<String> {
        if key.trim().is_empty() {
            bail!("CurseForge API key is not set");
        }
        let v: Value = self
            .http
            .get(format!("{CF}/mods/{mod_id}/files"))
            .header("x-api-key", key)
            .query(&[("gameVersion", mc), ("modLoaderType", &Self::cf_loader(loader).to_string()), ("pageSize", "1")])
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        let f = &v["data"][0];
        let Some(name) = f["fileName"].as_str() else { bail!("no compatible file on CurseForge") };
        let Some(url) = f["downloadUrl"].as_str() else {
            bail!("the author disabled third-party downloads; download it manually from CurseForge");
        };
        let sha1 = f["hashes"]
            .as_array()
            .and_then(|a| a.iter().find(|h| h["algo"].as_u64() == Some(1)))
            .and_then(|h| h["value"].as_str());
        let name = safe_name(name)?;
        std::fs::create_dir_all(dir)?;
        download(&self.http, url, &dir.join(name), sha1, None).await?;
        Ok(name.to_string())
    }
}

#[allow(dead_code)]
fn _assert_send(_: &Error) {}

#[cfg(test)]
mod tests {
    #[test]
    fn toml_parse() {
        let t = "modLoader=\"javafml\"\n[[mods]]\nmodId=\"x\"\nversion=\"1.2.3\"\ndisplayName=\"Cool Mod\"\ndescription='''\nLine one\nLine two\n'''\n";
        assert_eq!(super::toml_field(t, "displayName").unwrap(), "Cool Mod");
        assert_eq!(super::toml_field(t, "version").unwrap(), "1.2.3");
        assert_eq!(super::toml_field(t, "description").unwrap(), "Line one\nLine two");
    }
    #[test]
    fn traversal_rejected() {
        assert!(super::safe_name("../a.jar").is_err());
        assert!(super::safe_name("a\\b.jar").is_err());
        assert!(super::safe_name("a.jar").is_ok());
    }
}

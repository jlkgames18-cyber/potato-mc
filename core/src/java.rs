//! Embedded Eclipse Temurin JRE, downloaded on demand from the Adoptium API.
use crate::bail;
use crate::error::Result;
use crate::http::{download_ex, emit, Progress};
use crate::paths::{os_name, Paths};
use std::path::{Path, PathBuf};

#[derive(Clone)]
pub struct JavaService {
    paths: Paths,
    http: reqwest::Client,
}

/// Map the major version Mojang asks for to a Temurin release that exists.
pub fn temurin_major(requested: u32) -> u32 {
    match requested {
        0..=8 => 8,
        9..=17 => 17,
        n => n,
    }
}

impl JavaService {
    pub fn new(paths: Paths, http: reqwest::Client) -> Self {
        Self { paths, http }
    }

    pub fn url(os: &str, major: u32) -> String {
        let os = if os == "osx" { "mac" } else { os };
        format!("https://api.adoptium.net/v3/binary/latest/{major}/ga/{os}/x64/jre/hotspot/normal/eclipse")
    }

    fn find_bin(dir: &Path) -> Option<PathBuf> {
        for p in ["bin/java.exe", "bin/java"] {
            let c = dir.join(p);
            if c.exists() {
                return Some(c);
            }
        }
        None
    }

    pub async fn ensure(&self, requested_major: u32, progress: &Progress) -> Result<PathBuf> {
        self.ensure_for_os(os_name(), requested_major, progress).await
    }

    pub async fn ensure_for_os(&self, os: &str, requested_major: u32, progress: &Progress) -> Result<PathBuf> {
        let major = temurin_major(requested_major);
        let dir = self.paths.runtime().join(format!("java-{major}"));
        if dir.join(".ok").exists() {
            if let Some(b) = Self::find_bin(&dir) {
                return Ok(b);
            }
        }
        let stage = format!("Java {major}");
        let ext = if os == "windows" { "zip" } else { "tar.gz" };
        let archive = self.paths.cache().join(format!("temurin-{major}-jre.{ext}"));
        crate::log_info!("downloading Temurin JRE {major}");
        download_ex(&self.http, &Self::url(os, major), &archive, None, None, Some((progress, &stage))).await?;

        emit(progress, &format!("{stage} (unpack)"), 0, 1);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir)?;
        let (a, d) = (archive.clone(), dir.clone());
        tokio::task::spawn_blocking(move || extract(&a, &d))
            .await
            .map_err(|e| crate::error::Error::msg(e.to_string()))??;
        let _ = std::fs::remove_file(&archive);
        let Some(bin) = Self::find_bin(&dir) else {
            bail!("Java archive did not contain bin/java");
        };
        std::fs::write(dir.join(".ok"), b"ok")?;
        emit(progress, &format!("{stage} (unpack)"), 1, 1);
        Ok(bin)
    }
}

/// Extract zip stripping the single top-level folder (jdk-21.0.x+y-jre/).
fn extract(archive: &Path, dest: &Path) -> Result<()> {
    if archive.extension().and_then(|e| e.to_str()) != Some("zip") {
        let st = std::process::Command::new("tar")
            .args(["-xzf"])
            .arg(archive)
            .arg("-C")
            .arg(dest)
            .arg("--strip-components=1")
            .status()?;
        if !st.success() {
            bail!("tar failed to unpack the JRE");
        }
        return Ok(());
    }
    let mut z = zip::ZipArchive::new(std::fs::File::open(archive)?)?;
    for i in 0..z.len() {
        let mut f = z.by_index(i)?;
        let Some(name) = f.enclosed_name() else { continue };
        let rel: PathBuf = name.components().skip(1).collect();
        if rel.as_os_str().is_empty() {
            continue;
        }
        let out = dest.join(rel);
        if f.is_dir() {
            std::fs::create_dir_all(&out)?;
        } else {
            if let Some(p) = out.parent() {
                std::fs::create_dir_all(p)?;
            }
            let mut o = std::fs::File::create(&out)?;
            std::io::copy(&mut f, &mut o)?;
        }
    }
    Ok(())
}

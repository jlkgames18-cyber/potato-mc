use crate::error::{Error, Result};
use futures_util::StreamExt;
use serde::{de::DeserializeOwned, Serialize};
use sha1::{Digest, Sha1};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::AsyncWriteExt;

pub const USER_AGENT: &str = "PotatoMc/0.1.0 (lightweight-launcher)";

pub fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(900))
        .build()
        .expect("http client")
}

#[derive(Clone, Serialize, Debug)]
pub struct ProgressEvent {
    pub stage: String,
    pub current: u64,
    pub total: u64,
}

pub type Progress = Arc<dyn Fn(ProgressEvent) + Send + Sync>;

pub fn noop_progress() -> Progress {
    Arc::new(|_| {})
}

pub fn emit(p: &Progress, stage: &str, current: u64, total: u64) {
    p(ProgressEvent { stage: stage.to_string(), current, total });
}

pub async fn get_json<T: DeserializeOwned>(c: &reqwest::Client, url: &str) -> Result<T> {
    Ok(c.get(url).send().await?.error_for_status()?.json::<T>().await?)
}

pub fn sha1_file(path: &Path) -> Result<String> {
    use std::io::Read;
    let mut f = std::fs::File::open(path)?;
    let mut h = Sha1::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(hex::encode(h.finalize()))
}

pub async fn sha1_file_async(path: PathBuf) -> Result<String> {
    tokio::task::spawn_blocking(move || sha1_file(&path))
        .await
        .map_err(|e| Error::msg(e.to_string()))?
}

/// Download with resume-less retry (3 attempts), optional SHA-1 verification and
/// "already present" shortcut (size match when `size` is known, otherwise hash).
pub async fn download(
    c: &reqwest::Client,
    url: &str,
    dest: &Path,
    sha1: Option<&str>,
    size: Option<u64>,
) -> Result<()> {
    download_ex(c, url, dest, sha1, size, None).await
}

pub async fn download_ex(
    c: &reqwest::Client,
    url: &str,
    dest: &Path,
    sha1: Option<&str>,
    size: Option<u64>,
    prog: Option<(&Progress, &str)>,
) -> Result<()> {
    if let Ok(meta) = tokio::fs::metadata(dest).await {
        match (size, sha1) {
            (Some(s), _) if s == meta.len() => return Ok(()),
            (None, Some(h)) => {
                if sha1_file_async(dest.to_path_buf()).await.map(|x| x.eq_ignore_ascii_case(h)).unwrap_or(false) {
                    return Ok(());
                }
            }
            (None, None) => return Ok(()),
            _ => {}
        }
    }
    if let Some(parent) = dest.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    let mut last_err = Error::msg("download failed");
    for attempt in 1..=3u64 {
        match try_download(c, url, dest, sha1, prog).await {
            Ok(()) => return Ok(()),
            Err(e) => {
                crate::log_warn!("download attempt {attempt} failed for {url}: {e}");
                last_err = e;
                tokio::time::sleep(Duration::from_millis(400 * attempt)).await;
            }
        }
    }
    Err(last_err)
}

async fn try_download(
    c: &reqwest::Client,
    url: &str,
    dest: &Path,
    sha1: Option<&str>,
    prog: Option<(&Progress, &str)>,
) -> Result<()> {
    let resp = c.get(url).send().await?.error_for_status()?;
    let total = resp.content_length().unwrap_or(0);
    let mut tmp = dest.as_os_str().to_owned();
    tmp.push(".part");
    let tmp = PathBuf::from(tmp);
    let mut file = tokio::fs::File::create(&tmp).await?;
    let mut hasher = Sha1::new();
    let mut stream = resp.bytes_stream();
    let (mut done, mut last_emit) = (0u64, 0u64);
    while let Some(chunk) = stream.next().await {
        let chunk = chunk?;
        hasher.update(&chunk);
        file.write_all(&chunk).await?;
        done += chunk.len() as u64;
        if let Some((p, stage)) = prog {
            if done - last_emit >= 512 * 1024 {
                last_emit = done;
                emit(p, stage, done, total);
            }
        }
    }
    file.flush().await?;
    drop(file);
    if let Some(expected) = sha1 {
        let got = hex::encode(hasher.finalize());
        if !got.eq_ignore_ascii_case(expected) {
            let _ = tokio::fs::remove_file(&tmp).await;
            return Err(Error::msg(format!("checksum mismatch for {url} (expected {expected}, got {got})")));
        }
    }
    if let Some((p, stage)) = prog {
        emit(p, stage, done, total.max(done));
    }
    tokio::fs::rename(&tmp, dest).await?;
    Ok(())
}

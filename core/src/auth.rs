//! AuthService: offline accounts + Microsoft OAuth2 device-code flow.
//! Refresh tokens live in the OS credential store (Windows Credential Manager) via `keyring`.
use crate::bail;
use crate::error::{Error, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::Duration;

const SERVICE: &str = "PotatoMc";
const SCOPE: &str = "XboxLive.signin offline_access";
const TENANT: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0";

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Session {
    pub username: String,
    pub uuid: String,
    pub access_token: String,
    /// "msa" or "legacy"
    pub user_type: String,
    /// "microsoft" | "offline"
    pub kind: String,
}

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct DeviceCode {
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    pub expires_in: u64,
    pub interval: u64,
}

#[derive(Clone)]
pub struct AuthService {
    http: reqwest::Client,
}

/// Vanilla-compatible offline UUID (UUID v3 of "OfflinePlayer:<name>").
pub fn offline_uuid(name: &str) -> String {
    let mut d = md5::compute(format!("OfflinePlayer:{name}")).0;
    d[6] = (d[6] & 0x0f) | 0x30;
    d[8] = (d[8] & 0x3f) | 0x80;
    hex::encode(d)
}

pub fn offline_session(name: &str) -> Result<Session> {
    let name = name.trim();
    let valid = !name.is_empty() && name.len() <= 16 && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    if !valid {
        bail!("invalid username: use 1-16 letters, digits or underscore");
    }
    Ok(Session {
        username: name.into(),
        uuid: offline_uuid(name),
        access_token: "0".into(),
        user_type: "legacy".into(),
        kind: "offline".into(),
    })
}

// ---- secure storage (chunked: Credential Manager blobs are limited to ~2.5 KB) ----
fn entry(key: &str) -> Result<keyring::Entry> {
    keyring::Entry::new(SERVICE, key).map_err(|e| Error::msg(format!("credential store: {e}")))
}

pub fn store_refresh_token(token: &str) -> Result<()> {
    clear_refresh_token();
    let chunks: Vec<&[u8]> = token.as_bytes().chunks(400).collect();
    for (i, c) in chunks.iter().enumerate() {
        entry(&format!("refresh-{i}"))?
            .set_password(std::str::from_utf8(c).unwrap_or_default())
            .map_err(|e| Error::msg(format!("credential store: {e}")))?;
    }
    entry("refresh-n")?
        .set_password(&chunks.len().to_string())
        .map_err(|e| Error::msg(format!("credential store: {e}")))
}

pub fn load_refresh_token() -> Option<String> {
    let n: usize = entry("refresh-n").ok()?.get_password().ok()?.parse().ok()?;
    let mut out = String::new();
    for i in 0..n {
        out.push_str(&entry(&format!("refresh-{i}")).ok()?.get_password().ok()?);
    }
    (!out.is_empty()).then_some(out)
}

pub fn clear_refresh_token() {
    if let Ok(e) = entry("refresh-n") {
        let n: usize = e.get_password().ok().and_then(|s| s.parse().ok()).unwrap_or(0);
        for i in 0..n.max(1) {
            if let Ok(en) = entry(&format!("refresh-{i}")) {
                let _ = en.delete_credential();
            }
        }
        let _ = e.delete_credential();
    }
}

impl AuthService {
    pub fn new(http: reqwest::Client) -> Self {
        Self { http }
    }

    pub async fn start_device_code(&self, client_id: &str) -> Result<DeviceCode> {
        if client_id.trim().is_empty() {
            bail!("Microsoft client ID is not set (Settings → Advanced). Register a free Azure app with 'Mobile and desktop' public client flow enabled.");
        }
        let r = self
            .http
            .post(format!("{TENANT}/devicecode"))
            .form(&[("client_id", client_id), ("scope", SCOPE)])
            .send()
            .await?;
        let status = r.status();
        let v: Value = r.json().await?;
        if !status.is_success() {
            bail!("device code request failed: {}", v["error_description"].as_str().unwrap_or("unknown error"));
        }
        Ok(serde_json::from_value(v)?)
    }

    /// Polls until the user finishes sign-in; stores refresh token; returns a game session.
    pub async fn finish_device_code(&self, client_id: &str, dc: &DeviceCode) -> Result<Session> {
        let mut interval = dc.interval.max(2);
        let deadline = std::time::Instant::now() + Duration::from_secs(dc.expires_in.max(60));
        loop {
            if std::time::Instant::now() > deadline {
                bail!("sign-in timed out");
            }
            tokio::time::sleep(Duration::from_secs(interval)).await;
            let r = self
                .http
                .post(format!("{TENANT}/token"))
                .form(&[
                    ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
                    ("client_id", client_id),
                    ("device_code", dc.device_code.as_str()),
                ])
                .send()
                .await?;
            let ok = r.status().is_success();
            let v: Value = r.json().await?;
            if ok {
                let access = v["access_token"].as_str().unwrap_or_default();
                if let Some(rt) = v["refresh_token"].as_str() {
                    store_refresh_token(rt)?;
                }
                return self.minecraft_session(access).await;
            }
            match v["error"].as_str().unwrap_or("") {
                "authorization_pending" => {}
                "slow_down" => interval += 5,
                "authorization_declined" => bail!("sign-in was declined"),
                "expired_token" => bail!("sign-in code expired"),
                other => bail!("sign-in failed: {other} {}", v["error_description"].as_str().unwrap_or("")),
            }
        }
    }

    /// Silent re-login using the stored refresh token.
    pub async fn session_from_stored(&self, client_id: &str) -> Result<Session> {
        let Some(rt) = load_refresh_token() else {
            bail!("not signed in with Microsoft");
        };
        let r = self
            .http
            .post(format!("{TENANT}/token"))
            .form(&[
                ("grant_type", "refresh_token"),
                ("client_id", client_id),
                ("refresh_token", rt.as_str()),
                ("scope", SCOPE),
            ])
            .send()
            .await?;
        let ok = r.status().is_success();
        let v: Value = r.json().await?;
        if !ok {
            bail!("session expired, please sign in again ({})", v["error"].as_str().unwrap_or("?"));
        }
        if let Some(new_rt) = v["refresh_token"].as_str() {
            store_refresh_token(new_rt)?;
        }
        self.minecraft_session(v["access_token"].as_str().unwrap_or_default()).await
    }

    async fn minecraft_session(&self, ms_token: &str) -> Result<Session> {
        // Xbox Live
        let xbl: Value = self
            .http
            .post("https://user.auth.xboxlive.com/user/authenticate")
            .json(&json!({
                "Properties": {"AuthMethod": "RPS", "SiteName": "user.auth.xboxlive.com", "RpsTicket": format!("d={ms_token}")},
                "RelyingParty": "http://auth.xboxlive.com",
                "TokenType": "JWT"
            }))
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        let xbl_token = xbl["Token"].as_str().unwrap_or_default().to_string();

        // XSTS
        let r = self
            .http
            .post("https://xsts.auth.xboxlive.com/xsts/authorize")
            .json(&json!({
                "Properties": {"SandboxId": "RETAIL", "UserTokens": [xbl_token]},
                "RelyingParty": "rp://api.minecraftservices.com/",
                "TokenType": "JWT"
            }))
            .send()
            .await?;
        let status = r.status();
        let xsts: Value = r.json().await?;
        if !status.is_success() {
            let msg = match xsts["XErr"].as_u64().unwrap_or(0) {
                2148916233 => "this Microsoft account has no Xbox profile",
                2148916235 => "Xbox Live is not available in your country",
                2148916236 | 2148916237 => "adult verification required on this account",
                2148916238 => "child accounts must be added to a family",
                _ => "Xbox authorization failed",
            };
            bail!("{msg}");
        }
        let uhs = xsts["DisplayClaims"]["xui"][0]["uhs"].as_str().unwrap_or_default();
        let xsts_token = xsts["Token"].as_str().unwrap_or_default();

        // Minecraft services
        let mc: Value = self
            .http
            .post("https://api.minecraftservices.com/authentication/login_with_xbox")
            .json(&json!({"identityToken": format!("XBL3.0 x={uhs};{xsts_token}")}))
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        let access = mc["access_token"].as_str().unwrap_or_default().to_string();

        let r = self
            .http
            .get("https://api.minecraftservices.com/minecraft/profile")
            .bearer_auth(&access)
            .send()
            .await?;
        if r.status().as_u16() == 404 {
            bail!("this account does not own Minecraft: Java Edition");
        }
        let p: Value = r.error_for_status()?.json().await?;
        Ok(Session {
            username: p["name"].as_str().unwrap_or("Player").into(),
            uuid: p["id"].as_str().unwrap_or_default().into(),
            access_token: access,
            user_type: "msa".into(),
            kind: "microsoft".into(),
        })
    }
}

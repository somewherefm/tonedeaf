use crate::network::NetworkGovernor;
use crate::plugins::GOOGLE_DRIVE_PLUGIN_ID;
use crate::traits::CoreError;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const GDRIVE_SCOPE_READONLY: &str = "https://www.googleapis.com/auth/drive.readonly";
pub const GDRIVE_AUTH_ENDPOINT: &str = "https://accounts.google.com/o/oauth2/v2/auth";
pub const GDRIVE_TOKEN_ENDPOINT: &str = "https://oauth2.googleapis.com/token";
pub const GDRIVE_REVOKE_ENDPOINT: &str = "https://oauth2.googleapis.com/revoke";
pub const GDRIVE_API_BASE: &str = "https://www.googleapis.com/drive/v3";
pub const DEFAULT_CLOUD_CACHE_LIMIT_BYTES: u64 = 5 * 1024 * 1024 * 1024;
pub const GDRIVE_SESSION_EXPIRED_PREFIX: &str = "GDRIVE_SESSION_EXPIRED:";

const KEYRING_SERVICE: &str = "tonedeaf";
const KEYRING_TOKENS_USER: &str = "gdrive_oauth_tokens";
const KEYRING_SECRET_USER: &str = "gdrive_client_secret";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GdriveOAuthTokens {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_at_unix: i64,
    pub account_email: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GdriveStatus {
    pub enabled: bool,
    pub client_id_configured: bool,
    pub client_id: String,
    pub has_client_secret: bool,
    pub connected: bool,
    pub session_expired: bool,
    pub account_email: Option<String>,
    pub cache_bytes_used: u64,
    pub cache_pinned_bytes: u64,
    pub cache_limit_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GdriveFolderItem {
    pub id: String,
    pub name: String,
}

pub trait TokenStore: Send + Sync {
    fn load_tokens(&self) -> Result<Option<GdriveOAuthTokens>, CoreError>;
    fn save_tokens(&self, tokens: &GdriveOAuthTokens) -> Result<(), CoreError>;
    fn delete_tokens(&self) -> Result<(), CoreError>;
    fn load_client_secret(&self) -> Result<Option<String>, CoreError>;
    fn save_client_secret(&self, secret: &str) -> Result<(), CoreError>;
    fn delete_client_secret(&self) -> Result<(), CoreError>;
}

#[derive(Debug, Default, Clone, Copy)]
pub struct KeyringTokenStore;

impl KeyringTokenStore {
    fn read_entry(user: &str) -> Result<Option<String>, CoreError> {
        let entry = keyring::Entry::new(KEYRING_SERVICE, user)
            .map_err(|e| CoreError::Storage(format!("keyring init failed: {e}")))?;
        match entry.get_password() {
            Ok(val) => Ok(Some(val)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(CoreError::Storage(format!("keyring read failed: {e}"))),
        }
    }

    fn write_entry(user: &str, value: &str) -> Result<(), CoreError> {
        let entry = keyring::Entry::new(KEYRING_SERVICE, user)
            .map_err(|e| CoreError::Storage(format!("keyring init failed: {e}")))?;
        entry
            .set_password(value)
            .map_err(|e| CoreError::Storage(format!("keyring write failed: {e}")))
    }

    fn delete_entry(user: &str) -> Result<(), CoreError> {
        let entry = keyring::Entry::new(KEYRING_SERVICE, user)
            .map_err(|e| CoreError::Storage(format!("keyring init failed: {e}")))?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(CoreError::Storage(format!("keyring delete failed: {e}"))),
        }
    }
}

impl TokenStore for KeyringTokenStore {
    fn load_tokens(&self) -> Result<Option<GdriveOAuthTokens>, CoreError> {
        let Some(raw) = Self::read_entry(KEYRING_TOKENS_USER)? else {
            return Ok(None);
        };
        let parsed = serde_json::from_str::<GdriveOAuthTokens>(&raw)
            .map_err(|e| CoreError::Storage(format!("corrupt stored OAuth tokens: {e}")))?;
        Ok(Some(parsed))
    }

    fn save_tokens(&self, tokens: &GdriveOAuthTokens) -> Result<(), CoreError> {
        let json = serde_json::to_string(tokens)
            .map_err(|e| CoreError::Storage(format!("failed to serialize OAuth tokens: {e}")))?;
        Self::write_entry(KEYRING_TOKENS_USER, &json)
    }

    fn delete_tokens(&self) -> Result<(), CoreError> {
        Self::delete_entry(KEYRING_TOKENS_USER)
    }

    fn load_client_secret(&self) -> Result<Option<String>, CoreError> {
        Self::read_entry(KEYRING_SECRET_USER)
    }

    fn save_client_secret(&self, secret: &str) -> Result<(), CoreError> {
        Self::write_entry(KEYRING_SECRET_USER, secret)
    }

    fn delete_client_secret(&self) -> Result<(), CoreError> {
        Self::delete_entry(KEYRING_SECRET_USER)
    }
}

#[derive(Debug, Default)]
pub struct MemoryTokenStore {
    tokens: Mutex<Option<GdriveOAuthTokens>>,
    secret: Mutex<Option<String>>,
}

impl TokenStore for MemoryTokenStore {
    fn load_tokens(&self) -> Result<Option<GdriveOAuthTokens>, CoreError> {
        Ok(self.tokens.lock().map_err(|e| CoreError::Storage(e.to_string()))?.clone())
    }

    fn save_tokens(&self, tokens: &GdriveOAuthTokens) -> Result<(), CoreError> {
        *self.tokens.lock().map_err(|e| CoreError::Storage(e.to_string()))? = Some(tokens.clone());
        Ok(())
    }

    fn delete_tokens(&self) -> Result<(), CoreError> {
        *self.tokens.lock().map_err(|e| CoreError::Storage(e.to_string()))? = None;
        Ok(())
    }

    fn load_client_secret(&self) -> Result<Option<String>, CoreError> {
        Ok(self.secret.lock().map_err(|e| CoreError::Storage(e.to_string()))?.clone())
    }

    fn save_client_secret(&self, secret: &str) -> Result<(), CoreError> {
        *self.secret.lock().map_err(|e| CoreError::Storage(e.to_string()))? = Some(secret.to_string());
        Ok(())
    }

    fn delete_client_secret(&self) -> Result<(), CoreError> {
        *self.secret.lock().map_err(|e| CoreError::Storage(e.to_string()))? = None;
        Ok(())
    }
}

fn now_unix_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn generate_pkce_pair() -> (String, String) {
    let mut bytes = [0u8; 32];
    rand::rng().fill_bytes(&mut bytes);
    let verifier = URL_SAFE_NO_PAD.encode(bytes);
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    (verifier, challenge)
}

pub fn generate_oauth_state() -> String {
    let mut bytes = [0u8; 24];
    rand::rng().fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for b in input.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => {
                out.push_str(&format!("%{b:02X}"));
            }
        }
    }
    out
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'+' {
            out.push(b' ');
            i += 1;
        } else if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(h), Some(l)) = (
                (bytes[i + 1] as char).to_digit(16),
                (bytes[i + 2] as char).to_digit(16),
            ) {
                out.push(((h << 4) | l) as u8);
                i += 3;
                continue;
            }
            out.push(bytes[i]);
            i += 1;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub fn build_auth_url(
    client_id: &str,
    redirect_uri: &str,
    code_challenge: &str,
    state: &str,
) -> String {
    format!(
        "{GDRIVE_AUTH_ENDPOINT}?response_type=code&client_id={}&redirect_uri={}&scope={}&access_type=offline&prompt=consent&code_challenge={}&code_challenge_method=S256&state={}",
        percent_encode(client_id.trim()),
        percent_encode(redirect_uri),
        percent_encode(GDRIVE_SCOPE_READONLY),
        percent_encode(code_challenge),
        percent_encode(state),
    )
}

pub fn parse_callback_query(
    request_line: &str,
) -> Result<(Option<String>, Option<String>, Option<String>), CoreError> {
    let target = request_line
        .split_whitespace()
        .nth(1)
        .ok_or_else(|| CoreError::Storage("malformed OAuth callback request".into()))?;
    let query = target.split_once('?').map(|(_, q)| q).unwrap_or("");
    let mut code = None;
    let mut state = None;
    let mut error = None;
    for pair in query.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        let key = percent_decode(k);
        let val = percent_decode(v);
        match key.as_str() {
            "code" => code = Some(val),
            "state" => state = Some(val),
            "error" => error = Some(val),
            _ => {}
        }
    }
    Ok((code, state, error))
}

#[derive(Debug, Deserialize)]
struct TokenResponse {
    access_token: Option<String>,
    refresh_token: Option<String>,
    expires_in: Option<i64>,
    error: Option<String>,
    error_description: Option<String>,
}

#[derive(Debug, Deserialize)]
struct AboutResponse {
    user: Option<AboutUser>,
}

#[derive(Debug, Deserialize)]
struct AboutUser {
    #[serde(rename = "emailAddress")]
    email_address: Option<String>,
}

#[derive(Debug, Deserialize)]
struct FilesListResponse {
    files: Option<Vec<GdriveFolderItem>>,
}

fn build_http_client() -> Result<reqwest::blocking::Client, CoreError> {
    reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| CoreError::Storage(format!("http client init failed: {e}")))
}

fn send_http_callback_response(stream: &mut std::net::TcpStream, title: &str, body_msg: &str) {
    let html = format!(
        "<!doctype html><html><head><meta charset='utf-8'><title>{title}</title>\
         <style>body{{font-family:system-ui,sans-serif;background:#111;color:#eee;display:flex;align-items:center;justify-content:center;height:100vh;margin:0;}}\
         .card{{background:#1c1c1e;border:1px solid #333;border-radius:12px;padding:24px 32px;max-width:420px;text-align:center;}}</style></head>\
         <body><div class='card'><h2>{title}</h2><p>{body_msg}</p></div></body></html>"
    );
    let resp = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        html.len(),
        html
    );
    let _ = stream.write_all(resp.as_bytes());
    let _ = stream.flush();
}

fn fetch_account_email(
    client: &reqwest::blocking::Client,
    access_token: &str,
    api_base: &str,
    governor: &NetworkGovernor,
) -> Option<String> {
    let url = format!("{api_base}/about?fields=user(emailAddress)");
    let host = governor
        .authorize_url(Some(GOOGLE_DRIVE_PLUGIN_ID), &url, "gdrive account info")
        .ok()?;
    let resp = client
        .get(&url)
        .bearer_auth(access_token)
        .send()
        .ok()?;
    let text = resp.text().ok()?;
    governor.record_transfer(&host, "gdrive account info", text.len() as u64);
    serde_json::from_str::<AboutResponse>(&text)
        .ok()
        .and_then(|a| a.user)
        .and_then(|u| u.email_address)
}

pub fn connect_with_loopback<F>(
    client_id: &str,
    client_secret: Option<&str>,
    open_browser: F,
    token_endpoint: &str,
    api_base: &str,
    governor: &NetworkGovernor,
    store: &dyn TokenStore,
) -> Result<GdriveOAuthTokens, CoreError>
where
    F: FnOnce(&str) -> Result<(), CoreError>,
{
    let clean_client_id = client_id.trim();
    if clean_client_id.is_empty() {
        return Err(CoreError::Storage(
            "Configure your Google Cloud Client ID before connecting.".into(),
        ));
    }

    let token_host = governor.authorize_url(
        Some(GOOGLE_DRIVE_PLUGIN_ID),
        token_endpoint,
        "gdrive oauth token",
    )?;

    let listener = TcpListener::bind("127.0.0.1:0")
        .map_err(|e| CoreError::Storage(format!("failed to bind OAuth loopback port: {e}")))?;
    let port = listener
        .local_addr()
        .map_err(|e| CoreError::Storage(format!("failed to read loopback port: {e}")))?
        .port();
    listener
        .set_nonblocking(true)
        .map_err(|e| CoreError::Storage(format!("failed to configure loopback socket: {e}")))?;

    let redirect_uri = format!("http://127.0.0.1:{port}/callback");
    let (verifier, challenge) = generate_pkce_pair();
    let expected_state = generate_oauth_state();
    let auth_url = build_auth_url(clean_client_id, &redirect_uri, &challenge, &expected_state);

    open_browser(&auth_url)?;

    let deadline = Instant::now() + Duration::from_secs(180);
    let auth_code = loop {
        match listener.accept() {
            Ok((mut stream, _)) => {
                let _ = stream.set_nonblocking(false);
                let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                let mut reader = BufReader::new(&stream);
                let mut request_line = String::new();
                if reader.read_line(&mut request_line).is_err() {
                    continue;
                }
                if request_line.contains("/favicon.ico") {
                    let _ = stream.write_all(b"HTTP/1.1 404 Not Found\r\nConnection: close\r\n\r\n");
                    continue;
                }
                let (code, state, error) = parse_callback_query(&request_line)?;
                if let Some(err) = error {
                    send_http_callback_response(
                        &mut stream,
                        "Authorization Cancelled",
                        "Google Drive sign-in was cancelled. You can close this tab.",
                    );
                    return Err(CoreError::Storage(format!("Google OAuth denied: {err}")));
                }
                if state.as_deref() != Some(expected_state.as_str()) {
                    send_http_callback_response(
                        &mut stream,
                        "Security Check Failed",
                        "OAuth state mismatch. Please retry connecting from tonedeaf.",
                    );
                    return Err(CoreError::Storage("OAuth callback state mismatch".into()));
                }
                let Some(code_val) = code.filter(|c| !c.is_empty()) else {
                    send_http_callback_response(
                        &mut stream,
                        "Missing Code",
                        "Google did not return an authorization code. Please retry.",
                    );
                    return Err(CoreError::Storage("missing authorization code".into()));
                };
                send_http_callback_response(
                    &mut stream,
                    "Connected to tonedeaf",
                    "Google Drive authorization succeeded. You can close this tab and return to tonedeaf.",
                );
                break code_val;
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                if Instant::now() >= deadline {
                    return Err(CoreError::Storage(
                        "Timed out waiting for Google Drive sign-in in browser.".into(),
                    ));
                }
                std::thread::sleep(Duration::from_millis(80));
            }
            Err(e) => {
                return Err(CoreError::Storage(format!("OAuth callback failed: {e}")));
            }
        }
    };

    let client = build_http_client()?;
    let mut form = vec![
        ("code", auth_code.as_str()),
        ("client_id", clean_client_id),
        ("redirect_uri", redirect_uri.as_str()),
        ("grant_type", "authorization_code"),
        ("code_verifier", verifier.as_str()),
    ];
    let clean_secret = client_secret.map(str::trim).filter(|s| !s.is_empty());
    if let Some(secret) = clean_secret {
        form.push(("client_secret", secret));
    }

    let resp = client
        .post(token_endpoint)
        .form(&form)
        .send()
        .map_err(|e| CoreError::Storage(format!("token exchange failed: {e}")))?;
    let body_text = resp
        .text()
        .map_err(|e| CoreError::Storage(format!("token response read failed: {e}")))?;
    governor.record_transfer(&token_host, "gdrive oauth token", body_text.len() as u64);

    let parsed: TokenResponse = serde_json::from_str(&body_text)
        .map_err(|e| CoreError::Storage(format!("invalid token response: {e}")))?;
    if let Some(err) = parsed.error {
        let desc = parsed.error_description.unwrap_or_default();
        return Err(CoreError::Storage(format!("OAuth token error ({err}): {desc}")));
    }

    let access_token = parsed
        .access_token
        .filter(|s| !s.is_empty())
        .ok_or_else(|| CoreError::Storage("missing access_token in Google response".into()))?;
    let refresh_token = parsed
        .refresh_token
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            CoreError::Storage(
                "missing refresh_token in Google response (try revoking app access and reconnecting)".into(),
            )
        })?;
    let expires_in = parsed.expires_in.unwrap_or(3600).max(60);
    let expires_at_unix = now_unix_secs() + expires_in;
    let account_email = fetch_account_email(&client, &access_token, api_base, governor);

    let tokens = GdriveOAuthTokens {
        access_token,
        refresh_token,
        expires_at_unix,
        account_email,
    };
    store.save_tokens(&tokens)?;
    Ok(tokens)
}

pub fn get_valid_access_token(
    client_id: &str,
    client_secret: Option<&str>,
    token_endpoint: &str,
    refresh_lock: &Mutex<()>,
    governor: &NetworkGovernor,
    store: &dyn TokenStore,
) -> Result<String, CoreError> {
    get_valid_access_token_with_force(
        client_id,
        client_secret,
        token_endpoint,
        refresh_lock,
        governor,
        store,
        false,
    )
}

pub fn get_valid_access_token_with_force(
    client_id: &str,
    client_secret: Option<&str>,
    token_endpoint: &str,
    refresh_lock: &Mutex<()>,
    governor: &NetworkGovernor,
    store: &dyn TokenStore,
    force_refresh: bool,
) -> Result<String, CoreError> {
    let current = store
        .load_tokens()?
        .ok_or_else(|| CoreError::Storage("Google Drive is not connected.".into()))?;
    if !force_refresh && now_unix_secs() + 60 < current.expires_at_unix {
        return Ok(current.access_token);
    }

    let _guard = refresh_lock
        .lock()
        .map_err(|e| CoreError::Storage(e.to_string()))?;
    let latest = store
        .load_tokens()?
        .ok_or_else(|| CoreError::Storage("Google Drive is not connected.".into()))?;
    if !force_refresh && now_unix_secs() + 60 < latest.expires_at_unix {
        return Ok(latest.access_token);
    }

    let clean_client_id = client_id.trim();
    if clean_client_id.is_empty() {
        return Err(CoreError::Storage(
            "Google Cloud Client ID is missing in Settings.".into(),
        ));
    }

    let token_host = governor.authorize_url(
        Some(GOOGLE_DRIVE_PLUGIN_ID),
        token_endpoint,
        "gdrive token refresh",
    )?;
    let client = build_http_client()?;
    let mut form = vec![
        ("client_id", clean_client_id),
        ("grant_type", "refresh_token"),
        ("refresh_token", latest.refresh_token.as_str()),
    ];
    let clean_secret = client_secret.map(str::trim).filter(|s| !s.is_empty());
    if let Some(secret) = clean_secret {
        form.push(("client_secret", secret));
    }

    let resp = client
        .post(token_endpoint)
        .form(&form)
        .send()
        .map_err(|e| CoreError::Storage(format!("token refresh request failed: {e}")))?;
    let body_text = resp
        .text()
        .map_err(|e| CoreError::Storage(format!("token refresh read failed: {e}")))?;
    governor.record_transfer(&token_host, "gdrive token refresh", body_text.len() as u64);

    let parsed: TokenResponse = serde_json::from_str(&body_text)
        .map_err(|e| CoreError::Storage(format!("invalid refresh response: {e}")))?;
    if let Some(err) = parsed.error {
        if err == "invalid_grant" {
            return Err(CoreError::Storage(format!(
                "{GDRIVE_SESSION_EXPIRED_PREFIX} Google Drive session expired. Click Reconnect to sign in again."
            )));
        }
        let desc = parsed.error_description.unwrap_or_default();
        return Err(CoreError::Storage(format!("OAuth refresh failed ({err}): {desc}")));
    }

    let access_token = parsed
        .access_token
        .filter(|s| !s.is_empty())
        .ok_or_else(|| CoreError::Storage("missing access_token on refresh".into()))?;
    let refresh_token = parsed
        .refresh_token
        .filter(|s| !s.is_empty())
        .unwrap_or(latest.refresh_token);
    let expires_at_unix = now_unix_secs() + parsed.expires_in.unwrap_or(3600).max(60);

    let updated = GdriveOAuthTokens {
        access_token: access_token.clone(),
        refresh_token,
        expires_at_unix,
        account_email: latest.account_email,
    };
    store.save_tokens(&updated)?;
    Ok(access_token)
}

pub fn disconnect_account(
    revoke_endpoint: &str,
    governor: &NetworkGovernor,
    store: &dyn TokenStore,
) -> Result<(), CoreError> {
    if let Some(tokens) = store.load_tokens()? {
        if let Ok(host) = governor.authorize_url(
            Some(GOOGLE_DRIVE_PLUGIN_ID),
            revoke_endpoint,
            "gdrive oauth revoke",
        ) {
            if let Ok(client) = build_http_client() {
                if let Ok(resp) = client
                    .post(revoke_endpoint)
                    .form(&[("token", tokens.refresh_token.as_str())])
                    .send()
                {
                    let len = resp.content_length().unwrap_or(0);
                    governor.record_transfer(&host, "gdrive oauth revoke", len);
                }
            }
        }
    }
    store.delete_tokens()
}

pub fn sanitize_drive_folder_id(parent_id: &str) -> Result<String, CoreError> {
    let trimmed = parent_id.trim();
    if trimmed.is_empty() {
        return Ok("root".to_string());
    }
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Err(CoreError::Storage("invalid Google Drive folder id".into()));
    }
    Ok(trimmed.to_string())
}

pub fn list_drive_folders(
    access_token: &str,
    parent_id: &str,
    api_base: &str,
    governor: &NetworkGovernor,
) -> Result<Vec<GdriveFolderItem>, CoreError> {
    let safe_parent = sanitize_drive_folder_id(parent_id)?;
    let url = format!("{api_base}/files");
    let host = governor.authorize_url(
        Some(GOOGLE_DRIVE_PLUGIN_ID),
        &url,
        "gdrive list folders",
    )?;

    let q = format!(
        "'{safe_parent}' in parents and mimeType = 'application/vnd.google-apps.folder' and trashed = false"
    );
    let client = build_http_client()?;
    let resp = client
        .get(&url)
        .bearer_auth(access_token)
        .query(&[
            ("q", q.as_str()),
            ("fields", "files(id,name)"),
            ("orderBy", "name"),
            ("pageSize", "200"),
            ("includeItemsFromAllDrives", "true"),
            ("supportsAllDrives", "true"),
        ])
        .send()
        .map_err(|e| CoreError::Storage(format!("Drive folder list failed: {e}")))?;

    let status = resp.status();
    let text = resp
        .text()
        .map_err(|e| CoreError::Storage(format!("Drive folder response read failed: {e}")))?;
    governor.record_transfer(&host, "gdrive list folders", text.len() as u64);

    if !status.is_success() {
        return Err(CoreError::Storage(format!(
            "Google Drive API error ({status}): {text}"
        )));
    }

    let parsed: FilesListResponse = serde_json::from_str(&text)
        .map_err(|e| CoreError::Storage(format!("invalid Drive folder response: {e}")))?;
    Ok(parsed.files.unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugins::default_plugin_allowlists;
    use std::collections::HashMap;
    use std::io::Read;
    use std::sync::Arc;

    #[test]
    fn pkce_s256_challenge_and_auth_url_encoding() {
        let (verifier, challenge) = generate_pkce_pair();
        assert!(verifier.len() >= 43);
        let expected = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
        assert_eq!(challenge, expected);

        let url = build_auth_url(
            "123.apps.googleusercontent.com",
            "http://127.0.0.1:54321/callback",
            &challenge,
            "st_abc",
        );
        assert!(url.contains("response_type=code"));
        assert!(url.contains("code_challenge_method=S256"));
        assert!(url.contains("access_type=offline"));
        assert!(url.contains("drive.readonly"));
        assert!(url.contains("state=st_abc"));

        let (c, s, e) =
            parse_callback_query("GET /callback?code=abc%2F123&state=st_abc HTTP/1.1").unwrap();
        assert_eq!(c.as_deref(), Some("abc/123"));
        assert_eq!(s.as_deref(), Some("st_abc"));
        assert!(e.is_none());
    }

    #[test]
    fn loopback_oauth_exchange_refresh_invalid_grant_and_list_folders_against_mock_server() {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = server.local_addr().unwrap().port();
        let base_url = format!("http://127.0.0.1:{port}");
        let refresh_calls = Arc::new(Mutex::new(0usize));
        let refresh_calls_srv = Arc::clone(&refresh_calls);

        std::thread::spawn(move || {
            for stream in server.incoming().flatten() {
                let mut s = stream;
                let mut buf = [0u8; 4096];
                let n = s.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let first_line = req.lines().next().unwrap_or("");
                let (status, body) = if first_line.starts_with("POST /token") {
                    if req.contains("grant_type=authorization_code") {
                        (
                            "200 OK",
                            r#"{"access_token":"acc_1","refresh_token":"ref_1","expires_in":3600}"#,
                        )
                    } else {
                        let mut cnt = refresh_calls_srv.lock().unwrap();
                        *cnt += 1;
                        if *cnt == 1 {
                            ("200 OK", r#"{"access_token":"acc_2","expires_in":3600}"#)
                        } else {
                            (
                                "400 Bad Request",
                                r#"{"error":"invalid_grant","error_description":"Token expired"}"#,
                            )
                        }
                    }
                } else if first_line.starts_with("GET /about") {
                    ("200 OK", r#"{"user":{"emailAddress":"user@example.com"}}"#)
                } else if first_line.starts_with("GET /files") {
                    (
                        "200 OK",
                        r#"{"files":[{"id":"fld_1","name":"Music"},{"id":"fld_2","name":"FLAC"}]}"#,
                    )
                } else if first_line.starts_with("POST /revoke") {
                    ("200 OK", "{}")
                } else {
                    ("404 Not Found", "{}")
                };
                let resp = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = s.write_all(resp.as_bytes());
                let _ = s.flush();
            }
        });

        let mut allowlists = default_plugin_allowlists();
        allowlists.insert(
            GOOGLE_DRIVE_PLUGIN_ID.to_string(),
            vec!["127.0.0.1".to_string()],
        );
        let governor = NetworkGovernor::new(false, allowlists);
        let store = MemoryTokenStore::default();
        let token_endpoint = format!("{base_url}/token");
        let revoke_endpoint = format!("{base_url}/revoke");

        let tokens = connect_with_loopback(
            "client-id-123",
            Some("secret-xyz"),
            |auth_url| {
                let parsed = parse_callback_query(&format!(
                    "GET /callback?{} HTTP/1.1",
                    auth_url.split_once('?').unwrap().1
                ))
                .unwrap();
                let state = parsed.1.unwrap();
                let redirect_raw = auth_url
                    .split("redirect_uri=")
                    .nth(1)
                    .unwrap()
                    .split('&')
                    .next()
                    .unwrap();
                let redirect = percent_decode(redirect_raw);
                std::thread::spawn(move || {
                    let _ = reqwest::blocking::get(format!(
                        "{redirect}?code=auth_code_99&state={state}"
                    ));
                });
                Ok(())
            },
            &token_endpoint,
            &base_url,
            &governor,
            &store,
        )
        .unwrap();

        assert_eq!(tokens.access_token, "acc_1");
        assert_eq!(tokens.refresh_token, "ref_1");
        assert_eq!(tokens.account_email.as_deref(), Some("user@example.com"));

        // Force token expiry -> triggers refresh -> returns acc_2
        let mut expired = tokens.clone();
        expired.expires_at_unix = 0;
        store.save_tokens(&expired).unwrap();
        let refresh_lock = Mutex::new(());
        let refreshed = get_valid_access_token(
            "client-id-123",
            Some("secret-xyz"),
            &token_endpoint,
            &refresh_lock,
            &governor,
            &store,
        )
        .unwrap();
        assert_eq!(refreshed, "acc_2");

        // List folders against mock /files endpoint
        let folders = list_drive_folders(&refreshed, "root", &base_url, &governor).unwrap();
        assert_eq!(folders.len(), 2);
        assert_eq!(folders[0].name, "Music");

        // Second refresh returns invalid_grant -> GDRIVE_SESSION_EXPIRED error
        let mut expired2 = store.load_tokens().unwrap().unwrap();
        expired2.expires_at_unix = 0;
        store.save_tokens(&expired2).unwrap();
        let err = get_valid_access_token(
            "client-id-123",
            Some("secret-xyz"),
            &token_endpoint,
            &refresh_lock,
            &governor,
            &store,
        )
        .unwrap_err();
        assert!(err.to_string().contains(GDRIVE_SESSION_EXPIRED_PREFIX));

        // Offline Mode blocks API calls
        governor.set_offline(true);
        assert!(list_drive_folders(&refreshed, "root", &base_url, &governor).is_err());

        // Disconnect cleans token store even when offline
        disconnect_account(&revoke_endpoint, &governor, &store).unwrap();
        assert!(store.load_tokens().unwrap().is_none());

        // Unused HashMap import avoided
        let _ = HashMap::<String, String>::new();
    }
}

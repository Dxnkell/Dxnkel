// DXNKEL account: free access gated by Discord login and membership of the
// official DXNKEL Discord server. The launcher is a public OAuth client, so it
// never holds the Discord client secret. It runs a throwaway loopback server on
// 127.0.0.1:<os-chosen port> and starts the flow at the backend's /auth/login;
// Discord always returns to the backend's single registered callback (Discord
// does not allow dynamic redirect ports), and the backend hands a one-time code
// back to this loopback. The launcher proves possession of its PKCE verifier
// when it redeems that code at /auth/exchange, so an attacker who sees the code
// on the loopback cannot use it.
//
// Nothing here is a paid tier: access is free for every verified member.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail, ensure};
use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// The backend base URL is injected at build or run time. It is a placeholder on
/// purpose: with no real URL we report `not_configured` and never pretend a
/// production connection exists.
const DEFAULT_API_BASE_URL: &str = "";

const LOGIN_TIMEOUT: Duration = Duration::from_secs(300);
const HTTP_TIMEOUT: Duration = Duration::from_secs(30);

/// The configured backend base URL, trimmed of a trailing slash. Empty means
/// "not configured yet".
pub fn api_base_url() -> String {
    std::env::var("DXNKEL_API_BASE_URL")
        .ok()
        .map(|value| value.trim().trim_end_matches('/').to_owned())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| DEFAULT_API_BASE_URL.trim_end_matches('/').to_owned())
}

/// The session token lives in memory only, for the life of the launcher process.
/// It is a short-lived signed bearer token, never written to disk.
#[derive(Clone, Default)]
pub struct AuthState {
    session: Arc<Mutex<Option<String>>>,
}

impl AuthState {
    fn store(&self, token: String) {
        *self.session.lock().unwrap() = Some(token);
    }
    fn token(&self) -> Option<String> {
        self.session.lock().unwrap().clone()
    }
    fn clear(&self) {
        *self.session.lock().unwrap() = None;
    }
}

/// What the UI shows. `state` is one of: not_configured, signed_out, member,
/// not_member, unavailable. There is no "pro" or "paid" state — a member has
/// free access to everything.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub state: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub discord_id: Option<String>,
    pub admin: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub access_level: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

impl Account {
    fn plain(state: &str) -> Self {
        Self { state: state.into(), discord_id: None, admin: false, access_level: None, detail: None }
    }
    pub fn not_configured() -> Self {
        Self::plain("not_configured")
    }
    pub fn signed_out() -> Self {
        Self::plain("signed_out")
    }
    fn not_member() -> Self {
        Self::plain("not_member")
    }
    fn unavailable(detail: impl Into<String>) -> Self {
        Self { detail: Some(detail.into()), ..Self::plain("unavailable") }
    }
    fn member(discord_id: String, access_level: String, admin: bool) -> Self {
        Self {
            state: "member".into(),
            discord_id: Some(discord_id),
            admin,
            access_level: Some(access_level),
            detail: None,
        }
    }
}

#[derive(Deserialize)]
struct ExchangeResponse {
    session: String,
    #[serde(rename = "discordId")]
    discord_id: String,
    #[serde(rename = "accessLevel")]
    access_level: String,
    admin: bool,
}

#[derive(Deserialize)]
struct MeResponse {
    #[serde(rename = "discordId")]
    discord_id: String,
    #[serde(rename = "accessLevel")]
    access_level: String,
    admin: bool,
}

// -- pure helpers (unit tested) ------------------------------------------------

/// base64url without padding (RFC 4648 §5), the encoding PKCE uses.
fn base64url(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] =
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = chunk.get(1).copied().map_or(0, u32::from);
        let b2 = chunk.get(2).copied().map_or(0, u32::from);
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(ALPHABET[((n >> 18) & 63) as usize] as char);
        out.push(ALPHABET[((n >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            out.push(ALPHABET[((n >> 6) & 63) as usize] as char);
        }
        if chunk.len() > 2 {
            out.push(ALPHABET[(n & 63) as usize] as char);
        }
    }
    out
}

/// The S256 challenge for a verifier: base64url(sha256(verifier)).
fn challenge_for(verifier: &str) -> String {
    base64url(&Sha256::digest(verifier.as_bytes()))
}

/// 32 CSPRNG bytes as base64url (43 unreserved chars): a valid PKCE verifier or
/// OAuth state value.
fn random_token() -> Result<String> {
    let mut bytes = [0u8; 32];
    getrandom::getrandom(&mut bytes).map_err(|error| anyhow!("Secure random source failed: {error}"))?;
    Ok(base64url(&bytes))
}

fn build_login_url(base: &str, redirect_uri: &str, state: &str, challenge: &str) -> String {
    format!(
        "{base}/auth/login?redirect_uri={}&state={state}&code_challenge={challenge}&code_challenge_method=S256",
        urlencode(redirect_uri),
    )
}

/// Percent-encode everything outside the RFC 3986 unreserved set. Enough for a
/// loopback URL in a query string.
fn urlencode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => out.push(byte as char),
            other => out.push_str(&format!("%{other:02X}")),
        }
    }
    out
}

/// The request target (path + query) of a loopback `GET`, or None for anything
/// else. We only ever expect one line: `GET /callback?... HTTP/1.1`.
fn request_target(request_line: &str) -> Option<&str> {
    let mut parts = request_line.split_whitespace();
    if parts.next()? != "GET" {
        return None;
    }
    parts.next()
}

fn query_param(target: &str, key: &str) -> Option<String> {
    let query = target.split_once('?')?.1;
    query.split('&').find_map(|pair| {
        let (name, value) = pair.split_once('=')?;
        (name == key).then(|| value.to_owned())
    })
}

/// Validate the callback and extract the one-time handoff code. The backend
/// redirects here with `?code=&state=` on success, or `?error=&state=` when the
/// user is not a member or Discord was unreachable.
fn callback_code(target: &str, expected_state: &str) -> Result<String> {
    if let Some(error) = query_param(target, "error") {
        bail!(match error.as_str() {
            "not_a_member" => "You are not in the official DXNKEL Discord server. Join it, then sign in again.".to_owned(),
            "discord_unavailable" => "Discord could not be reached. Try again in a moment.".to_owned(),
            other => format!("Discord login failed ({other})."),
        });
    }
    let state = query_param(target, "state").unwrap_or_default();
    ensure!(state == expected_state, "Login response did not match this request. Try again.");
    query_param(target, "code").context("The login response carried no authorization code.")
}

/// Map a `/api/me` HTTP status + body to an [`Account`].
fn account_from_me(status: u16, body: &str) -> Account {
    match status {
        200 => match serde_json::from_str::<MeResponse>(body) {
            Ok(me) => Account::member(me.discord_id, me.access_level, me.admin),
            Err(error) => Account::unavailable(format!("Unexpected response from the server: {error}")),
        },
        401 => Account::signed_out(),
        403 => Account::not_member(),
        503 => Account::unavailable("Discord could not be reached. Your access is unchanged; try again shortly."),
        other => Account::unavailable(format!("The server returned HTTP {other}.")),
    }
}

// -- network / IO (not unit tested; exercised on real hardware and CI e2e) -----

fn http_client() -> Result<Client> {
    Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .timeout(HTTP_TIMEOUT)
        .user_agent(concat!("DXNKEL-Launcher/", env!("CARGO_PKG_VERSION")))
        .build()
        .context("Creating the HTTP client")
}

#[cfg(windows)]
fn open_in_browser(url: &str) -> Result<()> {
    let explorer = std::env::var_os("WINDIR")
        .map(std::path::PathBuf::from)
        .context("The Windows folder could not be located")?
        .join("explorer.exe");
    std::process::Command::new(explorer)
        .arg(url)
        .spawn()
        .context("Opening your browser")?;
    Ok(())
}

#[cfg(not(windows))]
fn open_in_browser(url: &str) -> Result<()> {
    std::process::Command::new("xdg-open")
        .arg(url)
        .spawn()
        .context("Opening your browser")?;
    Ok(())
}

/// Serve a single loopback callback, answer the browser, and return the code.
fn wait_for_callback(listener: &TcpListener, expected_state: &str) -> Result<String> {
    listener.set_nonblocking(true).context("Configuring the loopback server")?;
    let deadline = Instant::now() + LOGIN_TIMEOUT;
    loop {
        if Instant::now() >= deadline {
            bail!("Timed out waiting for Discord sign-in. Try again.");
        }
        match listener.accept() {
            Ok((mut stream, _)) => {
                stream.set_nonblocking(false).ok();
                stream.set_read_timeout(Some(Duration::from_secs(10))).ok();
                let mut line = String::new();
                BufReader::new(&stream)
                    .read_line(&mut line)
                    .context("Reading the loopback callback")?;
                let outcome = request_target(&line)
                    .context("Malformed loopback request")
                    .and_then(|target| callback_code(target, expected_state));
                let page = match &outcome {
                    Ok(_) => "<!doctype html><meta charset=utf-8><title>DXNKEL</title><body style=\"font-family:system-ui;background:#111;color:#eee;text-align:center;padding:4rem\"><h1>DXNKEL</h1><p>You are signed in. You can close this tab and return to the launcher.</p></body>",
                    Err(_) => "<!doctype html><meta charset=utf-8><title>DXNKEL</title><body style=\"font-family:system-ui;background:#111;color:#eee;text-align:center;padding:4rem\"><h1>DXNKEL</h1><p>Sign-in did not complete. You can close this tab and try again from the launcher.</p></body>",
                };
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}",
                    page.len(),
                );
                return outcome;
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(150));
            }
            Err(error) => return Err(error).context("Accepting the loopback callback"),
        }
    }
}

fn exchange(client: &Client, base: &str, code: &str, verifier: &str) -> Result<ExchangeResponse> {
    // The crate's reqwest has no `json` feature, so serialize the body by hand.
    let body = serde_json::to_vec(&serde_json::json!({ "code": code, "code_verifier": verifier }))
        .context("Encoding the login request")?;
    let response = client
        .post(format!("{base}/auth/exchange"))
        .header("content-type", "application/json")
        .body(body)
        .send()
        .context("Redeeming the login code")?;
    let status = response.status();
    let body = response.text().unwrap_or_default();
    if !status.is_success() {
        let detail = serde_json::from_str::<serde_json::Value>(&body)
            .ok()
            .and_then(|value| value.get("error").and_then(|e| e.as_str()).map(str::to_owned))
            .unwrap_or_else(|| format!("HTTP {}", status.as_u16()));
        bail!("The server rejected the login ({detail}).");
    }
    serde_json::from_str(&body).context("Reading the login response")
}

/// Run the whole loopback + PKCE login and store the session on success.
pub fn login(auth: &AuthState) -> Result<Account> {
    let base = api_base_url();
    if base.is_empty() {
        return Ok(Account::not_configured());
    }
    let listener = TcpListener::bind("127.0.0.1:0")
        .context("Could not open a local port for the Discord sign-in. Check that no firewall blocks local connections.")?;
    let port = listener.local_addr().context("Reading the loopback port")?.port();
    let redirect_uri = format!("http://127.0.0.1:{port}/callback");

    let verifier = random_token()?;
    let challenge = challenge_for(&verifier);
    let state = random_token()?;

    open_in_browser(&build_login_url(&base, &redirect_uri, &state, &challenge))?;

    let code = wait_for_callback(&listener, &state)?;
    drop(listener); // close the loopback server as soon as the callback lands

    let client = http_client()?;
    let exchanged = exchange(&client, &base, &code, &verifier)?;
    auth.store(exchanged.session);
    Ok(Account::member(exchanged.discord_id, exchanged.access_level, exchanged.admin))
}

/// Re-check the stored session against the backend (free access / suspended /
/// degraded). Signed out when there is no token.
pub fn status(auth: &AuthState) -> Result<Account> {
    let base = api_base_url();
    if base.is_empty() {
        return Ok(Account::not_configured());
    }
    let Some(token) = auth.token() else {
        return Ok(Account::signed_out());
    };
    let client = http_client()?;
    let response = client
        .get(format!("{base}/api/me"))
        .bearer_auth(&token)
        .send()
        .context("Checking your DXNKEL account")?;
    let status = response.status().as_u16();
    let body = response.text().unwrap_or_default();
    let account = account_from_me(status, &body);
    // A revoked membership invalidates the token; drop it so the UI returns to
    // a clean signed-out state on the next action.
    if account.state == "not_member" {
        auth.clear();
    }
    Ok(account)
}

/// Forget the session locally and tell the backend (best effort).
pub fn logout(auth: &AuthState) -> Result<()> {
    let base = api_base_url();
    let token = auth.token();
    auth.clear();
    if !base.is_empty()
        && let Some(token) = token
        && let Ok(client) = http_client()
    {
        let _ = client.post(format!("{base}/auth/logout")).bearer_auth(token).send();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64url_matches_known_vectors_and_has_no_padding() {
        assert_eq!(base64url(b""), "");
        assert_eq!(base64url(b"f"), "Zg");
        assert_eq!(base64url(b"fo"), "Zm8");
        assert_eq!(base64url(b"foo"), "Zm9v");
        assert_eq!(base64url(b"foob"), "Zm9vYg");
        // 32 bytes -> 43 chars, the PKCE verifier/challenge length.
        assert_eq!(base64url(&[0u8; 32]).len(), 43);
        assert!(!base64url(&[255u8; 32]).contains('='));
    }

    #[test]
    fn challenge_is_base64url_sha256_and_valid_length() {
        // base64url(sha256("")) is the canonical S256 of an empty verifier.
        assert_eq!(challenge_for(""), "47DEQpj8HBSa-_TImW-5JCeuQeRkm5NMpJWZG3hSuFU");
        assert_eq!(challenge_for("abc").len(), 43);
    }

    #[test]
    fn login_url_encodes_the_loopback_redirect_and_pins_s256() {
        let url = build_login_url("https://api.example", "http://127.0.0.1:53170/callback", "st4te", "chal");
        assert!(url.starts_with("https://api.example/auth/login?"));
        assert!(url.contains("redirect_uri=http%3A%2F%2F127.0.0.1%3A53170%2Fcallback"));
        assert!(url.contains("&state=st4te"));
        assert!(url.contains("&code_challenge=chal"));
        assert!(url.contains("&code_challenge_method=S256"));
    }

    #[test]
    fn request_target_only_accepts_get() {
        assert_eq!(request_target("GET /callback?code=a HTTP/1.1"), Some("/callback?code=a"));
        assert_eq!(request_target("POST /callback HTTP/1.1"), None);
        assert_eq!(request_target(""), None);
    }

    #[test]
    fn callback_requires_a_matching_state_and_returns_the_code() {
        assert_eq!(callback_code("/callback?code=handoff&state=abc", "abc").unwrap(), "handoff");
        assert!(callback_code("/callback?code=handoff&state=evil", "abc").is_err());
        assert!(callback_code("/callback?state=abc", "abc").is_err()); // no code
    }

    #[test]
    fn callback_surfaces_backend_errors_without_a_code() {
        let not_member = callback_code("/callback?error=not_a_member&state=abc", "abc").unwrap_err();
        assert!(not_member.to_string().contains("official DXNKEL Discord server"));
        let outage = callback_code("/callback?error=discord_unavailable&state=abc", "abc").unwrap_err();
        assert!(outage.to_string().contains("could not be reached"));
    }

    #[test]
    fn me_status_maps_to_account_states() {
        let member = account_from_me(200, r#"{"discordId":"u1","accessLevel":"free","admin":true}"#);
        assert_eq!(member.state, "member");
        assert_eq!(member.discord_id.as_deref(), Some("u1"));
        assert_eq!(member.access_level.as_deref(), Some("free"));
        assert!(member.admin);
        assert_eq!(account_from_me(401, "").state, "signed_out");
        assert_eq!(account_from_me(403, "").state, "not_member");
        assert_eq!(account_from_me(503, "").state, "unavailable");
        assert_eq!(account_from_me(500, "").state, "unavailable");
    }

    #[test]
    fn api_base_url_trims_and_falls_back_to_not_configured() {
        // SAFETY: single-threaded test; restore the variable afterwards.
        unsafe { std::env::set_var("DXNKEL_API_BASE_URL", "https://api.example/") };
        assert_eq!(api_base_url(), "https://api.example");
        unsafe { std::env::set_var("DXNKEL_API_BASE_URL", "   ") };
        assert!(api_base_url().is_empty());
        unsafe { std::env::remove_var("DXNKEL_API_BASE_URL") };
    }
}

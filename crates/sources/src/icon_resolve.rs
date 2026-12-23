//! Shared icon/avatar resolver for chat parsers.
//!
//! Parsers call into this module instead of doing network I/O directly, so
//! each `*_parser.rs` stays pure (per AGENTS.md §7).
//!
//! No caching — every call hits the network. If caching becomes necessary,
//! use a bounded cache (LRU with a size cap), not an unbounded `HashMap`.

use std::time::Duration;

/// Resolve a Twitch user avatar by username.
///
/// Tries two sources in order:
/// 1. `decapi.me/twitch/avatar/{username}` — returns the avatar URL as plain
///    text in the response body (NOT a redirect, despite the endpoint name).
/// 2. `api.ivr.fi/v2/twitch/user?login={username}` — JSON with a `logo` field.
///
/// Returns `None` if both fail or return a non-CDN URL.
pub async fn resolve_twitch_avatar(username: &str) -> Option<String> {
    if username.is_empty() {
        return None;
    }

    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::limited(3))
        .timeout(Duration::from_secs(5))
        .build()
        .ok()?;

    if let Some(url) = try_decapi(&client, username).await {
        return Some(url);
    }
    try_ivr(&client, username).await
}

/// decapi.me returns the avatar URL as a plain-text body.
async fn try_decapi(client: &reqwest::Client, username: &str) -> Option<String> {
    let url = format!("https://decapi.me/twitch/avatar/{}", username);
    let resp = client.get(&url).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let body = resp.text().await.ok()?;
    let body = body.trim();
    if body.starts_with("https://static-cdn.jtvnw.net") {
        Some(body.to_string())
    } else {
        None
    }
}

/// ivr.fi returns JSON: `[{"logo": "https://static-cdn.jtvnw.net/..."}]`.
async fn try_ivr(client: &reqwest::Client, username: &str) -> Option<String> {
    let url = format!("https://api.ivr.fi/v2/twitch/user?login={}", username);
    let resp = client.get(&url).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let json: serde_json::Value = resp.json().await.ok()?;
    let logo = json
        .as_array()?
        .first()?
        .get("logo")?
        .as_str()?;
    if logo.is_empty() {
        return None;
    }
    Some(logo.to_string())
}
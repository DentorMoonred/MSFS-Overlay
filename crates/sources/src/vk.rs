//! VK Live chat watcher over Centrifugo WebSocket (JSON protocol).
//!
//! Settings: user enters a channel slug (e.g. `jove`), a URL, or a numeric ID.
//! The slug is resolved to a numeric channel ID via the public VK Live API,
//! then the watcher subscribes to `channel-chat:{id}@0` — that is where chat
//! messages flow for live streams.
//!
//! Token is fetched anonymously from the channel page HTML using a browser-
//! like HTTP client (full headers + cookie jar). No login needed.
//!
//! VK pushes a lot of noise on the same channel (channel info, video pings,
//! recommendations). Those frames are filtered at the type level before the
//! full parse, so a 50 KB channel-info push costs one JSON tokenization and
//! nothing else.

use futures_util::{SinkExt, StreamExt};
use overlay_config::VkSettings;
use overlay_core::OverlayMessage;
use once_cell::sync::Lazy;
use reqwest::header;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::time::Duration;
use tokio::sync::{broadcast, watch};
use tokio_tungstenite::{
    connect_async,
    tungstenite::{client::IntoClientRequest, http::HeaderValue, Message},
};

use crate::vk_parser::{parse_push_text, peek_push_type};

const CENTRIFUGO_WS_URL: &str =
    "wss://pubsub.live.vkvideo.ru/connection/websocket?cf_protocol_version=v2";
const CHANNEL_API_BASE: &str = "https://api.live.vkvideo.ru/v1/channel";
const RECONNECT_DELAY: Duration = Duration::from_secs(5);

/// Browser User-Agent used for HTTP (API + token fetch) and WebSocket upgrade.
const BROWSER_UA: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/159.0.0.0 Safari/537.36";

/// Bound on the seen-message-id cache.
const SEEN_IDS_LIMIT: usize = 100_000;

/// In-memory cache: page slug -> JWT.
/// The token is IP-bound and lives ~30 days, so a per-session cache is enough.
/// Negative results are NOT cached, so the next attempt will re-fetch the HTML.
static TOKEN_CACHE: Lazy<Mutex<HashMap<String, String>>> =
    Lazy::new(|| Mutex::new(HashMap::new()));

// --- Channel input parsing --------------------------------------------------

enum ChannelInput {
    Id(u64),
    Slug(String),
}

/// Parse user settings into either a numeric ID or a lowercase slug.
/// Accepts: `jove`, `@jove`, `https://live.vkvideo.ru/jove`, trailing slash,
/// query string, fragment, or a numeric ID (`19209857`).
fn parse_channel_input(raw: &str) -> Option<ChannelInput> {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return None;
    }
    let last = trimmed.rsplit('/').next().unwrap_or(trimmed);
    let last = last.split('?').next().unwrap_or(last);
    let last = last.split('#').next().unwrap_or(last);
    let cleaned = last.trim_start_matches('@');
    if cleaned.is_empty() {
        return None;
    }
    if let Ok(id) = cleaned.parse::<u64>() {
        return Some(ChannelInput::Id(id));
    }
    Some(ChannelInput::Slug(cleaned.to_lowercase()))
}

struct ResolvedChannel {
    /// Slug or ID string used for the page URL (token fetch).
    slug: String,
    /// Numeric channel ID used for subscription (`channel-chat:{id}@0`).
    id: u64,
}

async fn resolve_channel(
    client: &reqwest::Client,
    input: &ChannelInput,
) -> Result<ResolvedChannel, String> {
    match input {
        ChannelInput::Slug(slug) => {
            let info = fetch_channel_info(client, slug).await?;
            let id = extract_channel_id(&info).ok_or_else(|| {
                let preview: String = info.to_string().chars().take(300).collect();
                format!("channel id not found in API for slug '{slug}'; preview: {preview}")
            })?;
            Ok(ResolvedChannel {
                slug: slug.clone(),
                id,
            })
        }
        ChannelInput::Id(id) => {
            // Try to get the slug for the page URL; fall back to the ID string.
            let slug = match fetch_channel_info(client, &id.to_string()).await {
                Ok(info) => extract_channel_slug(&info).unwrap_or_else(|| id.to_string()),
                Err(_) => id.to_string(),
            };
            Ok(ResolvedChannel { slug, id: *id })
        }
    }
}

async fn fetch_channel_info(client: &reqwest::Client, input: &str) -> Result<Value, String> {
    let url = format!("{CHANNEL_API_BASE}/{input}");
    let resp = client
        .get(&url)
        .header(header::REFERER, "https://live.vkvideo.ru/")
        .header(header::ACCEPT, "application/json")
        .send()
        .await
        .map_err(|e| format!("GET {url} failed: {e}"))?;
    let status = resp.status();
    let body = resp
        .text()
        .await
        .map_err(|e| format!("read body failed: {e}"))?;
    if !status.is_success() {
        let preview: String = body.chars().take(200).collect();
        return Err(format!("channel API {status}: {preview}"));
    }
    serde_json::from_str(&body).map_err(|e| format!("channel API invalid JSON: {e}"))
}

/// Extract the numeric channel ID from a channel-info API response.
/// Tries several paths because the exact shape may vary between API versions.
fn extract_channel_id(v: &Value) -> Option<u64> {
    for path in [
        &["data", "channel", "id"][..],
        &["data", "channel", "channelId"][..],
        &["data", "channel", "channel_id"][..],
        &["channel", "id"][..],
        &["data", "id"][..],
        &["id"][..],
    ] {
        if let Some(id) = get_path(v, path).and_then(Value::as_u64) {
            return Some(id);
        }
    }
    None
}

fn extract_channel_slug(v: &Value) -> Option<String> {
    for path in [
        &["data", "channel", "url"][..],
        &["channel", "url"][..],
        &["data", "url"][..],
        &["url"][..],
    ] {
        if let Some(slug) = get_path(v, path).and_then(Value::as_str) {
            let s = slug.trim();
            if !s.is_empty() {
                return Some(s.to_string());
            }
        }
    }
    None
}

fn get_path<'a>(v: &'a Value, path: &[&str]) -> Option<&'a Value> {
    let mut cur = v;
    for key in path {
        cur = cur.get(*key)?;
    }
    Some(cur)
}

// --- Watcher ---------------------------------------------------------------

pub fn spawn_vk_watcher(
    tx: broadcast::Sender<OverlayMessage>,
    mut rx: watch::Receiver<VkSettings>,
) {
    std::thread::spawn(move || {
        let rt = match tokio::runtime::Runtime::new() {
            Ok(r) => r,
            Err(e) => {
                eprintln!("[VK] failed to create tokio runtime: {e}");
                return;
            }
        };

        rt.block_on(async move {
            loop {
                let cfg = rx.borrow().clone();
                let raw_channel = cfg.channel.as_deref().unwrap_or("").trim().to_string();

                if !cfg.enabled || parse_channel_input(&raw_channel).is_none() {
                    println!("[VK] disabled or invalid channel, waiting...");
                    if rx.changed().await.is_err() {
                        break;
                    }
                    continue;
                }

                println!("[VK] connecting to channel: {raw_channel}");

                tokio::select! {
                    _ = run_chat(tx.clone(), cfg, raw_channel) => {
                        println!("[VK] disconnected, retry in 5s");
                        tokio::time::sleep(RECONNECT_DELAY).await;
                    }
                    _ = rx.changed() => {
                        println!("[VK] settings changed, reconnecting...");
                    }
                }
            }
        });
    });
}

async fn run_chat(
    tx: broadcast::Sender<OverlayMessage>,
    cfg: VkSettings,
    raw_channel: String,
) {
    let mut seen_ids: HashSet<u64> = HashSet::new();

    // One HTTP client for API lookup + token fetch, sharing anonymous cookies.
    let http = match reqwest::Client::builder()
        .user_agent(BROWSER_UA)
        .cookie_store(true)
        .timeout(Duration::from_secs(15))
        .default_headers(browser_default_headers())
        .build()
    {
        Ok(c) => c,
        Err(e) => {
            eprintln!("[VK] http client build failed: {e}");
            return;
        }
    };

    // Warm-up: get anonymous session cookies from the site root.
    let _ = http.get("https://live.vkvideo.ru/").send().await;

    // Parse + resolve: slug <-> numeric ID.
    let Some(input) = parse_channel_input(&raw_channel) else {
        eprintln!("[VK] invalid channel input: '{raw_channel}'");
        return;
    };
    let resolved = match resolve_channel(&http, &input).await {
        Ok(r) => r,
        Err(e) => {
            eprintln!("[VK] channel resolve failed: {e}");
            return;
        }
    };
    println!(
        "[VK] channel resolved: slug={}, id={}",
        resolved.slug, resolved.id
    );

    // Token: manual override in settings, otherwise auto-fetch by slug.
    let token = match cfg
        .connect_token
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(t) => {
            println!("[VK] using manual connect_token from settings");
            t.to_string()
        }
        None => match fetch_connect_token(&http, &resolved.slug).await {
            Ok(t) => {
                println!("[VK] token ok ({} chars)", t.len());
                t
            }
            Err(e) => {
                eprintln!("[VK] token fetch failed: {e}");
                return;
            }
        },
    };

    // WebSocket upgrade.
    let mut req = match CENTRIFUGO_WS_URL.into_client_request() {
        Ok(r) => r,
        Err(e) => {
            eprintln!("[VK] invalid websocket url: {e}");
            return;
        }
    };
    {
        let h = req.headers_mut();
        h.insert("Origin", HeaderValue::from_static("https://live.vkvideo.ru"));
        h.insert("User-Agent", HeaderValue::from_static(BROWSER_UA));
    }

    let (ws_stream, _) = match connect_async(req).await {
        Ok(c) => c,
        Err(e) => {
            eprintln!("[VK] ws connect failed: {e}");
            return;
        }
    };
    println!("[VK] websocket connected");

    let (mut write, mut read) = ws_stream.split();

    // Send `connect` immediately (before any HTTP, to avoid `3502 stale`).
    let connect_cmd = json!({ "id": 1, "connect": { "token": token } });
    if let Err(e) = write
        .send(Message::Text(connect_cmd.to_string().into()))
        .await
    {
        eprintln!("[VK] failed to send connect: {e}");
        return;
    }

    let mut connected = false;

    while let Some(frame) = read.next().await {
        if seen_ids.len() > SEEN_IDS_LIMIT {
            seen_ids.clear();
        }

        match frame {
            Ok(Message::Text(text)) => {
                let trimmed = text.trim();

                // Centrifugo ping — reply with `{}`.
                if trimmed == "{}" {
                    if write.send(Message::Text("{}".into())).await.is_err() {
                        return;
                    }
                    continue;
                }

                // Pre-connect: wait for the `connect` reply (id == 1).
                if !connected {
                    if let Ok(val) = serde_json::from_str::<Value>(trimmed) {
                        if val.get("id").and_then(Value::as_u64) == Some(1) {
                            if let Some(err) = val.get("error") {
                                eprintln!("[VK] connect rejected: {err}");
                                return;
                            }
                            connected = true;
                            println!("[VK] centrifugo connected");

                            // Subscribe ONLY to `channel-chat:{id}@0`.
                            // The plain channel carries metadata noise, not chat.
                            let sub = json!({
                                "id": 2,
                                "subscribe": {
                                    "channel": format!("channel-chat:{}@0", resolved.id)
                                }
                            });
                            if write
                                .send(Message::Text(sub.to_string().into()))
                                .await
                                .is_err()
                            {
                                return;
                            }
                            println!(
                                "[VK] subscribed to channel-chat:{}@0",
                                resolved.id
                            );
                        }
                    }
                    continue;
                }

                // Post-connect. Peek the push type first: VK sends lots of
                // noise on the same channel (channel info, video pings,
                // recommendations). Only the two message types get full parse.
                match peek_push_type(trimmed) {
                    Some(kind) if kind == "message" || kind == "message_v8" => {
                        if let Some(msg) = parse_push_text(trimmed, &mut seen_ids) {
                            let _ = tx.send(OverlayMessage::Chat(msg));
                        }
                    }
                    Some(_) => {
                        // Non-chat push (channel_info, video_ping, ...); skip.
                    }
                    None => {
                        // Control frame (subscribe ack/error, ping echo, etc.).
                        // Log errors only, skip the rest silently.
                        if let Ok(val) = serde_json::from_str::<Value>(trimmed) {
                            if let Some(err) = val.get("error") {
                                eprintln!("[VK] server error: {err}");
                            }
                        }
                    }
                }
            }
            Ok(Message::Binary(bin)) => {
                // Control frames are always text in Centrifugo v2 JSON, so a
                // binary frame is a chat push. Parse directly.
                if let Ok(text) = std::str::from_utf8(&bin) {
                    if let Some(msg) = parse_push_text(text, &mut seen_ids) {
                        let _ = tx.send(OverlayMessage::Chat(msg));
                    }
                }
            }
            Ok(Message::Ping(payload)) => {
                if write.send(Message::Pong(payload)).await.is_err() {
                    return;
                }
            }
            Ok(Message::Pong(_)) => {}
            Ok(Message::Close(frame)) => {
                eprintln!("[VK] closed by remote: {frame:?}");
                return;
            }
            Ok(Message::Frame(_)) => {}
            Err(e) => {
                eprintln!("[VK] ws error: {e}");
                return;
            }
        }
    }
}

// --- Token fetch -----------------------------------------------------------

async fn fetch_connect_token(client: &reqwest::Client, page_slug: &str) -> Result<String, String> {
    if let Some(cached) = TOKEN_CACHE.lock().unwrap().get(page_slug).cloned() {
        return Ok(cached);
    }

    let page_url = format!("https://live.vkvideo.ru/{page_slug}");
    let html = client
        .get(&page_url)
        .header(header::REFERER, "https://live.vkvideo.ru/")
        .send()
        .await
        .map_err(|e| format!("GET {page_url} failed: {e}"))?
        .text()
        .await
        .map_err(|e| format!("read body failed: {e}"))?;

    match extract_token_from_html(&html) {
        Some(token) => {
            TOKEN_CACHE
                .lock()
                .unwrap()
                .insert(page_slug.to_string(), token.clone());
            Ok(token)
        }
        None => Err(format!(
            "token not found in HTML for '{page_slug}' (len={}, has 'websocket'={}, has 'token'={})",
            html.len(),
            html.contains("\"websocket\""),
            html.contains("\"token\""),
        )),
    }
}

fn browser_default_headers() -> header::HeaderMap {
    let mut h = header::HeaderMap::new();
    for (name, value) in [
        (
            "accept",
            "text/html,application/xhtml+xml,application/xml;q=0.9,image/avif,image/webp,*/*;q=0.8",
        ),
        ("accept-language", "ru-RU,ru;q=0.9,en-US;q=0.8,en;q=0.7"),
        ("upgrade-insecure-requests", "1"),
        ("sec-fetch-dest", "document"),
        ("sec-fetch-mode", "navigate"),
        ("sec-fetch-site", "none"),
        ("sec-fetch-user", "?1"),
        ("cache-control", "max-age=0"),
    ] {
        h.insert(
            header::HeaderName::from_static(name),
            header::HeaderValue::from_static(value),
        );
    }
    h
}

/// Extract the websocket JWT from the SSR app-config JSON.
///
/// The HTML contains two `"websocket"` keys:
///   1. a URL string: `"websocket":"wss://pubsub..."`
///   2. a config object: `"websocket":{"isEnabled":true,...,"token":"eyJ..."}`
/// We must skip the first one and read the token from the second.
fn extract_token_from_html(html: &str) -> Option<String> {
    let key = "\"websocket\"";
    let mut search_from = 0;

    while let Some(rel) = html[search_from..].find(key) {
        let pos = search_from + rel;
        let after_key = &html[pos + key.len()..];
        let after_key = after_key.trim_start();

        let Some(after_colon) = after_key.strip_prefix(':') else {
            search_from = pos + 1;
            continue;
        };
        let after_colon = after_colon.trim_start();
        if !after_colon.starts_with('{') {
            search_from = pos + 1;
            continue;
        }

        let window = &after_colon[..after_colon.len().min(2048)];
        if let Some(tok_key_pos) = window.find("\"token\"") {
            let after_tok_key = &window[tok_key_pos + "\"token\"".len()..];
            let after_tok_key = after_tok_key.trim_start();

            if let Some(after_tok_colon) = after_tok_key.strip_prefix(':') {
                let after_tok_colon = after_tok_colon.trim_start();
                if let Some(after_quote) = after_tok_colon.strip_prefix('"') {
                    if let Some(end) = after_quote.find('"') {
                        let token = &after_quote[..end];
                        if token.starts_with("eyJ") && token.len() > 50 {
                            return Some(token.to_string());
                        }
                    }
                }
            }
        }

        search_from = pos + 1;
    }

    None
}
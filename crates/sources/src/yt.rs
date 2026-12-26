//! YouTube chat watcher (InnerTube).
//!
//! No brainrot — everything is our own:
//!   * resolve video ID via `youtube.com/@<handle>/live` or
//!     `youtube.com/channel/<id>/live` — redirect (old behaviour) OR
//!     HTML fallback: `<meta itemprop="videoId">` / `ytInitialPlayerResponse`
//!   * fetch `live_chat` page -> extract `ytInitialData`, API key, client version
//!   * poll `get_live_chat` with `continuation` -> parse actions -> next continuation
//!
//! API shape check: on the first successful response we verify that
//! `continuationContents.liveChatContinuation` is present. If not, log a
//! single error and bail — the program will wait for an update rather than
//! trying to adapt at runtime.

use crate::yt_parser::parse_actions;
use overlay_config::YoutubeSettings;
use overlay_core::OverlayMessage;
use serde_json::Value;
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tokio::sync::{broadcast, watch};

const VIDEO_ID_LEN: usize = 11;
const INITIAL_SNAPSHOT_LIMIT: usize = 3;
const RECONNECT_DELAY: Duration = Duration::from_secs(5);
const DEFAULT_POLL_MS: u64 = 5000;

/// Public web InnerTube API key, used as fallback if not found in HTML.
const FALLBACK_API_KEY: &str = "AIzaSyAO_FJ2SlqU8Q4STEHLGCilw_Y9_11qcW8";

const BROWSER_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) \
    AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36";

static SHAPE_ERROR_LOGGED: AtomicBool = AtomicBool::new(false);

// --- Watcher ---

pub fn spawn_youtube_watcher(
    tx: broadcast::Sender<OverlayMessage>,
    mut rx: watch::Receiver<YoutubeSettings>,
) {
    std::thread::spawn(move || {
        let rt = match tokio::runtime::Runtime::new() {
            Ok(r) => r,
            Err(e) => {
                eprintln!("[YouTube] runtime: {e}");
                return;
            }
        };

        rt.block_on(async move {
            loop {
                let cfg = rx.borrow().clone();

                if !cfg.enabled || cfg.channel.as_deref().unwrap_or("").is_empty() {
                    println!("[YouTube] disabled or no channel set, waiting...");
                    if rx.changed().await.is_err() {
                        break;
                    }
                    continue;
                }

                let channel = cfg.channel.clone().unwrap();
                println!("[YouTube] connecting: {channel}");

                tokio::select! {
                    _ = run_chat(tx.clone(), channel) => {
                        println!("[YouTube] disconnected, retry in 5s");
                        tokio::time::sleep(RECONNECT_DELAY).await;
                    }
                    _ = rx.changed() => {
                        println!("[YouTube] config changed, reconnecting...");
                    }
                }
            }
        });
    });
}

async fn run_chat(tx: broadcast::Sender<OverlayMessage>, input: String) {
    let mut seen_ids: HashSet<String> = HashSet::new();

    let http = match reqwest::Client::builder()
        .user_agent(BROWSER_UA)
        .timeout(Duration::from_secs(15))
        .build()
    {
        Ok(c) => c,
        Err(e) => {
            eprintln!("[YouTube] http client: {e}");
            return;
        }
    };

    let video_id = match resolve_video_id(&http, &input).await {
        Ok(id) => id,
        Err(e) => {
            eprintln!("[YouTube] resolve error: {e}");
            return;
        }
    };

    println!("[YouTube] chat for video: {video_id}");

    let (api_key, client_version, mut continuation, initial_actions) =
        match fetch_live_chat_initial(&http, &video_id).await {
            Ok(s) => s,
            Err(e) => {
                eprintln!("[YouTube] initial fetch error: {e}");
                return;
            }
        };

    println!("[YouTube] initial continuation obtained");

    let tail_start = initial_actions
        .len()
        .saturating_sub(INITIAL_SNAPSHOT_LIMIT);
    for msg in parse_actions(&initial_actions[tail_start..], &mut seen_ids) {
        let _ = tx.send(OverlayMessage::Chat(msg));
    }

    loop {
        let (next_cont, actions, timeout_ms) =
            match post_get_live_chat(&http, &api_key, &client_version, &continuation).await {
                Ok(r) => r,
                Err(e) => {
                    eprintln!("[YouTube] poll error: {e}");
                    return;
                }
            };

        for msg in parse_actions(&actions, &mut seen_ids) {
            let _ = tx.send(OverlayMessage::Chat(msg));
        }

        match next_cont {
            Some(c) if !c.is_empty() => continuation = c,
            _ => {
                println!("[YouTube] stream ended (no continuation)");
                return;
            }
        }

        tokio::time::sleep(Duration::from_millis(timeout_ms)).await;
    }
}

// --- Input resolver (no brainrot) ---

async fn resolve_video_id(http: &reqwest::Client, input: &str) -> Result<String, String> {
    let input = input.trim();

    // Direct video ID
    if input.len() == VIDEO_ID_LEN && input.is_ascii() {
        return Ok(input.to_string());
    }

    // Handle: @username
    if input.starts_with('@') {
        return resolve_live_from_url(http, &format!("https://www.youtube.com/{input}/live"))
            .await;
    }

    // Channel ID: UC...
    if input.starts_with("UC") && input.len() == 24 {
        return resolve_live_from_url(
            http,
            &format!("https://www.youtube.com/channel/{input}/live"),
        )
        .await;
    }

    // URL
    if input.contains("youtube.com") || input.contains("youtu.be") {
        if let Some(id) = extract_video_id_from_url(input) {
            return Ok(id);
        }
        if let Some(pos) = input.find("/@") {
            let rest = &input[pos..];
            if let Some(end) = rest.find(|c| c == '/' || c == '?' || c == '&' || c == '#') {
                let handle = &rest[..end];
                return resolve_live_from_url(
                    http,
                    &format!("https://www.youtube.com{handle}/live"),
                )
                .await;
            }
        }
        if let Some(pos) = input.find("/channel/") {
            let rest = &input[pos + "/channel/".len()..];
            if let Some(end) = rest.find(|c| c == '/' || c == '?' || c == '&' || c == '#') {
                let channel_id = &rest[..end];
                if channel_id.starts_with("UC") && channel_id.len() == 24 {
                    return resolve_live_from_url(
                        http,
                        &format!("https://www.youtube.com/channel/{channel_id}/live"),
                    )
                    .await;
                }
            }
        }
    }

    Err(format!(
        "Invalid input (expected video ID, @handle, UC... channel ID, or youtube.com URL): {input}"
    ))
}

/// Fetch `/live` page for a channel/handle.
///
/// Two paths:
/// 1. Server responds with 302 -> final URL contains `watch?v=...` -> extract
///    video ID from URL. (Old behaviour, still works sometimes.)
/// 2. Server responds with 200 (no redirect) -> parse HTML:
///    `<meta itemprop="videoId">`, `ytInitialPlayerResponse.videoDetails.videoId`,
///    or any `"videoId":"..."` with valid 11-char format.
async fn resolve_live_from_url(
    http: &reqwest::Client,
    url: &str,
) -> Result<String, String> {
    let resp = http
        .get(url)
        .header("Accept-Language", "en-US,en;q=0.9")
        .send()
        .await
        .map_err(|e| format!("GET {url}: {e}"))?;

    let final_url = resp.url().to_string();
    if let Some(id) = extract_video_id_from_url(&final_url) {
        return Ok(id);
    }

    // No redirect — read the HTML and look for the video ID inside.
    let html = resp
        .text()
        .await
        .map_err(|e| format!("read body: {e}"))?;

    if let Some(id) = extract_video_id_from_html(&html) {
        return Ok(id);
    }

    Err(format!(
        "No active live stream (final url: {final_url}, html_len={})",
        html.len()
    ))
}

fn extract_video_id_from_url(url: &str) -> Option<String> {
    // ...?v=VIDEO_ID
    if let Some(pos) = url.find("v=") {
        let rest = &url[pos + 2..];
        let end = rest
            .find(|c| c == '&' || c == '#' || c == '/')
            .unwrap_or(rest.len());
        let id = &rest[..end];
        if id.len() == VIDEO_ID_LEN && id.is_ascii() {
            return Some(id.to_string());
        }
    }
    // /live/VIDEO_ID
    if let Some(pos) = url.find("/live/") {
        let rest = &url[pos + 6..];
        let end = rest
            .find(|c| c == '?' || c == '#' || c == '/')
            .unwrap_or(rest.len());
        let id = &rest[..end];
        if id.len() == VIDEO_ID_LEN && id.is_ascii() {
            return Some(id.to_string());
        }
    }
    // youtu.be/VIDEO_ID
    if let Some(pos) = url.find("youtu.be/") {
        let rest = &url[pos + 9..];
        let end = rest
            .find(|c| c == '?' || c == '#' || c == '/')
            .unwrap_or(rest.len());
        let id = &rest[..end];
        if id.len() == VIDEO_ID_LEN && id.is_ascii() {
            return Some(id.to_string());
        }
    }
    None
}

/// Extract a valid 11-char video ID from YouTube HTML.
/// Tries several places, in order of reliability.
fn extract_video_id_from_html(html: &str) -> Option<String> {
    // 1. `<meta itemprop="videoId" content="XXXXXXXXXXX">`
    if let Some(id) = extract_from_meta(html, "videoId") {
        return Some(id);
    }

    // 2. `"videoDetails":{"videoId":"XXXXXXXXXXX",...`
    if let Some(id) = extract_after_marker(html, "\"videoDetails\":{\"videoId\":\"") {
        return Some(id);
    }

    // 3. `<link rel="canonical" href="https://www.youtube.com/watch?v=XXX">`
    if let Some(id) = extract_canonical_video_id(html) {
        return Some(id);
    }

    // 4. Fallback: first `"videoId":"XXXXXXXXXXX"` in HTML.
    if let Some(id) = extract_after_marker(html, "\"videoId\":\"") {
        return Some(id);
    }

    None
}

fn extract_from_meta(html: &str, itemprop: &str) -> Option<String> {
    let marker = format!("itemprop=\"{itemprop}\"");
    let pos = html.find(&marker)?;
    let window = &html[pos..html.len().min(pos + 250)];
    let content_marker = "content=\"";
    let cp = window.find(content_marker)?;
    let after = &window[cp + content_marker.len()..];
    let end = after.find('"')?;
    let id = &after[..end];
    if id.len() == VIDEO_ID_LEN && id.is_ascii() {
        Some(id.to_string())
    } else {
        None
    }
}

fn extract_canonical_video_id(html: &str) -> Option<String> {
    let marker = "rel=\"canonical\"";
    let pos = html.find(marker)?;
    let window = &html[pos..html.len().min(pos + 300)];
    let href_marker = "href=\"";
    let hp = window.find(href_marker)?;
    let after = &window[hp + href_marker.len()..];
    let end = after.find('"')?;
    let href = &after[..end];
    extract_video_id_from_url(href)
}

fn extract_after_marker(html: &str, marker: &str) -> Option<String> {
    let pos = html.find(marker)?;
    let after = &html[pos + marker.len()..];
    let end = after.find('"')?;
    let id = &after[..end];
    if id.len() == VIDEO_ID_LEN && id.is_ascii() {
        Some(id.to_string())
    } else {
        None
    }
}

// --- InnerTube ---

async fn fetch_live_chat_initial(
    client: &reqwest::Client,
    video_id: &str,
) -> Result<(String, String, String, Vec<Value>), String> {
    let url = format!("https://www.youtube.com/live_chat?v={video_id}&is_popout=1");
    let resp = client
        .get(&url)
        .header("Accept-Language", "en-US,en;q=0.9")
        .send()
        .await
        .map_err(|e| format!("GET live_chat: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("live_chat status: {}", resp.status()));
    }

    let html = resp
        .text()
        .await
        .map_err(|e| format!("read live_chat: {e}"))?;

    let yt_initial_data = extract_json_after(&html, "ytInitialData")
        .ok_or_else(|| "ytInitialData not found".to_string())?;

    let api_key = extract_ytcfg_value(&html, "INNERTUBE_API_KEY")
        .unwrap_or_else(|| FALLBACK_API_KEY.to_string());
    let client_version = extract_ytcfg_value(&html, "INNERTUBE_CLIENT_VERSION")
        .unwrap_or_else(|| "2.20240101.00.00".to_string());

    let renderer = yt_initial_data
        .get("contents")
        .and_then(|c| c.get("liveChatRenderer"))
        .ok_or_else(|| "liveChatRenderer not found".to_string())?;

    let continuation = find_continuation(renderer)
        .ok_or_else(|| "initial continuation not found".to_string())?;

    let actions = renderer
        .get("actions")
        .and_then(|a| a.as_array())
        .cloned()
        .unwrap_or_default();

    Ok((api_key, client_version, continuation, actions))
}

async fn post_get_live_chat(
    client: &reqwest::Client,
    api_key: &str,
    client_version: &str,
    continuation: &str,
) -> Result<(Option<String>, Vec<Value>, u64), String> {
    let url = format!(
        "https://www.youtube.com/youtubei/v1/live_chat/get_live_chat?key={api_key}&prettyPrint=false"
    );

    let body = serde_json::json!({
        "context": {
            "client": {
                "clientName": "WEB",
                "clientVersion": client_version,
                "hl": "en",
                "gl": "US"
            }
        },
        "continuation": continuation
    });

    let resp = client
        .post(&url)
        .json(&body)
        .header("Origin", "https://www.youtube.com")
        .header("Referer", "https://www.youtube.com/")
        .send()
        .await
        .map_err(|e| format!("POST get_live_chat: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("get_live_chat status: {}", resp.status()));
    }

    let json: Value = resp
        .json()
        .await
        .map_err(|e| format!("parse get_live_chat: {e}"))?;

    let lcc = json
        .get("continuationContents")
        .and_then(|c| c.get("liveChatContinuation"));
    let Some(lcc) = lcc else {
        if !SHAPE_ERROR_LOGGED.swap(true, Ordering::Relaxed) {
            eprintln!(
                "[YouTube] ERROR: API shape changed \
                 (missing continuationContents.liveChatContinuation). \
                 Update required."
            );
        }
        return Err("API shape changed".to_string());
    };

    let actions = lcc
        .get("actions")
        .and_then(|a| a.as_array())
        .cloned()
        .unwrap_or_default();

    let next_continuation = find_continuation_from_lcc(lcc);
    let timeout_ms = find_timeout_from_lcc(lcc).unwrap_or(DEFAULT_POLL_MS);

    Ok((next_continuation, actions, timeout_ms))
}

fn find_continuation(renderer: &Value) -> Option<String> {
    let conts = renderer.get("continuations")?.as_array()?;
    for c in conts {
        if let Some(s) = extract_cont_token(c) {
            return Some(s);
        }
    }
    None
}

fn find_continuation_from_lcc(lcc: &Value) -> Option<String> {
    let conts = lcc.get("continuations")?.as_array()?;
    for c in conts {
        if let Some(s) = extract_cont_token(c) {
            return Some(s);
        }
    }
    None
}

fn extract_cont_token(cont: &Value) -> Option<String> {
    for key in [
        "invalidationContinuationData",
        "reloadContinuationData",
        "timedContinuationData",
    ] {
        if let Some(s) = cont
            .get(key)
            .and_then(|d| d.get("continuation"))
            .and_then(|c| c.as_str())
        {
            return Some(s.to_string());
        }
    }
    None
}

fn find_timeout_from_lcc(lcc: &Value) -> Option<u64> {
    let conts = lcc.get("continuations")?.as_array()?;
    for c in conts {
        for key in [
            "invalidationContinuationData",
            "reloadContinuationData",
            "timedContinuationData",
        ] {
            if let Some(t) = c
                .get(key)
                .and_then(|d| d.get("timeoutMs"))
                .and_then(|t| t.as_u64())
            {
                return Some(t.max(1000));
            }
        }
    }
    None
}

// --- JSON extraction from HTML ---

fn extract_json_after(html: &str, marker: &str) -> Option<Value> {
    let pos = html.find(marker)?;
    let rest = &html[pos + marker.len()..];
    let brace_pos = rest.find('{')?;
    let start = pos + marker.len() + brace_pos;
    let json_str = extract_balanced_object(&html[start..])?;
    serde_json::from_str(&json_str).ok()
}

fn extract_balanced_object(s: &str) -> Option<String> {
    let bytes = s.as_bytes();
    if bytes.first() != Some(&b'{') {
        return None;
    }
    let mut depth = 0i32;
    let mut in_str = false;
    let mut escape = false;
    for (i, &b) in bytes.iter().enumerate() {
        if in_str {
            if escape {
                escape = false;
            } else if b == b'\\' {
                escape = true;
            } else if b == b'"' {
                in_str = false;
            }
            continue;
        }
        match b {
            b'"' => in_str = true,
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(s[..=i].to_string());
                }
            }
            _ => {}
        }
    }
    None
}

fn extract_ytcfg_value(html: &str, key: &str) -> Option<String> {
    let marker = format!("\"{key}\":\"");
    let pos = html.find(&marker)?;
    let rest = &html[pos + marker.len()..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}
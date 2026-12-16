use brainrot::youtube::{
    Chat, ChatEvent, Client, RequestExecutor, Response, Run, StreamChatMode, StreamContext,
    StreamStatus, query_channel,
};
use overlay_config::YoutubeSettings;
use overlay_core::{BadgeInfo, ChatMessage, OverlayMessage};
use tokio::sync::{broadcast, watch};

// ── HTTP executor ─────────────────────────────────────────
#[derive(Debug, Default)]
struct ReqwestExecutor(reqwest::Client);

impl RequestExecutor for ReqwestExecutor {
    type Response = ReqwestResponse;
    type Error = reqwest::Error;

    async fn make_request(
        &self,
        req: http::Request<bytes::Bytes>,
    ) -> Result<Self::Response, Self::Error> {
        let reqwest_req = req
            .try_into()
            .expect("Failed to convert http::Request to reqwest::Request");
        let resp = self.0.execute(reqwest_req).await?;
        Ok(ReqwestResponse(resp))
    }

    async fn sleep(dur: std::time::Duration) {
        tokio::time::sleep(dur).await;
    }
}

#[derive(Debug)]
struct ReqwestResponse(reqwest::Response);

impl Response for ReqwestResponse {
    type Error = reqwest::Error;

    fn status_code(&self) -> u16 {
        self.0.status().as_u16()
    }

    async fn recv_chunk(&mut self) -> Result<Option<bytes::Bytes>, Self::Error> {
        self.0.chunk().await
    }
}

// ── Channel → video ID ────────────────────────────────────
use once_cell::sync::Lazy;
use std::collections::HashMap;
use std::sync::Mutex;

// Cache: handle → UC... channel ID (or None if resolution failed)
static HANDLE_CACHE: Lazy<Mutex<HashMap<String, Option<String>>>> =
    Lazy::new(|| Mutex::new(HashMap::new()));

/// Resolves a YouTube @handle to a UC... channel ID by fetching
/// the public channel page and extracting the channel's own externalId.
async fn resolve_handle_to_channel_id(handle: &str) -> Result<String, String> {
    let clean = handle.trim().trim_start_matches('@');
    if clean.is_empty() {
        return Err("Empty handle".to_string());
    }

    if let Some(cached) = HANDLE_CACHE.lock().unwrap().get(clean).cloned() {
        return cached.ok_or_else(|| format!("Handle @{} not found", clean));
    }

    let url = format!("https://www.youtube.com/@{}", clean);
    let client = reqwest::Client::builder()
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36")
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .map_err(|e| e.to_string())?;

    let html = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Request failed: {e}"))?
        .text()
        .await
        .map_err(|e| format!("Read failed: {e}"))?;

    let channel_id = extract_channel_id_from_html(&html);

    HANDLE_CACHE
        .lock()
        .unwrap()
        .insert(clean.to_string(), channel_id.clone());

    channel_id.ok_or_else(|| format!("Could not find channel ID for @{}", clean))
}

/// Extracts the channel's own UC... ID from YouTube channel page HTML.
/// Priority: externalId > itemprop="identifier" > first channelId fallback.
fn extract_channel_id_from_html(html: &str) -> Option<String> {
    // Pattern 1: "externalId":"UC..."
    if let Some(pos) = html.find("\"externalId\":\"") {
        let rest = &html[pos + "\"externalId\":\"".len()..];
        if let Some(end) = rest.find('"') {
            let id = &rest[..end];
            if id.starts_with("UC") && id.len() == 24 {
                return Some(id.to_string());
            }
        }
    }

    // Pattern 2: itemprop="identifier" content="UC..."
    if let Some(pos) = html.find("itemprop=\"identifier\" content=\"") {
        let rest = &html[pos + "itemprop=\"identifier\" content=\"".len()..];
        if let Some(end) = rest.find('"') {
            let id = &rest[..end];
            if id.starts_with("UC") && id.len() == 24 {
                return Some(id.to_string());
            }
        }
    }

    // Fallback: first "channelId":"UC..." (may be a featured channel, but better than nothing)
    if let Some(pos) = html.find("\"channelId\":\"") {
        let rest = &html[pos + "\"channelId\":\"".len()..];
        if let Some(end) = rest.find('"') {
            let id = &rest[..end];
            if id.starts_with("UC") && id.len() == 24 {
                return Some(id.to_string());
            }
        }
    }

    None
}

/// Queries a UC... channel ID for an active live stream and returns its video ID.
async fn resolve_channel_to_video<E: RequestExecutor>(
    client: &Client<E>,
    channel_id: &str,
) -> Result<String, String> {
    println!("[YouTube] Querying channel streams: {channel_id}");
    let streams = query_channel(channel_id, client)
        .await
        .map_err(|e| format!("query_channel: {e}"))?;

    for s in streams {
        if matches!(s.status(), StreamStatus::Live) {
            println!("[YouTube] Found live: {} ({})", s.id(), s.title());
            return Ok(s.id().to_string());
        }
    }
    Err("No active live stream on this channel".to_string())
}

/// Resolves user input to an 11-char video ID.
/// - 11-char ASCII → assumed video ID
/// - @handle → resolve channel ID from HTML, then query live stream
/// - UC... (24 chars) → query live stream directly
/// - youtube.com URL → extract handle/ID and resolve
async fn resolve_video_id<E: RequestExecutor>(
    client: &Client<E>,
    input: &str,
) -> Result<String, String> {
    let input = input.trim();

    // Already a video ID
    if input.len() == 11 && input.is_ascii() {
        return Ok(input.to_string());
    }

    // Handle: @username
    if input.starts_with('@') {
        let channel_id = resolve_handle_to_channel_id(input).await?;
        return resolve_channel_to_video(client, &channel_id).await;
    }

    // Channel ID (UC + 22 chars = 24 total)
    if input.starts_with("UC") && input.len() == 24 {
        return resolve_channel_to_video(client, input).await;
    }

    // URL
    if input.contains("youtube.com") {
        // Try @handle inside URL
        if let Some(pos) = input.find("/@") {
            let rest = &input[pos..];
            if let Some(end) = rest.find(|c| c == '/' || c == '?' || c == '&' || c == '#') {
                let handle = &rest[..end];
                let channel_id = resolve_handle_to_channel_id(handle).await?;
                return resolve_channel_to_video(client, &channel_id).await;
            }
        }
        // Try /channel/UC...
        if let Some(pos) = input.find("/channel/") {
            let rest = &input[pos + "/channel/".len()..];
            if let Some(end) = rest.find(|c| c == '/' || c == '?' || c == '&' || c == '#') {
                let channel_id = &rest[..end];
                if channel_id.starts_with("UC") && channel_id.len() == 24 {
                    return resolve_channel_to_video(client, channel_id).await;
                }
            }
        }
    }

    Err(format!(
        "Invalid input (expected video ID, @handle, UC... channel ID, or youtube.com URL): {input}"
    ))
}

// ── Watcher ───────────────────────────────────────────────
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
                    println!("[YouTube] Disabled or no channel set, waiting...");
                    if rx.changed().await.is_err() {
                        break;
                    }
                    continue;
                }

                let channel = cfg.channel.clone().unwrap();
                println!("[YouTube] Connecting: {channel}");

                tokio::select! {
                    _ = run_chat(tx.clone(), channel) => {
                        eprintln!("[YouTube] Stream ended, retry in 5s");
                        tokio::time::sleep(std::time::Duration::from_secs(5)).await;
                    }
                    _ = rx.changed() => {
                        println!("[YouTube] Config changed, reconnecting...");
                    }
                }
            }
        });
    });
}

// ── Polling loop ──────────────────────────────────────────
async fn run_chat(tx: broadcast::Sender<OverlayMessage>, input: String) {
    let mut seen_ids: std::collections::HashSet<String> = std::collections::HashSet::new();

    // Resolve the input to a video ID once (may query a channel).
    let resolve_client = Client::new(ReqwestExecutor::default());
    let video_id = match resolve_video_id(&resolve_client, &input).await {
        Ok(id) => id,
        Err(e) => {
            eprintln!("[YouTube] resolve error: {e}");
            return;
        }
    };

    println!("[YouTube] Polling loop starting for: {video_id}");

    loop {
        let executor = ReqwestExecutor::default();
        let client = Client::new(executor);

        let context = match StreamContext::new(client, &video_id, StreamChatMode::Top).await {
            Ok(c) => c,
            Err(e) => {
                eprintln!("[YouTube] context error: {e}");
                tokio::time::sleep(std::time::Duration::from_secs(8)).await;
                continue;
            }
        };

        let mut chat = match Chat::new(context).await {
            Ok(c) => c,
            Err(e) => {
                eprintln!("[YouTube] chat init error: {e}");
                tokio::time::sleep(std::time::Duration::from_secs(8)).await;
                continue;
            }
        };

        // Drain the snapshot of recent messages at connection time.
        let initial: Vec<ChatEvent> = chat.initial_events().collect();
        let before = seen_ids.len();
        for event in initial {
            emit_event_dedup(event, &tx, &mut seen_ids);
        }
        let new_count = seen_ids.len() - before;

        if new_count > 0 {
            println!(
                "[YouTube] poll: +{} new (total {})",
                new_count,
                seen_ids.len()
            );
        }

        // Chat is dropped here at the end of the iteration, then recreated.
        // This works around brainrot's signaller hanging on live streams.
        tokio::time::sleep(std::time::Duration::from_secs(8)).await;
    }
}

// ── Dedup + emit ──────────────────────────────────────────
fn emit_event_dedup(
    event: ChatEvent,
    tx: &broadcast::Sender<OverlayMessage>,
    seen_ids: &mut std::collections::HashSet<String>,
) {
    let id = match &event {
        ChatEvent::Message { id, .. } => id.as_str(),
        ChatEvent::Membership { id, .. } => id.as_str(),
        ChatEvent::MembershipGift { id, .. } => id.as_str(),
    };

    if !seen_ids.insert(id.to_string()) {
        return;
    }

    handle_event(event, tx);
}

// ── Event handler ─────────────────────────────────────────
fn handle_event(event: ChatEvent, tx: &broadcast::Sender<OverlayMessage>) {
    match event {
        ChatEvent::Message {
            author,
            contents,
            superchat,
            ..
        } => {
            let text = stringify_runs(&contents);
            if text.trim().is_empty() {
                return;
            }

            let superchat_color = superchat
                .as_ref()
                .map(|s| format!("#{:06X}", s.header_background_color & 0x00FF_FFFF));

            let msg = ChatMessage {
                author: author.name.unwrap_or(author.id),
                text,
                is_superchat: superchat.is_some(),
                amount: superchat.map(|s| s.amount),
                is_member: false,
                avatar_url: pick_avatar(&author.avatars),
                badges: map_badges(&author.badges),
                superchat_color,
                author_color: None,
                platform: Some("youtube".to_string()),
            };
            let _ = tx.send(OverlayMessage::Chat(msg));
        }
        ChatEvent::Membership {
            user, contents, ..
        } => {
            let text = stringify_runs(&contents);
            if text.trim().is_empty() {
                return;
            }
            let msg = ChatMessage {
                author: user.name.unwrap_or(user.id),
                text,
                is_superchat: false,
                amount: None,
                is_member: true,
                avatar_url: pick_avatar(&user.avatars),
                badges: map_badges(&user.badges),
                superchat_color: None,
                author_color: None,
                platform: Some("youtube".to_string()),
            };
            let _ = tx.send(OverlayMessage::Chat(msg));
        }
        ChatEvent::MembershipGift {
            gifter, contents, ..
        } => {
            let text = stringify_runs(&contents);
            if text.trim().is_empty() {
                return;
            }
            let msg = ChatMessage {
                author: gifter.name.unwrap_or(gifter.id),
                text,
                is_superchat: false,
                amount: None,
                is_member: true,
                avatar_url: pick_avatar(&gifter.avatars),
                badges: map_badges(&gifter.badges),
                superchat_color: None,
                author_color: None,
                platform: Some("youtube".to_string()),
            };
            let _ = tx.send(OverlayMessage::Chat(msg));
        }
    }
}

// ── Helpers ───────────────────────────────────────────────
fn stringify_runs(runs: &[Run]) -> String {
    runs.iter()
        .map(|run| match run {
            Run::Text(s) => s.clone(),
            Run::Emoji { name, .. } => name.clone(),
        })
        .collect()
}

fn pick_avatar(avatars: &[brainrot::youtube::Image]) -> Option<String> {
    avatars
        .iter()
        .find(|img| img.size == Some((32, 32)))
        .or_else(|| avatars.first())
        .map(|img| img.url.clone())
}

fn map_badges(badges: &[brainrot::youtube::AuthorBadge]) -> Vec<BadgeInfo> {
    badges
        .iter()
        .map(|b| BadgeInfo {
            label: b.icon_type.clone().unwrap_or_else(|| "MEMBER".to_string()),
            icon_url: b.icon.first().map(|img| img.url.clone()),
        })
        .collect()
}
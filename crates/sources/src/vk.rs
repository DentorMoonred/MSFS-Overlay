use futures_util::{SinkExt, StreamExt};
use overlay_config::VkSettings;
use overlay_core::{BadgeInfo, ChatMessage, OverlayMessage};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::time::Duration;
use tokio::sync::{broadcast, watch};
use tokio_tungstenite::{
    connect_async,
    tungstenite::{client::IntoClientRequest, Message},
};

const CENTRIFUGO_WS_URL: &str = "wss://pubsub.live.vkvideo.ru/connection/websocket";
const RECONNECT_DELAY: Duration = Duration::from_secs(5);

// Spawn a dedicated OS thread with a Tokio runtime to watch VK Live chat
// and react dynamically to configuration changes.
pub fn spawn_vk_watcher(
    tx: broadcast::Sender<OverlayMessage>,
    mut rx: watch::Receiver<VkSettings>,
) {
    std::thread::spawn(move || {
        let rt = match tokio::runtime::Runtime::new() {
            Ok(r) => r,
            Err(e) => {
                eprintln!("[VK] stream error: failed to create tokio runtime: {e}");
                return;
            }
        };

        rt.block_on(async move {
            loop {
                let cfg = rx.borrow().clone();
                let channel = normalize_channel(cfg.channel.as_deref().unwrap_or(""));

                if !cfg.enabled || channel.is_empty() {
                    println!("[VK] Disabled or no channel set, waiting...");
                    if rx.changed().await.is_err() {
                        break;
                    }
                    continue;
                }

                println!("[VK] Connecting to {channel}");

                tokio::select! {
                    _ = run_chat(tx.clone(), cfg, channel) => {
                        println!("[VK] Disconnected, retry in 5s");
                        tokio::time::sleep(RECONNECT_DELAY).await;
                    }
                    _ = rx.changed() => {
                        println!("[VK] Config changed, reconnecting...");
                    }
                }
            }
        });
    });
}

// Normalize channel slug or URL into a clean lowercase identifier.
fn normalize_channel(raw: &str) -> String {
    let trimmed = raw.trim().trim_end_matches('/');
    let slug = trimmed
        .rsplit('/')
        .next()
        .unwrap_or(trimmed)
        .trim_start_matches('@');
    slug.to_lowercase()
}

// Connect to VK Live Centrifugo WebSocket and forward chat messages.
async fn run_chat(
    tx: broadcast::Sender<OverlayMessage>,
    cfg: VkSettings,
    channel: String,
) {
    let mut seen_message_ids: HashSet<u64> = HashSet::new();

    let req = match CENTRIFUGO_WS_URL.into_client_request() {
        Ok(r) => r,
        Err(e) => {
            eprintln!("[VK] stream error: invalid websocket url: {e}");
            return;
        }
    };

    let (ws_stream, _) = match connect_async(req).await {
        Ok(conn) => conn,
        Err(e) => {
            eprintln!("[VK] stream error: {e}");
            return;
        }
    };

    println!("[VK] Connected");

    let (mut write, mut read) = ws_stream.split();

    // Send initial JSON Centrifugo handshake/subscribe when manual tokens are configured.
    if let Some(tok) = cfg.connect_token.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let connect_cmd = json!({
            "id": 1,
            "connect": { "token": tok }
        });
        if let Err(e) = write.send(Message::Text(connect_cmd.to_string().into())).await {
            eprintln!("[VK] stream error: failed to send connect command: {e}");
            return;
        }
    }

    if let Some(tok) = cfg.subscribe_token.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let sub_channel = if channel.chars().all(|c| c.is_ascii_digit()) {
            format!("channel-chat:{channel}")
        } else {
            channel.clone()
        };
        let sub_cmd = json!({
            "id": 2,
            "subscribe": {
                "channel": sub_channel,
                "token": tok
            }
        });
        if let Err(e) = write.send(Message::Text(sub_cmd.to_string().into())).await {
            eprintln!("[VK] stream error: failed to send subscribe command: {e}");
            return;
        }
    }

    while let Some(frame) = read.next().await {
        match frame {
            Ok(Message::Text(text)) => {
                if text.trim() == "{}" {
                    if let Err(e) = write.send(Message::Text("{}".into())).await {
                        eprintln!("[VK] stream error: failed to send pong: {e}");
                        return;
                    }
                    continue;
                }

                for msg in extract_messages_from_bytes(text.as_bytes(), &mut seen_message_ids) {
                    let _ = tx.send(OverlayMessage::Chat(msg));
                }
            }
            Ok(Message::Binary(bin)) => {
                for msg in extract_messages_from_bytes(&bin, &mut seen_message_ids) {
                    let _ = tx.send(OverlayMessage::Chat(msg));
                }
            }
            Ok(Message::Ping(payload)) => {
                if let Err(e) = write.send(Message::Pong(payload)).await {
                    eprintln!("[VK] stream error: failed to send pong frame: {e}");
                    return;
                }
            }
            Ok(Message::Pong(_)) => {}
            Ok(Message::Close(frame)) => {
                eprintln!("[VK] stream error: closed by remote: {frame:?}");
                return;
            }
            Ok(Message::Frame(_)) => {}
            Err(e) => {
                eprintln!("[VK] stream error: {e}");
                return;
            }
        }
    }
}

#[derive(Debug, Deserialize)]
struct VkEnvelope {
    #[serde(default)]
    r#type: Option<String>,
    #[serde(default)]
    data: Option<VkChatPayload>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct VkChatPayload {
    #[serde(default)]
    id: Option<u64>,
    #[serde(default)]
    is_deleted: Option<bool>,
    #[serde(default)]
    data: Option<Vec<VkSegment>>,
    #[serde(default)]
    author: Option<VkUser>,
    #[serde(default)]
    user: Option<VkUser>,
}

#[derive(Debug, Deserialize)]
struct VkSegment {
    #[serde(default)]
    r#type: Option<String>,
    #[serde(default)]
    content: Option<String>,
    #[serde(default)]
    url: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct VkUser {
    #[serde(default)]
    display_name: Option<String>,
    #[serde(default)]
    nick: Option<String>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    avatar_url: Option<String>,
    #[serde(default)]
    is_owner: Option<bool>,
    #[serde(default)]
    is_channel_moderator: Option<bool>,
    #[serde(default)]
    is_chat_moderator: Option<bool>,
    #[serde(default)]
    badges: Option<Vec<VkBadgeOrRole>>,
    #[serde(default)]
    roles: Option<Vec<VkBadgeOrRole>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct VkBadgeOrRole {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    small_url: Option<String>,
}

// Centrifugo binary frames wrap JSON chat payloads alongside protobuf length/tag bytes.
// Scan for balanced JSON objects starting at '{' and parse matching chat envelopes.
fn extract_messages_from_bytes(buf: &[u8], seen_ids: &mut HashSet<u64>) -> Vec<ChatMessage> {
    let mut out = Vec::new();
    let mut i = 0;

    while i < buf.len() {
        if buf[i] != b'{' {
            i += 1;
            continue;
        }

        if let Some((json_str, next_idx)) = read_balanced_json_object(buf, i) {
            if let Ok(env) = serde_json::from_str::<VkEnvelope>(json_str) {
                if let Some(msg) = envelope_to_chat_message(env, seen_ids) {
                    out.push(msg);
                }
            }
            i = next_idx;
        } else {
            i += 1;
        }
    }

    out
}

fn read_balanced_json_object(buf: &[u8], start: usize) -> Option<(&str, usize)> {
    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;

    for idx in start..buf.len() {
        let b = buf[idx];

        if in_string {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_string = false;
            }
            continue;
        }

        match b {
            b'"' => in_string = true,
            b'{' => depth += 1,
            b'}' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    let slice = std::str::from_utf8(&buf[start..=idx]).ok()?;
                    return Some((slice, idx + 1));
                }
            }
            _ => {}
        }
    }

    None
}

fn envelope_to_chat_message(env: VkEnvelope, seen_ids: &mut HashSet<u64>) -> Option<ChatMessage> {
    if let Some(kind) = env.r#type.as_deref() {
        if kind != "message" {
            return None;
        }
    }

    let payload = env.data?;
    if payload.is_deleted.unwrap_or(false) {
        return None;
    }

    if let Some(msg_id) = payload.id {
        if !seen_ids.insert(msg_id) {
            return None;
        }
    }

    let text = render_segments(payload.data.as_deref().unwrap_or(&[]));
    if text.trim().is_empty() {
        return None;
    }

    let user = payload.author.or(payload.user);
    let author = user
        .as_ref()
        .and_then(|u| {
            u.display_name
                .as_deref()
                .or(u.nick.as_deref())
                .or(u.name.as_deref())
        })
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("?")
        .to_string();

    let avatar_url = user.as_ref().and_then(|u| {
        u.avatar_url
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    });

    let badges = collect_badges(user.as_ref());

    Some(ChatMessage {
        author,
        text,
        is_superchat: false,
        amount: None,
        is_member: false,
        avatar_url,
        badges,
        superchat_color: None,
        author_color: None,
        platform: Some("vk".to_string()),
    })
}

// Each VK segment `content` is typically a JSON-encoded array like `["text","unstyled",[]]`.
fn render_segments(segments: &[VkSegment]) -> String {
    let mut out = String::new();

    for seg in segments {
        let seg_type = seg.r#type.as_deref().unwrap_or("");
        let decoded_text = seg
            .content
            .as_deref()
            .and_then(decode_segment_content)
            .unwrap_or_default();

        if seg_type == "link" {
            if !decoded_text.is_empty() {
                out.push_str(&decoded_text);
            } else if let Some(url) = seg.url.as_deref() {
                out.push_str(url);
            }
        } else {
            out.push_str(&decoded_text);
        }
    }

    out
}

fn decode_segment_content(raw: &str) -> Option<String> {
    if raw.is_empty() {
        return Some(String::new());
    }

    if let Ok(Value::Array(arr)) = serde_json::from_str::<Value>(raw) {
        return arr.first().and_then(Value::as_str).map(str::to_string);
    }

    Some(raw.to_string())
}

fn collect_badges(user: Option<&VkUser>) -> Vec<BadgeInfo> {
    let mut out = Vec::new();
    let Some(u) = user else {
        return out;
    };

    if u.is_owner.unwrap_or(false) {
        out.push(BadgeInfo {
            label: "OWNER".to_string(),
            icon_url: None,
        });
    }
    if u.is_channel_moderator.unwrap_or(false) || u.is_chat_moderator.unwrap_or(false) {
        out.push(BadgeInfo {
            label: "MODERATOR".to_string(),
            icon_url: None,
        });
    }

    for list in [u.badges.as_deref(), u.roles.as_deref()]
        .into_iter()
        .flatten()
    {
        for item in list {
            let label = item
                .name
                .as_deref()
                .map(str::trim)
                .unwrap_or("")
                .to_string();
            let icon_url = item
                .small_url
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);

            if !label.is_empty() || icon_url.is_some() {
                out.push(BadgeInfo { label, icon_url });
            }
        }
    }

    out
}
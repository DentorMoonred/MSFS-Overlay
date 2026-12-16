use brainrot::twitch::{Anonymous, Chat, ChatEvent, MessageSegment, User, UserRole};
use futures_util::StreamExt;
use overlay_config::TwitchSettings;
use overlay_core::{BadgeInfo, ChatMessage, OverlayMessage};
use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use tokio::sync::{broadcast, watch};
use uuid::Uuid;

// Cache: username → direct Twitch CDN avatar URL (or None if lookup failed).
// Initialized lazily on first use.
static AVATAR_CACHE: OnceLock<Mutex<HashMap<String, Option<String>>>> = OnceLock::new();

fn avatar_cache() -> &'static Mutex<HashMap<String, Option<String>>> {
    AVATAR_CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Resolves a Twitch avatar URL by following the decapi.me redirect to the
/// final static-cdn.jtvnw.net image URL. Result is cached per username.
async fn resolve_avatar(username: &str) -> Option<String> {
    if username.is_empty() {
        return None;
    }

    // Cache hit?
    if let Some(cached) = avatar_cache().lock().unwrap().get(username).cloned() {
        return cached;
    }

    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::limited(3))
        .timeout(Duration::from_secs(5))
        .build()
        .ok()?;

    let url = format!("https://decapi.me/twitch/avatar/{}", username);
    let result = match client.get(&url).send().await {
        Ok(resp) if resp.status().is_success() => {
            let final_url = resp.url().to_string();
            // Sanity check: only accept direct Twitch CDN URLs
            if final_url.contains("static-cdn.jtvnw.net") {
                Some(final_url)
            } else {
                None
            }
        }
        _ => None,
    };

    avatar_cache()
        .lock()
        .unwrap()
        .insert(username.to_string(), result.clone());
    result
}

/// Spawns a background thread with its own Tokio runtime that watches Twitch
/// chat and reacts to config changes.
pub fn spawn_twitch_watcher(
    tx: broadcast::Sender<OverlayMessage>,
    mut rx: watch::Receiver<TwitchSettings>,
) {
    std::thread::spawn(move || {
        let rt = match tokio::runtime::Runtime::new() {
            Ok(r) => r,
            Err(e) => {
                eprintln!("[Twitch] runtime error: {e}");
                return;
            }
        };

        rt.block_on(async move {
            loop {
                let cfg = rx.borrow().clone();
                let channel = normalize_channel(cfg.channel.as_deref().unwrap_or(""));

                if !cfg.enabled || channel.is_empty() {
                    println!("[Twitch] Disabled or no channel set, waiting...");
                    if rx.changed().await.is_err() {
                        break;
                    }
                    continue;
                }

                println!("[Twitch] Connecting to #{channel}");

                tokio::select! {
                    _ = run_chat(tx.clone(), channel) => {
                        eprintln!("[Twitch] Disconnected, retry in 5s");
                        tokio::time::sleep(Duration::from_secs(5)).await;
                    }
                    _ = rx.changed() => {
                        println!("[Twitch] Config changed, reconnecting...");
                    }
                }
            }
        });
    });
}

/// Strips URL prefixes, leading '#', and whitespace; returns lowercase slug.
fn normalize_channel(raw: &str) -> String {
    let trimmed = raw.trim().trim_end_matches('/');
    let slug = trimmed
        .rsplit('/')
        .next()
        .unwrap_or(trimmed)
        .trim_start_matches('#');
    slug.to_lowercase()
}

/// Connects anonymously to the Twitch IRC chat stream and forwards events.
async fn run_chat(tx: broadcast::Sender<OverlayMessage>, channel: String) {
    let mut seen_ids: HashSet<Uuid> = HashSet::new();

    loop {
        let mut client = match Chat::new(&channel, Anonymous).await {
            Ok(c) => {
                println!("[Twitch] Connected to #{channel}");
                c
            }
            Err(e) => {
                eprintln!("[Twitch] connect error: {e}");
                tokio::time::sleep(Duration::from_secs(8)).await;
                continue;
            }
        };

        while let Some(item) = client.next().await {
            match item {
                Ok(event) => emit_event_dedup(event, &tx, &mut seen_ids).await,
                Err(e) => {
                    eprintln!("[Twitch] stream error: {e}");
                    break;
                }
            }
        }

        tokio::time::sleep(Duration::from_secs(5)).await;
    }
}

/// Filters duplicate message UUIDs before converting and broadcasting.
async fn emit_event_dedup(
    event: ChatEvent,
    tx: &broadcast::Sender<OverlayMessage>,
    seen_ids: &mut HashSet<Uuid>,
) {
    let id = match &event {
        ChatEvent::Message { id, .. } | ChatEvent::SendBits { id, .. } => *id,
        ChatEvent::MemberChunk { .. } | ChatEvent::EndOfMembers => return,
    };

    if !seen_ids.insert(id) {
        return;
    }

    handle_event(event, tx).await;
}

/// Converts supported Twitch chat events into unified OverlayMessage::Chat.
async fn handle_event(event: ChatEvent, tx: &broadcast::Sender<OverlayMessage>) {
    match event {
        ChatEvent::Message { user, contents, .. } => {
            let text = stringify_segments(&contents);
            if text.trim().is_empty() {
                return;
            }

            let avatar_url = resolve_avatar(&user.username).await;
            let msg = build_chat_message(user, text, false, None, avatar_url);
            let _ = tx.send(OverlayMessage::Chat(msg));
        }
        ChatEvent::SendBits {
            user,
            bits,
            segments,
            ..
        } => {
            let text = stringify_segments(&segments);
            let amount_str = format!("{} bits", bits.get());
            let body = if text.trim().is_empty() {
                amount_str.clone()
            } else {
                format!("{text} ({amount_str})")
            };

            let avatar_url = resolve_avatar(&user.username).await;
            let msg = build_chat_message(user, body, true, Some(amount_str), avatar_url);
            let _ = tx.send(OverlayMessage::Chat(msg));
        }
        ChatEvent::MemberChunk { .. } | ChatEvent::EndOfMembers => {}
    }
}

/// Builds a ChatMessage with badges, role flags, and superchat/bits accent.
fn build_chat_message(
    user: User,
    text: String,
    is_superchat: bool,
    amount: Option<String>,
    avatar_url: Option<String>,
) -> ChatMessage {
    let badges = map_user_badges(&user);
    let is_member = user.sub_months.is_some();

    let superchat_color = if is_superchat {
        user.display_color
            .map(|c| format!("#{:06X}", c & 0x00FF_FFFF))
            .or_else(|| Some("#9146FF".to_string()))
    } else {
        None
    };

    let author_color = user
        .display_color
        .map(|c| format!("#{:06X}", c & 0x00FF_FFFF));

    let author = if user.display_name.trim().is_empty() {
        user.username.clone()
    } else {
        user.display_name.clone()
    };

    ChatMessage {
        author,
        text,
        is_superchat,
        amount,
        is_member,
        avatar_url,
        badges,
        superchat_color,
        author_color,
        platform: Some("twitch".to_string()),
    }
}

/// Flattens message text and emote segments into a plain string.
fn stringify_segments(segments: &[MessageSegment]) -> String {
    segments.iter().map(ToString::to_string).collect()
}

/// Maps Twitch user roles into overlay badge labels.
fn map_user_badges(user: &User) -> Vec<BadgeInfo> {
    let mut out = Vec::new();

    match user.role {
        UserRole::Normal => {}
        UserRole::Broadcaster => out.push(BadgeInfo {
            label: "BROADCASTER".to_string(),
            icon_url: None,
        }),
        UserRole::Moderator => out.push(BadgeInfo {
            label: "MOD".to_string(),
            icon_url: None,
        }),
        UserRole::GlobalModerator => out.push(BadgeInfo {
            label: "GLOBAL_MOD".to_string(),
            icon_url: None,
        }),
        UserRole::TwitchAdmin => out.push(BadgeInfo {
            label: "ADMIN".to_string(),
            icon_url: None,
        }),
        UserRole::TwitchStaff => out.push(BadgeInfo {
            label: "STAFF".to_string(),
            icon_url: None,
        }),
    }

    out
}
// Twitch ChatEvent -> ChatMessage parser.

use brainrot::twitch::{ChatEvent, MessageSegment, User, UserRole};
use overlay_core::{BadgeInfo, ChatMessage, OverlayMessage};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use tokio::sync::broadcast;

static AVATAR_CACHE: OnceLock<Mutex<HashMap<String, Option<String>>>> = OnceLock::new();

fn avatar_cache() -> &'static Mutex<HashMap<String, Option<String>>> {
    AVATAR_CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

async fn resolve_avatar(username: &str) -> Option<String> {
    if username.is_empty() {
        return None;
    }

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

pub async fn handle_event(event: ChatEvent, tx: &broadcast::Sender<OverlayMessage>) {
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

fn stringify_segments(segments: &[MessageSegment]) -> String {
    segments.iter().map(ToString::to_string).collect()
}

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
//! Twitch ChatEvent -> ChatMessage parser.
//!
//! Converts brainrot's `ChatEvent` variants into `OverlayMessage::Chat`.
//! Avatar resolution is delegated to `crate::icon_resolve` so this module
//! stays pure (no direct network I/O).
//!
//! Twitch emotes are resolved from `MessageSegment::Emote { id }` into
//! inline `Smile` segments using the Twitch v2 emote CDN URL.
//!
//! Twitch IRC does not deliver badge image URLs to anonymous clients — it
//! only gives role info. We map roles to baked-in SVG icons from
//! `crate::badges` for consistency with VK and YouTube.

use crate::badges::{ICON_MODERATOR, ICON_OWNER};
use crate::icon_resolve::resolve_twitch_avatar;
use brainrot::twitch::{ChatEvent, MessageSegment, User, UserRole};
use overlay_core::{BadgeInfo, ChatMessage, OverlayMessage, TextSegment};
use tokio::sync::broadcast;

pub async fn handle_event(event: ChatEvent, tx: &broadcast::Sender<OverlayMessage>) {
    match event {
        ChatEvent::Message { user, contents, .. } => {
            let (text, segments) = render_segments(&contents);
            if text.trim().is_empty() {
                return;
            }

            let avatar_url = resolve_twitch_avatar(&user.username).await;
            let msg = build_chat_message(user, text, segments, false, None, avatar_url);
            let _ = tx.send(OverlayMessage::Chat(msg));
        }
        ChatEvent::SendBits {
            user,
            bits,
            segments,
            ..
        } => {
            let (mut text, mut segs) = render_segments(&segments);
            let amount_str = format!("{} bits", bits.get());
            if text.trim().is_empty() {
                text = amount_str.clone();
            } else {
                text.push_str(&format!(" ({amount_str})"));
                segs.push(TextSegment::Text {
                    text: format!(" ({amount_str})"),
                });
            }

            let avatar_url = resolve_twitch_avatar(&user.username).await;
            let msg = build_chat_message(user, text, segs, true, Some(amount_str), avatar_url);
            let _ = tx.send(OverlayMessage::Chat(msg));
        }
        ChatEvent::MemberChunk { .. } | ChatEvent::EndOfMembers => {}
    }
}

fn build_chat_message(
    user: User,
    text: String,
    segments: Vec<TextSegment>,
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
        segments,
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

/// Build plain text and segments from Twitch message segments.
///
/// Text -> `TextSegment::Text`. Emote -> `TextSegment::Smile` with the Twitch
/// v2 emote CDN URL (dark background, 1.0 size — inline).
fn render_segments(segments: &[MessageSegment]) -> (String, Vec<TextSegment>) {
    let mut text = String::new();
    let mut out_segments = Vec::new();
    for seg in segments {
        match seg {
            MessageSegment::Text { text: t } => {
                text.push_str(t);
                if !t.is_empty() {
                    out_segments.push(TextSegment::Text { text: t.clone() });
                }
            }
            MessageSegment::Emote { name, id } => {
                text.push_str(&format!(":{}:", name));
                out_segments.push(TextSegment::Smile {
                    url: twitch_emote_url(id),
                    name: name.clone(),
                    animated: false,
                });
            }
        }
    }
    (text, out_segments)
}

/// Build a Twitch v2 emote CDN URL.
///
/// brainrot's docs say to use `emotesv2_{id}`, but numeric legacy emote IDs
/// (e.g. Kappa = 25) must be used as-is. Heuristic:
/// - numeric ID -> use directly
/// - ID already has `emotesv2_` prefix -> use directly
/// - otherwise -> add `emotesv2_` prefix
fn twitch_emote_url(id: &str) -> String {
    let full_id = if id.chars().all(|c| c.is_ascii_digit()) {
        id.to_string()
    } else if id.starts_with("emotesv2_") {
        id.to_string()
    } else {
        format!("emotesv2_{id}")
    };
    format!("https://static-cdn.jtvnw.net/emoticons/v2/{full_id}/default/dark/1.0")
}

fn map_user_badges(user: &User) -> Vec<BadgeInfo> {
    let mut out = Vec::new();

    match user.role {
        UserRole::Normal => {}
        UserRole::Broadcaster => out.push(BadgeInfo {
            label: "BROADCASTER".to_string(),
            icon_url: Some(ICON_OWNER.to_string()),
        }),
        UserRole::Moderator => out.push(BadgeInfo {
            label: "MOD".to_string(),
            icon_url: Some(ICON_MODERATOR.to_string()),
        }),
        UserRole::GlobalModerator => out.push(BadgeInfo {
            label: "GLOBAL_MOD".to_string(),
            icon_url: Some(ICON_MODERATOR.to_string()),
        }),
        UserRole::TwitchAdmin => out.push(BadgeInfo {
            label: "ADMIN".to_string(),
            icon_url: Some(ICON_MODERATOR.to_string()),
        }),
        UserRole::TwitchStaff => out.push(BadgeInfo {
            label: "STAFF".to_string(),
            icon_url: Some(ICON_MODERATOR.to_string()),
        }),
    }

    out
}
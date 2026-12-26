//! YouTube InnerTube -> ChatMessage parser.
//!
//! Pure functions — no I/O. Parses `actions` array from `get_live_chat`
//! response into `ChatMessage` items.
//!
//! Supported renderers:
//!   * `liveChatTextMessageRenderer` — regular message
//!   * `liveChatPaidMessageRenderer` — superchat
//!
//! Everything else is silently skipped (unknown renderer types are logged
//! once per session).

use crate::badges::{ICON_MODERATOR, ICON_OWNER, ICON_SUBSCRIBER, ICON_VERIFIED};
use overlay_core::{BadgeInfo, ChatMessage, TextSegment};
use serde_json::Value;
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};

static UNKNOWN_LOGGED: AtomicBool = AtomicBool::new(false);

/// Parse an array of InnerTube `actions` into `ChatMessage`s.
/// Duplicates (by renderer `id`) are skipped via `seen_ids`.
pub fn parse_actions(actions: &[Value], seen_ids: &mut HashSet<String>) -> Vec<ChatMessage> {
    let mut out = Vec::new();
    for action in actions {
        if let Some(msg) = parse_action(action, seen_ids) {
            out.push(msg);
        }
    }
    out
}

fn parse_action(action: &Value, seen_ids: &mut HashSet<String>) -> Option<ChatMessage> {
    let item = action.get("addChatItemAction")?.get("item")?;

    if let Some(r) = item.get("liveChatTextMessageRenderer") {
        return parse_text_renderer(r, seen_ids);
    }
    if let Some(r) = item.get("liveChatPaidMessageRenderer") {
        return parse_paid_renderer(r, seen_ids);
    }

    // Unknown renderer — log once.
    if !UNKNOWN_LOGGED.swap(true, Ordering::Relaxed) {
        if let Some(obj) = item.as_object() {
            if let Some(key) = obj.keys().next() {
                eprintln!("[YouTube] unknown renderer (ignored): {key}");
            }
        }
    }
    None
}

fn parse_text_renderer(r: &Value, seen_ids: &mut HashSet<String>) -> Option<ChatMessage> {
    let id = get_renderer_id(r)?;
    if !seen_ids.insert(id) {
        return None;
    }

    let author = get_author_name(r).unwrap_or_else(|| "?".to_string());
    let avatar_url = get_author_avatar(r);
    let (text, segments) = get_message_content(r);
    if text.trim().is_empty() {
        return None;
    }
    let badges = get_author_badges(r);

    Some(ChatMessage {
        author,
        text,
        segments,
        is_superchat: false,
        amount: None,
        is_member: false,
        avatar_url,
        badges,
        superchat_color: None,
        author_color: None,
        platform: Some("youtube".to_string()),
    })
}

fn parse_paid_renderer(r: &Value, seen_ids: &mut HashSet<String>) -> Option<ChatMessage> {
    let id = get_renderer_id(r)?;
    if !seen_ids.insert(id) {
        return None;
    }

    let author = get_author_name(r).unwrap_or_else(|| "?".to_string());
    let avatar_url = get_author_avatar(r);
    let (text, segments) = get_message_content(r);
    let badges = get_author_badges(r);

    let amount = r
        .get("purchaseAmountText")
        .and_then(|p| p.get("simpleText"))
        .and_then(|s| s.as_str())
        .map(str::to_string);

    let superchat_color = r
        .get("headerBackgroundColor")
        .and_then(|c| c.as_u64())
        .map(|c| format!("#{:06X}", c & 0x00FF_FFFF));

    Some(ChatMessage {
        author,
        text,
        segments,
        is_superchat: true,
        amount,
        is_member: false,
        avatar_url,
        badges,
        superchat_color,
        author_color: None,
        platform: Some("youtube".to_string()),
    })
}

fn get_renderer_id(r: &Value) -> Option<String> {
    r.get("id").and_then(|v| v.as_str()).map(str::to_string)
}

fn get_author_name(r: &Value) -> Option<String> {
    r.get("authorName")
        .and_then(|a| a.get("simpleText"))
        .and_then(|s| s.as_str())
        .map(str::to_string)
}

fn get_author_avatar(r: &Value) -> Option<String> {
    let thumbs = r.get("authorPhoto")?.get("thumbnails")?.as_array()?;
    thumbs
        .iter()
        .rev()
        .find_map(|t| t.get("url").and_then(|u| u.as_str()))
        .map(str::to_string)
}

fn get_message_content(r: &Value) -> (String, Vec<TextSegment>) {
    let runs = r
        .get("message")
        .and_then(|m| m.get("runs"))
        .and_then(|r| r.as_array());
    let Some(runs) = runs else {
        return (String::new(), Vec::new());
    };

    let mut text = String::new();
    let mut segments = Vec::new();

    for run in runs {
        if let Some(t) = run.get("text").and_then(|v| v.as_str()) {
            text.push_str(t);
            if !t.is_empty() {
                segments.push(TextSegment::Text {
                    text: t.to_string(),
                });
            }
        } else if let Some(emoji) = run.get("emoji") {
            // InnerTube emoji run:
            //   * `emojiId` — the actual unicode char for standard emojis
            //     (e.g. "😀"), or a custom id for channel emojis.
            //   * `shortcuts` — text shortcuts like [":grinning:"].
            // Prefer `emojiId` for unicode emojis; fall back to `shortcuts`.
            // Custom channel emojis (`image.thumbnails` present) are not
            // rendered as images yet — backlog.
            let s = emoji
                .get("emojiId")
                .and_then(|v| v.as_str())
                .or_else(|| {
                    emoji
                        .get("shortcuts")
                        .and_then(|s| s.as_array())
                        .and_then(|a| a.first())
                        .and_then(|v| v.as_str())
                });
            if let Some(s) = s {
                text.push_str(s);
                segments.push(TextSegment::Text {
                    text: s.to_string(),
                });
            }
        }
    }

    (text, segments)
}

fn get_author_badges(r: &Value) -> Vec<BadgeInfo> {
    let Some(badges) = r.get("authorBadges").and_then(|b| b.as_array()) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for b in badges {
        let Some(rend) = b.get("liveChatAuthorBadgeRenderer") else {
            continue;
        };

        // Custom thumbnail (member badges etc.)
        let icon_from_thumb = rend
            .get("customThumbnail")
            .and_then(|t| t.get("thumbnails"))
            .and_then(|t| t.as_array())
            .and_then(|a| a.last())
            .and_then(|t| t.get("url"))
            .and_then(|u| u.as_str())
            .map(str::to_string);

        let icon_type = rend
            .get("icon")
            .and_then(|i| i.get("iconType"))
            .and_then(|s| s.as_str());

        let tooltip = rend.get("tooltip").and_then(|s| s.as_str()).unwrap_or("");

        let (label, fallback_icon) = match icon_type {
            Some("OWNER") => ("OWNER", Some(ICON_OWNER)),
            Some("MODERATOR") => ("MODERATOR", Some(ICON_MODERATOR)),
            Some("VERIFIED") => ("VERIFIED", Some(ICON_VERIFIED)),
            Some("MEMBER") => ("MEMBER", Some(ICON_SUBSCRIBER)),
            _ => (tooltip, None),
        };

        let icon_url = icon_from_thumb.or_else(|| fallback_icon.map(|s| s.to_string()));
        if !label.is_empty() || icon_url.is_some() {
            out.push(BadgeInfo {
                label: label.to_string(),
                icon_url,
            });
        }
    }
    out
}
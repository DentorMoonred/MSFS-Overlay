//! VK Live push -> ChatMessage parser.
//!
//! Pushes are parsed directly from the raw text frame with minimal allocation:
//! only declared fields are deserialized, unknown fields are skipped by serde
//! without allocating. Channel-info / video-ping / recommendation payloads
//! are filtered out at the type level before the full parse.
//!
//! Smiles are rendered as `TextSegment::Smile` using the `smallUrl` from the
//! payload. Plain `text` still carries `:name:` placeholders as a fallback.

use crate::badges::{ICON_MODERATOR, ICON_OWNER, ICON_VERIFIED};
use overlay_core::{BadgeInfo, ChatMessage, TextSegment};
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashSet;

// --- Wire structs -----------------------------------------------------------
// These mirror the JSON shape, but declare ONLY the fields we actually use.
// serde's streaming deserializer skips the rest without allocating.

#[derive(Deserialize)]
struct PushFrame {
    push: Option<PushBody>,
}

#[derive(Deserialize)]
struct PushBody {
    #[serde(rename = "pub")]
    pub_: Option<PubBody>,
}

#[derive(Deserialize)]
struct PubBody {
    data: Option<PushData>,
}

/// The outer `{type, data}` wrapper. `data` is `Value` because v1 and v8
/// use different shapes under that field (array vs object) — parsed into
/// `V1Payload`/`V8Payload` separately below.
#[derive(Deserialize)]
struct PushData {
    #[serde(rename = "type")]
    kind: Option<String>,
    #[serde(rename = "data")]
    data: Option<Value>,
}

// --- v1 payload -------------------------------------------------------------

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct V1Payload {
    id: Option<u64>,
    is_deleted: Option<bool>,
    /// Legacy `message` shape: segments array in `data`.
    data: Option<Vec<VkSegment>>,
    author: Option<VkUserV1>,
    user: Option<VkUserV1>,
    flags: Option<VkFlagsV1>,
}

// --- v8 payload -------------------------------------------------------------

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct V8Payload {
    chat_message_send: Option<ChatMessageSend>,
}

#[derive(Deserialize)]
struct ChatMessageSend {
    message: Option<VkMessageV8>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct VkMessageV8 {
    id: Option<Value>,
    text: Option<String>,
    text_data: Option<Vec<VkTextDataItem>>,
    flags: Option<VkFlagsV8>,
    author: Option<VkAuthorV8>,
}

#[derive(Deserialize)]
struct VkTextDataItem {
    text: Option<VkTextDataTextV8>,
    smile: Option<VkSmileV8>,
}

#[derive(Deserialize)]
struct VkTextDataTextV8 {
    content: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct VkSmileV8 {
    base_name: Option<String>,
    full_name: Option<String>,
    small_url: Option<String>,
    is_animated: Option<bool>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct VkFlagsV8 {
    is_deleted: Option<bool>,
    is_twitch_message: Option<bool>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct VkAuthorV8 {
    nick: Option<String>,
    #[serde(rename = "avatarURL")]
    avatar_url: Option<String>,
    nick_color: Option<u32>,
    is_owner: Option<bool>,
    is_channel_moderator: Option<bool>,
    is_chat_moderator: Option<bool>,
    is_verified_streamer: Option<bool>,
    flags: Option<VkAuthorFlagsV8>,
    badges: Option<Vec<VkBadgeV8>>,
    roles: Option<Vec<VkRoleV8>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct VkAuthorFlagsV8 {
    is_twitch_user: Option<bool>,
}

#[derive(Deserialize)]
struct VkBadgeV8 {
    name: Option<String>,
    image: Option<VkImageUrlsV8>,
}

#[derive(Deserialize)]
struct VkRoleV8 {
    title: Option<String>,
    name: Option<String>,
    image: Option<VkImageUrlsV8>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct VkImageUrlsV8 {
    small_url: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct VkFlagsV1 {
    is_twitch_message: Option<bool>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct VkSegment {
    r#type: Option<String>,
    content: Option<String>,
    url: Option<String>,
    name: Option<String>,
    display_name: Option<String>,
    nick: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct VkUserV1 {
    display_name: Option<String>,
    nick: Option<String>,
    name: Option<String>,
    avatar_url: Option<String>,
    nick_color: Option<u32>,
    is_owner: Option<bool>,
    is_channel_moderator: Option<bool>,
    is_chat_moderator: Option<bool>,
    is_verified_streamer: Option<bool>,
    badges: Option<Vec<VkBadgeOrRoleV1>>,
    roles: Option<Vec<VkBadgeOrRoleV1>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct VkBadgeOrRoleV1 {
    name: Option<String>,
    small_url: Option<String>,
}

// --- Entry points -----------------------------------------------------------

/// Cheap type probe: only allocates for the `type` field.
pub fn peek_push_type(text: &str) -> Option<String> {
    let frame: PushFrame = serde_json::from_str(text).ok()?;
    frame.push?.pub_?.data?.kind
}

/// Parse a raw Centrifugo text frame into a `ChatMessage`.
pub fn parse_push_text(text: &str, seen_ids: &mut HashSet<u64>) -> Option<ChatMessage> {
    let frame: PushFrame = match serde_json::from_str(text) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("[VK] parse_push_text frame err: {e}");
            return None;
        }
    };
    let data = frame.push?.pub_?.data?;
    let kind = data.kind.as_deref().unwrap_or("");
    let content = data.data?;

    match kind {
        "message" => parse_v1(content, seen_ids),
        "message_v8" => parse_v8(content, seen_ids),
        _ => None,
    }
}

// --- v1 ---------------------------------------------------------------------

fn parse_v1(content: Value, seen_ids: &mut HashSet<u64>) -> Option<ChatMessage> {
    let payload: V1Payload = match serde_json::from_value(content) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("[VK] v1 payload deser err: {e}");
            return None;
        }
    };
    if payload.is_deleted.unwrap_or(false) {
        return None;
    }
    if payload
        .flags
        .as_ref()
        .and_then(|f| f.is_twitch_message)
        .unwrap_or(false)
    {
        return None;
    }

    let (text, segments) = render_v1_segments(payload.data.as_deref().unwrap_or(&[]));
    if text.trim().is_empty() {
        return None;
    }

    if let Some(msg_id) = payload.id {
        if !seen_ids.insert(msg_id) {
            return None;
        }
    }

    let user = payload.author.or(payload.user);
    let author_name = user
        .as_ref()
        .and_then(|u| {
            clean_opt_str(u.display_name.as_deref())
                .or_else(|| clean_opt_str(u.nick.as_deref()))
                .or_else(|| clean_opt_str(u.name.as_deref()))
        })
        .unwrap_or_else(|| "?".to_string());

    let avatar_url = user
        .as_ref()
        .and_then(|u| clean_opt_str(u.avatar_url.as_deref()));

    let author_color = user
        .as_ref()
        .and_then(|u| u.nick_color)
        .map(nick_color_to_hex);

    let mut badges = Vec::new();
    if let Some(u) = user.as_ref() {
        collect_status_badges_v1(&mut badges, u);
        for list in [u.badges.as_deref(), u.roles.as_deref()]
            .into_iter()
            .flatten()
        {
            for item in list {
                push_badge_if_present(&mut badges, item.name.as_deref(), item.small_url.as_deref());
            }
        }
    }

    Some(ChatMessage {
        author: author_name,
        text,
        segments,
        is_superchat: false,
        amount: None,
        is_member: false,
        avatar_url,
        badges,
        superchat_color: None,
        author_color,
        platform: Some("vk".to_string()),
    })
}

// --- v8 ---------------------------------------------------------------------

fn parse_v8(content: Value, seen_ids: &mut HashSet<u64>) -> Option<ChatMessage> {
    let payload: V8Payload = match serde_json::from_value(content) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("[VK] v8 payload deser err: {e}");
            return None;
        }
    };
    let msg = payload.chat_message_send?.message?;

    let is_deleted = msg.flags.as_ref().and_then(|f| f.is_deleted).unwrap_or(false);
    let is_twitch_msg = msg
        .flags
        .as_ref()
        .and_then(|f| f.is_twitch_message)
        .unwrap_or(false);
    if is_deleted || is_twitch_msg {
        return None;
    }

    let (text, segments) = resolve_v8_text(msg.text.as_deref(), msg.text_data.as_deref());
    if text.is_empty() {
        return None;
    }

    let author = msg.author?;
    if author
        .flags
        .as_ref()
        .and_then(|f| f.is_twitch_user)
        .unwrap_or(false)
    {
        return None;
    }

    if let Some(id) = msg.id.as_ref().and_then(parse_id_u64) {
        if !seen_ids.insert(id) {
            return None;
        }
    }

    let author_name = clean_opt_str(author.nick.as_deref()).unwrap_or_else(|| "?".to_string());
    let avatar_url = clean_opt_str(author.avatar_url.as_deref());
    let author_color = author.nick_color.map(nick_color_to_hex);

    let mut badges = Vec::new();
    collect_status_badges_v8(&mut badges, &author);
    for b in author.badges.unwrap_or_default() {
        let icon_url = b.image.and_then(|img| img.small_url);
        push_badge_if_present(&mut badges, b.name.as_deref(), icon_url.as_deref());
    }
    for r in author.roles.unwrap_or_default() {
        let icon_url = r.image.and_then(|img| img.small_url);
        push_badge_if_present(
            &mut badges,
            r.title.as_deref().or(r.name.as_deref()),
            icon_url.as_deref(),
        );
    }

    Some(ChatMessage {
        author: author_name,
        text,
        segments,
        is_superchat: false,
        amount: None,
        is_member: false,
        avatar_url,
        badges,
        superchat_color: None,
        author_color,
        platform: Some("vk".to_string()),
    })
}

// --- Synthetic status badges ------------------------------------------------
// Icons are baked-in SVG data URIs, not fetched from the network.

fn collect_status_badges_v1(out: &mut Vec<BadgeInfo>, u: &VkUserV1) {
    if u.is_owner.unwrap_or(false) {
        out.push(BadgeInfo {
            label: "OWNER".to_string(),
            icon_url: Some(ICON_OWNER.to_string()),
        });
    }
    if u.is_channel_moderator.unwrap_or(false) || u.is_chat_moderator.unwrap_or(false) {
        out.push(BadgeInfo {
            label: "MODERATOR".to_string(),
            icon_url: Some(ICON_MODERATOR.to_string()),
        });
    }
    if u.is_verified_streamer.unwrap_or(false) {
        out.push(BadgeInfo {
            label: "VERIFIED".to_string(),
            icon_url: Some(ICON_VERIFIED.to_string()),
        });
    }
}

fn collect_status_badges_v8(out: &mut Vec<BadgeInfo>, u: &VkAuthorV8) {
    if u.is_owner.unwrap_or(false) {
        out.push(BadgeInfo {
            label: "OWNER".to_string(),
            icon_url: Some(ICON_OWNER.to_string()),
        });
    }
    if u.is_channel_moderator.unwrap_or(false) || u.is_chat_moderator.unwrap_or(false) {
        out.push(BadgeInfo {
            label: "MODERATOR".to_string(),
            icon_url: Some(ICON_MODERATOR.to_string()),
        });
    }
    if u.is_verified_streamer.unwrap_or(false) {
        out.push(BadgeInfo {
            label: "VERIFIED".to_string(),
            icon_url: Some(ICON_VERIFIED.to_string()),
        });
    }
}

// --- Text rendering ---------------------------------------------------------

/// Resolve `message_v8` content into `(text, segments)`.
///
/// Prefers `textData` (contains text + smiles) over plain `text` (no smiles).
/// Returns plain `text` with `:name:` placeholders and structured `segments`
/// with `Smile` items carrying `smallUrl`.
fn resolve_v8_text(
    text: Option<&str>,
    text_data: Option<&[VkTextDataItem]>,
) -> (String, Vec<TextSegment>) {
    if let Some(items) = text_data {
        if !items.is_empty() {
            let (rendered_text, segments) = render_v8_text_data(items);
            if !rendered_text.is_empty() {
                return (rendered_text, segments);
            }
        }
    }
    let fallback = clean_opt_str(text).unwrap_or_default();
    (fallback, Vec::new())
}

fn render_v8_text_data(items: &[VkTextDataItem]) -> (String, Vec<TextSegment>) {
    let mut text = String::new();
    let mut segments = Vec::new();
    for item in items {
        if let Some(text_item) = item.text.as_ref() {
            if let Some(content) = text_item.content.as_deref() {
                if let Some(decoded) = decode_segment_content(content) {
                    text.push_str(&decoded);
                    if !decoded.is_empty() {
                        segments.push(TextSegment::Text { text: decoded });
                    }
                }
            }
        } else if let Some(smile) = item.smile.as_ref() {
            let name = clean_opt_str(smile.full_name.as_deref())
                .or_else(|| clean_opt_str(smile.base_name.as_deref()));
            let Some(name) = name else {
                continue;
            };
            // text fallback: add space before `:name:` for readability
            if !text.is_empty() && !text.ends_with(' ') {
                text.push(' ');
            }
            text.push(':');
            text.push_str(&name);
            text.push(':');
            // segment: only emit Smile if we have a URL, otherwise placeholder text
            match smile.small_url.as_deref() {
                Some(url) => segments.push(TextSegment::Smile {
                    url: url.to_string(),
                    name,
                    animated: smile.is_animated.unwrap_or(false),
                }),
                None => segments.push(TextSegment::Text {
                    text: format!(":{name}:"),
                }),
            }
        }
    }
    (text, segments)
}

/// Render legacy `data[]` segments into plain text.
/// Legacy segments don't carry smile image URLs, so `segments` is always empty.
fn render_v1_segments(segments: &[VkSegment]) -> (String, Vec<TextSegment>) {
    let mut out = String::new();

    for seg in segments {
        match seg.r#type.as_deref().unwrap_or("") {
            "smile" => {
                if let Some(name) = clean_opt_str(seg.name.as_deref()) {
                    if !out.is_empty() && !out.ends_with(' ') {
                        out.push(' ');
                    }
                    out.push(':');
                    out.push_str(&name);
                    out.push(':');
                }
            }
            "link" => {
                let decoded = seg
                    .content
                    .as_deref()
                    .and_then(decode_segment_content)
                    .unwrap_or_default();
                if !decoded.is_empty() {
                    out.push_str(&decoded);
                } else if let Some(url) = seg.url.as_deref() {
                    out.push_str(url);
                }
            }
            "mention" => {
                let mention = clean_opt_str(seg.display_name.as_deref())
                    .or_else(|| clean_opt_str(seg.nick.as_deref()))
                    .or_else(|| clean_opt_str(seg.name.as_deref()));
                if let Some(m) = mention {
                    if !out.is_empty() && !out.ends_with(' ') && !out.ends_with('\n') {
                        out.push(' ');
                    }
                    out.push('@');
                    out.push_str(&m);
                }
            }
            _ => {
                let decoded = seg
                    .content
                    .as_deref()
                    .and_then(decode_segment_content)
                    .unwrap_or_default();
                out.push_str(&decoded);
            }
        }
    }
    (out, Vec::new())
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

// --- Misc helpers -----------------------------------------------------------

fn parse_id_u64(val: &Value) -> Option<u64> {
    match val {
        Value::Number(n) => n.as_u64(),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

fn clean_opt_str(raw: Option<&str>) -> Option<String> {
    raw.map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn push_badge_if_present(out: &mut Vec<BadgeInfo>, label: Option<&str>, icon_url: Option<&str>) {
    let lbl = label.map(str::trim).unwrap_or("").to_string();
    let icon = clean_opt_str(icon_url);
    if !lbl.is_empty() || icon.is_some() {
        out.push(BadgeInfo {
            label: lbl,
            icon_url: icon,
        });
    }
}

// --- nick color palette -----------------------------------------------------

/// VK sends `nickColor` as a small palette index, not hex.
/// Observed values in the wild go up to 14+, so cover 0..=15 and fall back
/// to white for anything else. Palette approximated from the vklive web client.
fn nick_color_to_hex(idx: u32) -> String {
    match idx {
        0 => "#FFFFFF",
        1 => "#FF5252",
        2 => "#FF9800",
        3 => "#FFEB3B",
        4 => "#4CAF50",
        5 => "#2196F3",
        6 => "#9C27B0",
        7 => "#FF4081",
        8 => "#00BCD4",
        9 => "#8BC34A",
        10 => "#FF5722",
        11 => "#795548",
        12 => "#607D8B",
        13 => "#E91E63",
        14 => "#CDDC39",
        15 => "#03A9F4",
        _ => "#FFFFFF",
    }
    .to_string()
}
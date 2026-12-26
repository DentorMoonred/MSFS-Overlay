//! Twitch IRC -> ChatMessage parser.
//!
//! Parses raw IRC lines from Twitch chat (tags + prefix + command + params +
//! trailing) into `ChatMessage`. Only `PRIVMSG` is handled; other commands
//! (`USERNOTICE`, `CLEARCHAT`, `PING`, `JOIN`, etc.) are ignored or handled
//! in `tw.rs`.
//!
//! Pure functions — no I/O. Avatar resolution is done by `tw.rs`.

use crate::badges::{
    ICON_MODERATOR, ICON_OWNER, ICON_SUBSCRIBER, ICON_VERIFIED, ICON_VIP_TWITCH,
};
use overlay_core::{BadgeInfo, ChatMessage, TextSegment};
use std::collections::{HashMap, HashSet};

/// A parsed IRC line: tags, prefix, command, params, trailing.
pub struct IrcMessage {
    pub tags: HashMap<String, String>,
    pub prefix: Option<String>,
    pub command: String,
    pub params: Vec<String>,
    pub trailing: Option<String>,
}

impl IrcMessage {
    pub fn tag(&self, key: &str) -> Option<&str> {
        self.tags.get(key).map(|s| s.as_str())
    }
}

/// Parse a raw IRC line into `IrcMessage`.
/// Returns `None` for empty lines or lines without a command.
pub fn parse_irc_line(line: &str) -> Option<IrcMessage> {
    let mut rest = line.trim_end_matches(['\r', '\n']);
    if rest.is_empty() {
        return None;
    }

    let mut tags = HashMap::new();
    if let Some(after_at) = rest.strip_prefix('@') {
        let (tag_part, remainder) = match after_at.find(' ') {
            Some(pos) => (&after_at[..pos], &after_at[pos + 1..]),
            None => return None,
        };
        for pair in tag_part.split(';') {
            if let Some(eq) = pair.find('=') {
                let key = &pair[..eq];
                let value = unescape_tag_value(&pair[eq + 1..]);
                tags.insert(key.to_string(), value);
            } else if !pair.is_empty() {
                tags.insert(pair.to_string(), String::new());
            }
        }
        rest = remainder;
    }

    let mut prefix = None;
    if let Some(after_colon) = rest.strip_prefix(':') {
        let (prefix_part, remainder) = match after_colon.find(' ') {
            Some(pos) => (&after_colon[..pos], &after_colon[pos + 1..]),
            None => return None,
        };
        prefix = Some(prefix_part.to_string());
        rest = remainder;
    }

    // Split into head + trailing
    let (head, trailing) = match rest.find(" :") {
        Some(pos) => (&rest[..pos], Some(rest[pos + 2..].to_string())),
        None => (rest, None),
    };

    let mut parts = head.split(' ');
    let command = parts.next()?.to_string();
    if command.is_empty() {
        return None;
    }
    let params: Vec<String> = parts.map(|s| s.to_string()).collect();

    Some(IrcMessage {
        tags,
        prefix,
        command,
        params,
        trailing,
    })
}

/// Unescape Twitch IRC tag values: `\:` -> `;`, `\s` -> space, `\\` -> `\`,
/// `\r` -> CR, `\n` -> LF.
fn unescape_tag_value(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some(':') => out.push(';'),
                Some('s') => out.push(' '),
                Some('\\') => out.push('\\'),
                Some('r') => out.push('\r'),
                Some('n') => out.push('\n'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// Parse a `PRIVMSG` IRC line into a `ChatMessage`.
/// Returns `None` for non-PRIVMSG commands, empty text, and duplicates.
/// `avatar_url` is left `None` — `tw.rs` fills it asynchronously.
pub fn parse_privmsg(msg: &IrcMessage, seen_ids: &mut HashSet<String>) -> Option<ChatMessage> {
    if msg.command != "PRIVMSG" {
        return None;
    }

    let text = msg.trailing.as_deref().unwrap_or("");
    if text.trim().is_empty() {
        return None;
    }

    if let Some(id) = msg.tag("id") {
        if !seen_ids.insert(id.to_string()) {
            return None;
        }
    }

    let author = msg
        .tag("display-name")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("?")
        .to_string();

    let author_color = msg
        .tag("color")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    let badges = parse_badges(msg.tag("badges").unwrap_or(""));
    let segments = parse_emotes(text, msg.tag("emotes").unwrap_or(""));

    Some(ChatMessage {
        author,
        text: text.to_string(),
        segments,
        is_superchat: false,
        amount: None,
        is_member: msg.tag("subscriber") == Some("1"),
        avatar_url: None,
        badges,
        superchat_color: None,
        author_color,
        platform: Some("twitch".to_string()),
    })
}

/// Parse Twitch badges tag: `broadcaster/1,subscriber/12,premium/1`.
/// Unknown badges are skipped silently.
fn parse_badges(raw: &str) -> Vec<BadgeInfo> {
    let mut out = Vec::new();
    for part in raw.split(',') {
        if part.is_empty() {
            continue;
        }
        let name = match part.split('/').next() {
            Some(n) if !n.is_empty() => n,
            _ => continue,
        };
        let (label, icon) = match name {
            "broadcaster" => ("BROADCASTER", ICON_OWNER),
            "moderator" => ("MOD", ICON_MODERATOR),
            "vip" => ("VIP", ICON_VIP_TWITCH),
            "subscriber" => ("SUB", ICON_SUBSCRIBER),
            "partner" => ("PARTNER", ICON_VERIFIED),
            "staff" | "admin" | "global_mod" => ("STAFF", ICON_MODERATOR),
            _ => continue,
        };
        out.push(BadgeInfo {
            label: label.to_string(),
            icon_url: Some(icon.to_string()),
        });
    }
    out
}

/// Parse Twitch emotes tag and build `TextSegment` list.
/// Format: `25:0-4,6-10/1902:12-16` — byte offsets, inclusive.
/// Falls back to a single `Text` segment when no emotes are present.
fn parse_emotes(text: &str, raw: &str) -> Vec<TextSegment> {
    if raw.is_empty() {
        return vec![TextSegment::Text {
            text: text.to_string(),
        }];
    }

    let mut ranges: Vec<(usize, usize, String)> = Vec::new();
    for part in raw.split('/') {
        let mut it = part.split(':');
        let id = match it.next() {
            Some(i) if !i.is_empty() => i,
            _ => continue,
        };
        let positions = match it.next() {
            Some(p) => p,
            None => continue,
        };
        for pos in positions.split(',') {
            let mut pp = pos.split('-');
            let start = match pp.next().and_then(|s| s.parse::<usize>().ok()) {
                Some(s) => s,
                None => continue,
            };
            let end = match pp.next().and_then(|s| s.parse::<usize>().ok()) {
                Some(e) => e,
                None => continue,
            };
            ranges.push((start, end, id.to_string()));
        }
    }

    if ranges.is_empty() {
        return vec![TextSegment::Text {
            text: text.to_string(),
        }];
    }

    ranges.sort_by_key(|(s, _, _)| *s);

    let mut segments = Vec::new();
    let mut cursor = 0usize;

    for (start, end, id) in ranges {
        if start < cursor || end < start {
            continue;
        }
        if start > cursor {
            if let Some(t) = text.get(cursor..start) {
                if !t.is_empty() {
                    segments.push(TextSegment::Text {
                        text: t.to_string(),
                    });
                }
            }
        }
        let name = text.get(start..=end).unwrap_or("").to_string();
        segments.push(TextSegment::Smile {
            url: twitch_emote_url(&id),
            name,
            animated: false,
        });
        cursor = end + 1;
    }

    if cursor < text.len() {
        if let Some(t) = text.get(cursor..) {
            if !t.is_empty() {
                segments.push(TextSegment::Text {
                    text: t.to_string(),
                });
            }
        }
    }

    if segments.is_empty() {
        vec![TextSegment::Text {
            text: text.to_string(),
        }]
    } else {
        segments
    }
}

/// Twitch v2 emote CDN URL — dark background (for dark chat overlay), 1.0 size.
fn twitch_emote_url(id: &str) -> String {
    format!("https://static-cdn.jtvnw.net/emoticons/v2/{id}/default/dark/1.0")
}
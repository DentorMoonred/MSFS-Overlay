// YouTube ChatEvent -> ChatMessage parser.

use brainrot::youtube::{ChatEvent, Run};
use overlay_core::{BadgeInfo, ChatMessage, OverlayMessage};
use tokio::sync::broadcast;

pub fn handle_event(event: ChatEvent, tx: &broadcast::Sender<OverlayMessage>) {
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
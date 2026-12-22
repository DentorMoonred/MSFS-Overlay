//! Twitch chat watcher over IRC (via brainrot's anonymous client).
//!
//! Settings: user enters a channel slug (`jove`), `@jove`, or a full URL.
//! The watcher connects anonymously (justinfan*), so no OAuth is needed.
//!
//! Emote images are not fetched here — Twitch IRC only delivers emote IDs,
//! and full emote coverage needs BTTV/FFZ/7TV as separate sources. That is
//! a later step; for now messages are plain text.

use crate::tw_parser::handle_event;
use brainrot::twitch::{Anonymous, Chat, ChatEvent};
use futures_util::StreamExt;
use overlay_config::TwitchSettings;
use overlay_core::OverlayMessage;
use std::collections::HashSet;
use std::time::Duration;
use tokio::sync::{broadcast, watch};
use uuid::Uuid;

/// Bound on the seen-message-id cache.
const SEEN_IDS_LIMIT: usize = 100_000;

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
                    println!("[Twitch] disabled or no channel set, waiting...");
                    if rx.changed().await.is_err() {
                        break;
                    }
                    continue;
                }

                println!("[Twitch] connecting to #{channel}");

                tokio::select! {
                    _ = run_chat(tx.clone(), channel) => {
                        println!("[Twitch] disconnected, retry in 5s");
                        tokio::time::sleep(Duration::from_secs(5)).await;
                    }
                    _ = rx.changed() => {
                        println!("[Twitch] config changed, reconnecting...");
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
                println!("[Twitch] connected to #{channel}");
                c
            }
            Err(e) => {
                eprintln!("[Twitch] connect error: {e}");
                tokio::time::sleep(Duration::from_secs(8)).await;
                continue;
            }
        };

        while let Some(item) = client.next().await {
            if seen_ids.len() > SEEN_IDS_LIMIT {
                seen_ids.clear();
            }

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
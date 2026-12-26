//! Twitch chat watcher over IRC (WebSocket).
//!
//! Connects anonymously to `wss://irc-ws.chat.twitch.tv:443`. The handshake
//! is split into two steps:
//!   1. Send `CAP REQ` and wait for `CAP * ACK`.
//!   2. Send `PASS` (dummy), `NICK` (justinfan), `JOIN` as separate messages.
//!
//! Only `PRIVMSG` is parsed into `ChatMessage`; `PING`/`RECONNECT`/`JOIN`
//! are handled in the read loop.
//!
//! Login (for avatar resolution) is extracted from the IRC prefix
//! (`:login!login@login.tmi.twitch.tv`), NOT from tags — Twitch IRC has no
//! `login` tag.

use crate::icon_resolve::resolve_twitch_avatar;
use crate::tw_parser::{parse_irc_line, parse_privmsg, IrcMessage};
use futures_util::{SinkExt, StreamExt};
use overlay_config::TwitchSettings;
use overlay_core::OverlayMessage;
use std::collections::HashSet;
use std::time::Duration;
use tokio::sync::{broadcast, watch};
use tokio_tungstenite::{
    connect_async,
    tungstenite::{client::IntoClientRequest, http::HeaderValue, Message},
};

const TWITCH_WS_URL: &str = "wss://irc-ws.chat.twitch.tv:443";
const RECONNECT_DELAY: Duration = Duration::from_secs(5);

/// Bound on the seen-message-id cache.
const SEEN_IDS_LIMIT: usize = 100_000;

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
                        tokio::time::sleep(RECONNECT_DELAY).await;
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

/// Extract the login from an IRC prefix: `login!login@login.tmi.twitch.tv` -> `login`.
fn extract_login(prefix: &str) -> Option<&str> {
    prefix
        .split('!')
        .next()
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

/// Connect anonymously to Twitch IRC, join the channel, and pump PRIVMSG events.
async fn run_chat(tx: broadcast::Sender<OverlayMessage>, channel: String) {
    let mut seen_ids: HashSet<String> = HashSet::new();

    let mut req = match TWITCH_WS_URL.into_client_request() {
        Ok(r) => r,
        Err(e) => {
            eprintln!("[Twitch] invalid ws url: {e}");
            return;
        }
    };
    {
        let h = req.headers_mut();
        h.insert("User-Agent", HeaderValue::from_static("msfs-overlay"));
    }

    let (ws_stream, _) = match connect_async(req).await {
        Ok(c) => c,
        Err(e) => {
            eprintln!("[Twitch] ws connect failed: {e}");
            return;
        }
    };
    println!("[Twitch] websocket connected");

    let (mut write, mut read) = ws_stream.split();

    // Step 1: request capabilities and wait for ACK.
    let cap_req = "CAP REQ :twitch.tv/tags twitch.tv/commands\r\n";
    if let Err(e) = write.send(Message::Text(cap_req.into())).await {
        eprintln!("[Twitch] CAP REQ send failed: {e}");
        return;
    }

    let mut cap_acked = false;
    let mut joined = false;

    while let Some(frame) = read.next().await {
        if seen_ids.len() > SEEN_IDS_LIMIT {
            seen_ids.clear();
        }

        let lines: Vec<String> = match frame {
            Ok(Message::Text(text)) => text.lines().map(str::to_string).collect(),
            Ok(Message::Binary(bin)) => match std::str::from_utf8(&bin) {
                Ok(s) => s.lines().map(str::to_string).collect(),
                Err(_) => continue,
            },
            Ok(Message::Ping(payload)) => {
                if write.send(Message::Pong(payload)).await.is_err() {
                    return;
                }
                continue;
            }
            Ok(Message::Pong(_)) => continue,
            Ok(Message::Close(frame)) => {
                eprintln!("[Twitch] closed by remote: {frame:?}");
                return;
            }
            Ok(Message::Frame(_)) => continue,
            Err(e) => {
                eprintln!("[Twitch] ws error: {e}");
                return;
            }
        };

        for line in lines {
            let Some(irc) = parse_irc_line(&line) else {
                continue;
            };

            match irc.command.as_str() {
                "PING" => {
                    if write
                        .send(Message::Text("PONG :tmi.twitch.tv\r\n".into()))
                        .await
                        .is_err()
                    {
                        return;
                    }
                }
                "CAP" => {
                    let params = irc.params.join(" ");
                    if params.contains("ACK") {
                        if !cap_acked {
                            cap_acked = true;
                            println!("[Twitch] CAP ACK");

                            // Step 2: anonymous login — PASS (dummy), NICK, JOIN.
                            // Twitch requires PASS before NICK.
                            let nick = format!("justinfan{}", random_five_digits());

                            if let Err(e) = write
                                .send(Message::Text("PASS SCHMOOPIIE\r\n".into()))
                                .await
                            {
                                eprintln!("[Twitch] PASS send failed: {e}");
                                return;
                            }

                            if let Err(e) = write
                                .send(Message::Text(format!("NICK {nick}\r\n").into()))
                                .await
                            {
                                eprintln!("[Twitch] NICK send failed: {e}");
                                return;
                            }

                            if let Err(e) = write
                                .send(Message::Text(format!("JOIN #{channel}\r\n").into()))
                                .await
                            {
                                eprintln!("[Twitch] JOIN send failed: {e}");
                                return;
                            }
                        }
                    } else if params.contains("NAK") {
                        eprintln!(
                            "[Twitch] CAP NAK: {}",
                            irc.trailing.as_deref().unwrap_or("")
                        );
                        return;
                    }
                }
                "001" => {
                    println!("[Twitch] logged in");
                }
                "JOIN" => {
                    if !joined {
                        joined = true;
                        println!("[Twitch] joined #{channel}");
                    }
                }
                "RECONNECT" => {
                    eprintln!("[Twitch] server requested reconnect");
                    return;
                }
                "PRIVMSG" => {
                    handle_privmsg(irc, &tx, &mut seen_ids).await;
                }
                "NOTICE" => {
                    eprintln!(
                        "[Twitch] NOTICE: {}",
                        irc.trailing.as_deref().unwrap_or("")
                    );
                }
                _ => {}
            }
        }
    }
}

/// Resolve the avatar and emit the message.
async fn handle_privmsg(
    irc: IrcMessage,
    tx: &broadcast::Sender<OverlayMessage>,
    seen_ids: &mut HashSet<String>,
) {
    // Twitch IRC has no `login` tag — extract from prefix.
    let login = irc
        .prefix
        .as_deref()
        .and_then(extract_login)
        .unwrap_or("")
        .to_string();

    let Some(mut msg) = parse_privmsg(&irc, seen_ids) else {
        return;
    };

    if !login.is_empty() {
        if let Some(url) = resolve_twitch_avatar(&login).await {
            msg.avatar_url = Some(url);
        }
    }

    let _ = tx.send(OverlayMessage::Chat(msg));
}

/// 5-digit random number for the anonymous nick (`justinfanXXXXX`).
fn random_five_digits() -> u32 {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0);
    (nanos % 90_000) + 10_000
}
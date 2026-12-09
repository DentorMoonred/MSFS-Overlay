use futures_util::StreamExt;
use brainrot::youtube::{
    Chat, ChatEvent, Client, RequestExecutor, Response, Run, StreamChatMode, StreamContext,
};
use overlay_config::YoutubeSettings;
use overlay_core::{BadgeInfo, ChatMessage, OverlayMessage};
use tokio::sync::{broadcast, watch};

// ── HTTP executor ─────────────────────────────────────────
#[derive(Debug, Default)]
struct ReqwestExecutor(reqwest::Client);

impl RequestExecutor for ReqwestExecutor {
    type Response = ReqwestResponse;
    type Error = reqwest::Error;

    async fn make_request(
        &self,
        req: http::Request<bytes::Bytes>,
    ) -> Result<Self::Response, Self::Error> {
        let reqwest_req = req
            .try_into()
            .expect("Failed to convert http::Request to reqwest::Request");
        let resp = self.0.execute(reqwest_req).await?;
        Ok(ReqwestResponse(resp))
    }

    async fn sleep(dur: std::time::Duration) {
        tokio::time::sleep(dur).await;
    }
}

#[derive(Debug)]
struct ReqwestResponse(reqwest::Response);

impl Response for ReqwestResponse {
    type Error = reqwest::Error;

    fn status_code(&self) -> u16 {
        self.0.status().as_u16()
    }

    async fn recv_chunk(&mut self) -> Result<Option<bytes::Bytes>, Self::Error> {
        self.0.chunk().await
    }
}

// ── Watcher ───────────────────────────────────────────────
pub fn spawn_youtube_watcher(
    tx: broadcast::Sender<OverlayMessage>,
    mut rx: watch::Receiver<YoutubeSettings>,
) {
    std::thread::spawn(move || {
        let rt = match tokio::runtime::Runtime::new() {
            Ok(r) => r,
            Err(e) => {
                eprintln!("[YouTube] runtime: {e}");
                return;
            }
        };

        rt.block_on(async move {
            loop {
                let cfg = rx.borrow().clone();

                if !cfg.enabled || cfg.channel.as_deref().unwrap_or("").is_empty() {
                    println!("[YouTube] Disabled or no channel set, waiting...");
                    if rx.changed().await.is_err() {
                        break;
                    }
                    continue;
                }

                let channel = cfg.channel.clone().unwrap();
                println!("[YouTube] Connecting: {channel}");

                tokio::select! {
                    _ = run_chat(tx.clone(), channel) => {
                        eprintln!("[YouTube] Stream ended, retry in 5s");
                        tokio::time::sleep(std::time::Duration::from_secs(5)).await;
                    }
                    _ = rx.changed() => {
                        println!("[YouTube] Config changed, reconnecting...");
                    }
                }
            }
        });
    });
}

// ── Chat loop ─────────────────────────────────────────────
async fn run_chat(tx: broadcast::Sender<OverlayMessage>, video_id: String) {
    let mut seen_ids = std::collections::HashSet::new();

    println!("[YouTube] Starting chat stream for: {}", video_id);

    loop {
        let executor = ReqwestExecutor::default();
        let client = Client::new(executor);

        let context = match StreamContext::new(client, &video_id, StreamChatMode::Top).await {
            Ok(c) => c,
            Err(e) => {
                eprintln!("[YouTube] connect error: {e}");
                tokio::time::sleep(std::time::Duration::from_secs(8)).await;
                continue;
            }
        };

        let mut chat = match Chat::new(context).await {
            Ok(c) => c,
            Err(e) => {
                eprintln!("[YouTube] chat init error: {e}");
                tokio::time::sleep(std::time::Duration::from_secs(8)).await;
                continue;
            }
        };

        // 1. Стартовый снимок сообщений при подключении
        let initial: Vec<ChatEvent> = chat.initial_events().collect();
        println!("[YouTube] initial_events: {} items", initial.len());

        for event in initial {
            emit_event_dedup(event, &tx, &mut seen_ids);
        }

// 2. Живой поток новых событий в том же соединении
        println!("[YouTube] Listening for live events...");
        while let Some(res) = chat.next().await {
            match res {
                Ok(event) => emit_event_dedup(event, &tx, &mut seen_ids),
                Err(e) => {
                    eprintln!("[YouTube] stream error: {e}");
                    break;
                }
            }
        }

        // Поток закрылся или упал — ждём и переподключаемся
        eprintln!("[YouTube] stream ended, reconnecting in 8s...");
        tokio::time::sleep(std::time::Duration::from_secs(8)).await;
    }
}

fn emit_event_dedup(
    event: ChatEvent,
    tx: &broadcast::Sender<OverlayMessage>,
    seen_ids: &mut std::collections::HashSet<String>,
) {
    let id_opt = match &event {
        ChatEvent::Message { id, .. } => Some(id.as_str()),
        ChatEvent::Membership { id, .. } => Some(id.as_str()),
        ChatEvent::MembershipGift { id, .. } => Some(id.as_str()),
    };

    if let Some(id) = id_opt {
        if !seen_ids.insert(id.to_string()) {
            return;
        }
    }

    handle_event(event, tx);
}

// ── Event handler ─────────────────────────────────────────
fn handle_event(event: ChatEvent, tx: &broadcast::Sender<OverlayMessage>) {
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

            let avatar_url = pick_avatar(&author.avatars);
            let badges = map_badges(&author.badges);

            let msg = ChatMessage {
                author: author.name.unwrap_or(author.id),
                text,
                is_superchat: superchat.is_some(),
                amount: superchat.map(|s| s.amount),
                is_member: false,
                avatar_url,
                badges,
                superchat_color,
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
            };

            let _ = tx.send(OverlayMessage::Chat(msg));
        }
    }
}

// ── Helpers ───────────────────────────────────────────────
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
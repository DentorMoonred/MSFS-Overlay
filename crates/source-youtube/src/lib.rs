use brainrot::youtube::{ChatContext, Action, ChatItem};
use futures_util::StreamExt;
use overlay_config::YoutubeSettings;
use overlay_core::{ChatMessage, OverlayMessage};
use tokio::sync::{broadcast, watch};

pub fn spawn_youtube_watcher(
    tx: broadcast::Sender<OverlayMessage>,
    mut rx: watch::Receiver<YoutubeSettings>,
) {
    std::thread::spawn(move || {
        let rt = match tokio::runtime::Runtime::new() {
            Ok(r) => r,
            Err(e) => { eprintln!("[YouTube] runtime: {e}"); return; }
        };

        rt.block_on(async move {
            loop {
                let cfg = rx.borrow().clone();

                if !cfg.enabled || cfg.channel.as_deref().unwrap_or("").is_empty() {
                    println!("[YouTube] Disabled or no channel set, waiting...");
                    if rx.changed().await.is_err() { break; }
                    continue;
                }

                let channel = cfg.channel.clone().unwrap();
                println!("[YouTube] Connecting: {channel}");

                tokio::select! {
                    _ = run_chat(tx.clone(), channel) => {}
                    _ = rx.changed() => {
                        println!("[YouTube] Config changed, reconnecting...");
                    }
                }
            }
        });
    });
}

async fn run_chat(tx: broadcast::Sender<OverlayMessage>, channel_or_video: String) {
    // Если это ID видео (11 символов), используем new_from_live,
    // иначе — new_from_channel (для handle, UC-ID или URL)
    let is_video_id = channel_or_video.len() == 11
        && !channel_or_video.starts_with('@')
        && !channel_or_video.starts_with("UC")
        && !channel_or_video.contains("youtube.com");

    let context = if is_video_id {
        println!("[YouTube] Treating input as Video ID: {}", channel_or_video);
        ChatContext::new_from_live(&channel_or_video).await
    } else {
        println!("[YouTube] Treating input as Channel: {}", channel_or_video);
        // LatestLiveOrUpcoming — ищет текущий live или ближайший upcoming стрим
        ChatContext::new_from_channel(
            &channel_or_video,
            brainrot::youtube::ChannelSearchOptions::LatestLiveOrUpcoming, //【3†L24-L26】
        ).await
    };

    let context = match context {
        Ok(c) => c,
        Err(e) => { eprintln!("[YouTube] connect: {e}"); return; }
    };

    let mut stream = match brainrot::youtube::stream(&context).await {
        Ok(s) => s,
        Err(e) => { eprintln!("[YouTube] stream: {e}"); return; }
    };

    println!("[YouTube] Connected, listening...");

    while let Some(action) = stream.next().await {
        match action {
            Ok(Action::AddChatItem { item, .. }) => {
                let msg = match item {
                    ChatItem::TextMessage { message_renderer_base, message } => {
                        let author = message_renderer_base.author_name.map(|n| n.simple_text).unwrap_or_default();
                        let text = message.map(|m| m.runs.iter().map(|r| r.to_chat_string()).collect::<String>()).unwrap_or_default();
                        ChatMessage { author, text, is_superchat: false, amount: None, is_member: false }
                    }
                    ChatItem::Superchat { message_renderer_base, purchase_amount_text, message, .. } => {
                        let author = message_renderer_base.author_name.map(|n| n.simple_text).unwrap_or_default();
                        let text = message.map(|m| m.runs.iter().map(|r| r.to_chat_string()).collect::<String>()).unwrap_or_default();
                        ChatMessage { author, text, is_superchat: true, amount: Some(purchase_amount_text.simple_text), is_member: false }
                    }
                    ChatItem::MembershipItem { message_renderer_base, .. } => {
                        let author = message_renderer_base.author_name.map(|n| n.simple_text).unwrap_or_default();
                        ChatMessage { author, text: "стал участником".to_string(), is_superchat: false, amount: None, is_member: true }
                    }
                    _ => continue,
                };
                let _ = tx.send(OverlayMessage::Chat(msg));
            }
            Ok(_) => {}
            Err(e) => eprintln!("[YouTube] error: {e}"),
        }
    }
    eprintln!("[YouTube] Stream ended");
}
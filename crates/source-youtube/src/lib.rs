use overlay_core::OverlayMessage;
use tokio::sync::broadcast;

pub fn spawn_youtube_chat(_tx: broadcast::Sender<OverlayMessage>, _video_id: String) {
    // TODO: реализация после изучения API brainrot
    eprintln!("[YouTube] spawn_youtube_chat: not yet implemented");
}
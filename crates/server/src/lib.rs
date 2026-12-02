use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Path, State,
    },
    response::{IntoResponse, Redirect},
    routing::get,
    Router,
};
use overlay_core::OverlayMessage;
use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::PathBuf;
use tokio::sync::{broadcast, watch};
use tower_http::services::ServeDir;
use axum::http::header::CACHE_CONTROL;
use axum::http::HeaderValue;
use tower_http::set_header::SetResponseHeaderLayer;

#[derive(Clone)]
struct ServerState {
    tx: broadcast::Sender<OverlayMessage>,
    active_rx: watch::Receiver<HashMap<String, String>>,
}

pub async fn run_server(
    addr: SocketAddr,
    bin_dir: PathBuf,
    user_skins_dir: PathBuf,
    tx: broadcast::Sender<OverlayMessage>,
    active_rx: watch::Receiver<HashMap<String, String>>,
) -> Result<(), String> {
    let state = ServerState { tx, active_rx };

    let app = Router::new()
        .route("/ws", get(ws_handler))
        .route("/active/:kind", get(active_redirect))
        .nest_service("/bin", ServeDir::new(bin_dir))
        .nest_service("/skins", ServeDir::new(user_skins_dir))
        .layer(SetResponseHeaderLayer::overriding(
            CACHE_CONTROL,
            HeaderValue::from_static("no-cache, no-store, must-revalidate"),
        ))
    .with_state(state);

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .map_err(|e| format!("bind {addr}: {e}"))?;

    println!("[Server] Слушаю http://{addr}");
    axum::serve(listener, app)
        .await
        .map_err(|e| format!("server error: {e}"))
}

async fn active_redirect(
    Path(kind): Path<String>,
    State(state): State<ServerState>,
) -> impl IntoResponse {
    let active = state.active_rx.borrow();
    match active.get(&kind) {
        Some(path) => Redirect::temporary(&format!("/{}/overlay.html", path)),
        None => Redirect::temporary("/__missing__"),
    }
}

async fn ws_handler(
    ws: WebSocketUpgrade,
    State(state): State<ServerState>,
) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_socket(socket, state.tx))
}

async fn handle_socket(mut socket: WebSocket, tx: broadcast::Sender<OverlayMessage>) {
    println!("[WS] Подключён клиент");
    let mut rx = tx.subscribe();
    loop {
        tokio::select! {
            msg = rx.recv() => {
                match msg {
                    Ok(m) => {
                        if let Ok(json) = serde_json::to_string(&m) {
                            if socket.send(Message::Text(json)).await.is_err() { break; }
                        }
                    }
                    Err(broadcast::error::RecvError::Lagged(n)) => {
                        eprintln!("[WS] Пропущено {n} сообщений");
                    }
                    Err(_) => break,
                }
            }
            incoming = socket.recv() => {
                match incoming { Some(Ok(_)) => {}, _ => break }
            }
        }
    }
    println!("[WS] Клиент отключён");
}
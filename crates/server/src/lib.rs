use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Path, State,
    },
    http::header::CACHE_CONTROL,
    http::HeaderValue,
    response::{IntoResponse, Redirect},
    routing::get,
    Router,
};
use overlay_core::{ChatMessage, FlightPlanInfo, OverlayMessage};
use std::collections::{HashMap, VecDeque};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tokio::sync::{broadcast, watch};
use tower_http::services::ServeDir;
use tower_http::set_header::SetResponseHeaderLayer;

#[derive(Clone)]
struct ServerState {
    tx: broadcast::Sender<OverlayMessage>,
    active_rx: watch::Receiver<HashMap<String, String>>,
    last_plan_rx: watch::Receiver<Option<FlightPlanInfo>>,
    chat_history: Arc<Mutex<VecDeque<ChatMessage>>>,
}

pub async fn run_server(
    addr: SocketAddr,
    bin_dir: PathBuf,
    user_skins_dir: PathBuf,
    tx: broadcast::Sender<OverlayMessage>,
    active_rx: watch::Receiver<HashMap<String, String>>,
    last_plan_rx: watch::Receiver<Option<FlightPlanInfo>>,
    chat_history: Arc<Mutex<VecDeque<ChatMessage>>>,
) -> Result<(), String> {
    let state = ServerState {
        tx,
        active_rx,
        last_plan_rx,
        chat_history,
    };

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
    ws.on_upgrade(move |socket| {
        handle_socket(socket, state.tx, state.last_plan_rx, state.chat_history)
    })
}

async fn handle_socket(
    mut socket: WebSocket,
    tx: broadcast::Sender<OverlayMessage>,
    last_plan_rx: watch::Receiver<Option<FlightPlanInfo>>,
    chat_history: Arc<Mutex<VecDeque<ChatMessage>>>,
) {
    println!("[WS] Client connected");

    let initial_plan = last_plan_rx.borrow().clone();

    if let Some(plan) = initial_plan {
        if let Ok(json) = serde_json::to_string(&OverlayMessage::FlightPlan(plan)) {
            if socket.send(Message::Text(json)).await.is_err() {
                println!("[WS] Client disconnected");
                return;
            }
        }
    }

    // Replay chat history to the newly connected client
    let history: Vec<ChatMessage> = {
        let guard = chat_history.lock().unwrap_or_else(|e| e.into_inner());
        guard.iter().cloned().collect()
    };
    println!("[WS] Sending {} history messages", history.len());
    for msg in history {
        if let Ok(json) = serde_json::to_string(&OverlayMessage::Chat(msg)) {
            if socket.send(Message::Text(json)).await.is_err() {
                return;
            }
        }
    }

    let mut rx = tx.subscribe();
    loop {
        tokio::select! {
            msg = rx.recv() => {
                match msg {
                    Ok(m) => {
                        // History is already persisted by the keeper thread in main.rs,
                        // so here we only forward the message to the client.
                        if let Ok(json) = serde_json::to_string(&m) {
                            if socket.send(Message::Text(json)).await.is_err() { break; }
                        }
                    }
                    Err(broadcast::error::RecvError::Lagged(n)) => {
                        eprintln!("[WS] Missed {n} messages");
                    }
                    Err(_) => break,
                }
            }
            incoming = socket.recv() => {
                match incoming { Some(Ok(_)) => {}, _ => break }
            }
        }
    }
    println!("[WS] Client disconnected");
}
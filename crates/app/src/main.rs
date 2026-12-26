#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use overlay_config::{Settings, TwitchSettings, VkSettings, YoutubeSettings};
use overlay_core::{ChatMessage, FlightPlanInfo, OverlayMessage};
use serde::{Deserialize, Serialize};
use sources::{spawn_twitch_watcher, spawn_vk_watcher, spawn_youtube_watcher};
use std::collections::{HashMap, VecDeque};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::State;
use tokio::sync::{broadcast, watch};

const SERVER_PORT: u16 = 8765;
const GITHUB_REPO: &str = "DentorMoonred/MSFS-Overlay";

struct AppState {
    settings: Mutex<Settings>,
    pilot_id_tx: watch::Sender<Option<String>>,
    active_tx: watch::Sender<HashMap<String, String>>,
    youtube_tx: watch::Sender<YoutubeSettings>,
    twitch_tx: watch::Sender<TwitchSettings>,
    vk_tx: watch::Sender<VkSettings>,
}

/// PATHS
fn install_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_default())
}

fn app_root() -> PathBuf {
    if cfg!(debug_assertions) {
        let cwd = std::env::current_dir().unwrap_or_default();

        if cwd.join("Cargo.toml").exists() && cwd.join("bin").exists() {
            return cwd;
        }

        let candidate = cwd.join("crates").join("app");
        if candidate.join("Cargo.toml").exists() {
            return candidate;
        }
    }
    install_dir()
}

fn resolve_bin_dir() -> PathBuf {
    app_root().join("bin")
}

fn resolve_user_skins_dir() -> PathBuf {
    let dir = app_root().join("skins");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

#[allow(dead_code)]
fn resolve_locales_dir() -> PathBuf {
    app_root().join("locales")
}

/// SETTING MIGRATION
fn apply_defaults_for_skin(
    settings: &mut Settings,
    skin: &template_registry::SkinInfo,
    all_skins: &[template_registry::SkinInfo],
) {
    settings.skin = Some(skin.id.clone());
    settings.active.clear();

    for kind in &skin.kinds {
        if let Some(v) = kind.variants.first() {
            settings.active.insert(kind.kind.clone(), v.path.clone());
        }
    }

    for other in all_skins {
        if other.id == skin.id {
            continue;
        }
        for kind in &other.kinds {
            if settings.active.contains_key(&kind.kind) {
                continue;
            }
            if let Some(v) = kind.variants.first() {
                settings.active.insert(kind.kind.clone(), v.path.clone());
            }
        }
    }
}

fn migrate_settings(settings: &mut Settings, skins: &[template_registry::SkinInfo]) -> bool {
    if skins.is_empty() {
        return false;
    }
    let mut changed = false;

    let current_skin_valid = settings
        .skin
        .as_ref()
        .and_then(|id| skins.iter().find(|s| &s.id == id))
        .is_some();

    if !current_skin_valid {
        let default = skins
            .iter()
            .find(|s| s.source == template_registry::SkinSource::Builtin)
            .or_else(|| skins.first());
        if let Some(skin) = default {
            apply_defaults_for_skin(settings, skin, skins);
            changed = true;
        }
    } else if let Some(skin_id) = &settings.skin {
        let skin = skins.iter().find(|s| &s.id == skin_id).unwrap();
        for kind in &skin.kinds {
            let needs_fill = settings
                .active
                .get(&kind.kind)
                .map(|p| !kind.variants.iter().any(|v| &v.path == p))
                .unwrap_or(true);
            if needs_fill {
                if let Some(v) = kind.variants.first() {
                    settings.active.insert(kind.kind.clone(), v.path.clone());
                    changed = true;
                }
            }
        }
    }

    changed
}

/// UPDATER
#[derive(Debug, Clone, Serialize)]
pub struct UpdateInfo {
    pub version: String,
    pub url: String,
}

#[derive(Debug, Deserialize)]
struct GhRelease {
    tag_name: String,
    html_url: String,
}

fn parse_semver(v: &str) -> Option<(u32, u32, u32)> {
    let v = v.trim_start_matches('v');
    let mut parts = v.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next()?.parse().ok()?;
    Some((major, minor, patch))
}

#[tauri::command]
async fn check_for_updates() -> Result<Option<UpdateInfo>, String> {
    let url = format!("https://api.github.com/repos/{GITHUB_REPO}/releases/latest");
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .map_err(|e| e.to_string())?;

    let resp = client
        .get(&url)
        .header("User-Agent", "msfs-overlay-updater")
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !resp.status().is_success() {
        return Err(format!("GitHub API status: {}", resp.status()));
    }

    let release: GhRelease = resp.json().await.map_err(|e| e.to_string())?;

    let current = env!("CARGO_PKG_VERSION");
    let Some(current_v) = parse_semver(current) else {
        return Err(format!("invalid current version: {current}"));
    };
    let Some(latest_v) = parse_semver(&release.tag_name) else {
        return Err(format!("invalid release tag: {}", release.tag_name));
    };

    if latest_v > current_v {
        Ok(Some(UpdateInfo {
            version: release.tag_name.trim_start_matches('v').to_string(),
            url: release.html_url,
        }))
    } else {
        Ok(None)
    }
}

#[tauri::command]
fn open_url(url: String) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("rundll32")
            .args(["url.dll,FileProtocolHandler", &url])
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        Err("open_url is Windows-only".to_string())
    }
}

/// TAURI COMMANDS
#[tauri::command]
fn get_settings(state: State<'_, AppState>) -> Settings {
    state.settings.lock().unwrap().clone()
}

#[tauri::command]
async fn save_settings(settings: Settings, state: State<'_, AppState>) -> Result<(), String> {
    overlay_config::save(&settings)?;
    let _ = state.pilot_id_tx.send(settings.simbrief.pilot_id.clone());
    let _ = state.active_tx.send(settings.active.clone());
    let _ = state.youtube_tx.send(settings.youtube.clone());
    let _ = state.twitch_tx.send(settings.twitch.clone());
    let _ = state.vk_tx.send(settings.vk.clone());
    *state.settings.lock().unwrap() = settings;
    Ok(())
}

#[tauri::command]
async fn test_simbrief(pilot_id: String) -> Result<FlightPlanInfo, String> {
    simconnect::fetch_plan(&pilot_id).await
}

#[tauri::command]
fn get_skins() -> Vec<template_registry::SkinInfo> {
    let bin_skins = resolve_bin_dir().join("skins");
    let user_skins = resolve_user_skins_dir();
    template_registry::scan_skins(&bin_skins, &user_skins)
}

#[tauri::command]
fn get_templates() -> Vec<template_registry::TemplateInfo> {
    let bin = resolve_bin_dir();
    let user = resolve_user_skins_dir();
    template_registry::scan_all(&bin, &user)
}

#[tauri::command]
fn set_skin(skin_id: String, state: State<'_, AppState>) -> Result<(), String> {
    let bin_skins = resolve_bin_dir().join("skins");
    let user_skins = resolve_user_skins_dir();
    let skins = template_registry::scan_skins(&bin_skins, &user_skins);
    let skin = skins
        .iter()
        .find(|s| s.id == skin_id)
        .cloned()
        .ok_or_else(|| format!("Skin '{}' not found", skin_id))?;

    let mut settings = state.settings.lock().unwrap();
    apply_defaults_for_skin(&mut settings, &skin, &skins);
    overlay_config::save(&settings)?;
    let _ = state.active_tx.send(settings.active.clone());
    Ok(())
}

#[tauri::command]
fn set_active(kind: String, path: String, state: State<'_, AppState>) -> Result<(), String> {
    let mut settings = state.settings.lock().unwrap();
    settings.active.insert(kind, path);
    overlay_config::save(&settings)?;
    let _ = state.active_tx.send(settings.active.clone());
    Ok(())
}

#[tauri::command]
fn get_server_url() -> String {
    format!("http://127.0.0.1:{SERVER_PORT}/active/flight-data")
}

#[tauri::command]
fn get_active_url(kind: String) -> String {
    format!("http://127.0.0.1:{SERVER_PORT}/active/{kind}")
}

/// MAIN
fn main() {
    let mut settings = overlay_config::load();

    let bin_dir = resolve_bin_dir();
    let user_skins_dir = resolve_user_skins_dir();
    let bin_skins_dir = bin_dir.join("skins");

    let skins = template_registry::scan_skins(&bin_skins_dir, &user_skins_dir);
    if skins.is_empty() {
        eprintln!(
            "[Setup] WARNING: no skins found in {} or {}",
            bin_skins_dir.display(),
            user_skins_dir.display()
        );
    } else {
        println!("[Setup] Found {} skin(s):", skins.len());
        for s in &skins {
            println!("  - {} ({:?}) kinds={}", s.id, s.source, s.kinds.len());
        }
        if migrate_settings(&mut settings, &skins) {
            if let Err(e) = overlay_config::save(&settings) {
                eprintln!("[Setup] Failed to save migrated settings: {e}");
            } else {
                println!("[Setup] Settings migrated to skin: {:?}", settings.skin);
            }
        }
    }

    let (tx, _) = broadcast::channel::<OverlayMessage>(256);
    let (pilot_id_tx, pilot_id_rx) =
        watch::channel::<Option<String>>(settings.simbrief.pilot_id.clone());
    let (active_tx, active_rx) = watch::channel(settings.active.clone());
    let (last_plan_tx, last_plan_rx) = watch::channel::<Option<FlightPlanInfo>>(None);
    let (youtube_tx, youtube_rx) = watch::channel::<YoutubeSettings>(settings.youtube.clone());
    let (twitch_tx, twitch_rx) = watch::channel::<TwitchSettings>(settings.twitch.clone());
    let (vk_tx, vk_rx) = watch::channel::<VkSettings>(settings.vk.clone());

    // Shared chat history buffer (last 50 messages)
    let chat_history: Arc<Mutex<VecDeque<ChatMessage>>> =
        Arc::new(Mutex::new(VecDeque::new()));

    // History keeper: subscribes once and persists all Chat messages,
    // regardless of whether any WebSocket client is currently connected.
    {
        let mut history_rx = tx.subscribe();
        let history_buf = chat_history.clone();
        std::thread::spawn(move || loop {
            match history_rx.blocking_recv() {
                Ok(OverlayMessage::Chat(msg)) => {
                    let mut guard = history_buf.lock().unwrap();
                    guard.push_back(msg);
                    if guard.len() > 50 {
                        guard.pop_front();
                    }
                }
                Ok(_) => {}
                Err(broadcast::error::RecvError::Lagged(_)) => continue,
                Err(_) => break,
            }
        });
    }

    // 1. SimConnect
    simconnect::spawn_simconnect(tx.clone());

    // 1.5. YouTube chat watcher
    {
        let yt_bus = tx.clone();
        let yt_rx = youtube_rx.clone();
        spawn_youtube_watcher(yt_bus, yt_rx);
    }
    // 1.6. Twitch chat watcher
    {
        let tw_bus = tx.clone();
        let tw_rx = twitch_rx.clone();
        spawn_twitch_watcher(tw_bus, tw_rx);
    }
    // 1.7. VK Live chat watcher
    {
        let vk_bus = tx.clone();
        let vk_rx = vk_rx.clone();
        spawn_vk_watcher(vk_bus, vk_rx);
    }
    // 2. SimBrief
    {
        let sb_tx = tx.clone();
        let sb_plan_tx = last_plan_tx.clone();
        let mut rx = pilot_id_rx.clone();
        let interval_min = settings.simbrief.refresh_interval_min.max(1);
        std::thread::spawn(move || {
            let rt = tokio::runtime::Runtime::new().unwrap();
            rt.block_on(async move {
                let interval = std::time::Duration::from_secs((interval_min as u64) * 60);
                let retry_delay = std::time::Duration::from_secs(30);
                loop {
                    let pid = rx.borrow().clone();
                    if let Some(p) = pid {
                        match simconnect::fetch_plan(&p).await {
                            Ok(plan) => {
                                println!(
                                    "[SimBrief] {} → {} | {}",
                                    plan.origin_icao.as_deref().unwrap_or("?"),
                                    plan.destination_icao.as_deref().unwrap_or("?"),
                                    plan.callsign.as_deref().unwrap_or("—"),
                                );
                                let _ = sb_plan_tx.send(Some(plan.clone()));
                                let _ = sb_tx.send(OverlayMessage::FlightPlan(plan));
                                tokio::select! {
                                    _ = rx.changed() => {},
                                    _ = tokio::time::sleep(interval) => {},
                                }
                            }
                            Err(e) => {
                                eprintln!("[SimBrief] ERROR: {e}");
                                tokio::select! {
                                    _ = rx.changed() => {},
                                    _ = tokio::time::sleep(retry_delay) => {},
                                }
                            }
                        }
                    } else if rx.changed().await.is_err() {
                        break;
                    }
                }
            });
        });
    }

    // 3. HTTP + WebSocket
    {
        let bin = bin_dir.clone();
        let user = user_skins_dir.clone();
        println!("[Server] bin:       {}", bin.display());
        println!("[Server] skins:     {}", user.display());
        let srv_tx = tx.clone();
        let srv_active = active_rx.clone();
        let srv_last_plan = last_plan_rx.clone();
        let srv_history = chat_history.clone();
        std::thread::spawn(move || {
            let rt = tokio::runtime::Runtime::new().unwrap();
            rt.block_on(async move {
                let addr = SocketAddr::from(([127, 0, 0, 1], SERVER_PORT));
                if let Err(e) = overlay_server::run_server(
                    addr,
                    bin,
                    user,
                    srv_tx,
                    srv_active,
                    srv_last_plan,
                    srv_history,
                )
                .await
                {
                    eprintln!("[Server] FATAL: {e}");
                }
            });
        });
    }

    // 4. Console log
    let mut console_rx = tx.subscribe();
    std::thread::spawn(move || loop {
        if let Ok(OverlayMessage::FlightData(d)) = console_rx.blocking_recv() {
            println!(
                "[DATA] IAS {:.0} | ALT {:.0} | HDG {:.0}",
                d.airspeed_kts.unwrap_or(0.0),
                d.altitude_ft.unwrap_or(0.0),
                d.heading_deg.unwrap_or(0.0),
            );
        }
    });

    // 5. Tauri
    tauri::Builder::default()
        .manage(AppState {
            settings: Mutex::new(settings),
            pilot_id_tx,
            active_tx,
            youtube_tx,
            twitch_tx,
            vk_tx,
        })
        .invoke_handler(tauri::generate_handler![
            get_settings,
            save_settings,
            test_simbrief,
            get_templates,
            get_skins,
            set_skin,
            set_active,
            get_server_url,
            get_active_url,
            check_for_updates,
            open_url,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
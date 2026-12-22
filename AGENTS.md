# AGENTS.md

Project standards for AI coding agents working on this repository.
Read this file at the start of every session. Follow all rules. When in
doubt, open `crates/sources/src/vk.rs` — it is the reference implementation.

## 1. Project overview

Multi-platform chat overlay for livestreams. Rust workspace with a Tauri
desktop app. Three chat sources (VK Live, Twitch IRC, YouTube) plus flight
sim data (SimConnect, SimBrief) feed into a single
`broadcast::channel<OverlayMessage>`, which an HTTP/WebSocket server exposes
to HTML overlays rendered in OBS browser source.

Each chat source is a long-running watcher thread with its own Tokio runtime,
reconnecting on drop and on config change.

## 2. Repo layout

- `crates/core`       — `ChatMessage`, `BadgeInfo`, `OverlayMessage`, `FlightData`, `FlightPlanInfo`
- `crates/config`     — `Settings`, `VkSettings`, `TwitchSettings`, `YoutubeSettings`, load/save
- `crates/sources`    — chat source watchers and parsers
  - `lib.rs`          — module exports
  - `vk.rs` / `vk_parser.rs` — VK Live (Centrifugo WS)
  - `tw.rs` / `tw_parser.rs` — Twitch (IRC via brainrot)
  - `yt.rs` / `yt_parser.rs` — YouTube (InnerTube via brainrot)
  - `badges.rs`       — baked-in SVG data URIs for status icons
- `crates/app`        — Tauri shell (`main.rs`): settings, commands, watcher spawn
- `crates/server`     — HTTP + WebSocket server for overlays
- `crates/simconnect` — MSFS telemetry + SimBrief fetch
- `crates/template-registry` — skins/templates scanner
- `bin/skins`, `skins/` — overlay skins
- `badges.rs`       — baked-in SVG data URIs for status icons
- `icon_resolve.rs` — shared avatar/icon resolver for parsers (decapi.me, etc.)

`main.rs` spawns: SimConnect, YouTube, Twitch, VK, SimBrief, server,
console log, Tauri.

## 3. Language & style

- **Comments: English only.** No exceptions.
- `//!` module header in every file; `///` for public API; `//` for
  non-obvious "why" only.
- Rust edition 2021, default `rustfmt`. `cargo fmt --check` before commit.
- `unwrap()` on external data (JSON, HTML, API responses) is **forbidden**.
  `unwrap()` on own invariants (mutex lock, etc.) is acceptable.
- Fallible functions inside `sources` return `Result<T, String>`.
- `println!` for service events, `eprintln!` for errors. No exceptions.
- Output must be UTF-8 clean — no mojibake (`â†’` instead of `→`).

## 4. Source module template

Every `*.rs` source file follows this order:

1. `//!` header — what this source does, key protocol notes
2. `use` — grouped: std → external crates → `crate::…`
3. constants — `SCREAMING_SNAKE_CASE`, source-prefixed if ambiguous
4. statics — `Lazy<Mutex<HashMap<…>>>` or `OnceLock<…>` for caches
5. `spawn_<source>_watcher(tx, rx)` — thread + runtime + select loop
6. `run_<source>(tx, …)` — one connection lifecycle
7. parsers — pure functions, no I/O
8. helpers — alphabetical or by use order
9. `#[cfg(test)] mod tests` if present

Reference: `vk.rs`.

## 5. Watcher contract

Every watcher:

- `std::thread::spawn` + own `tokio::runtime::Runtime`
- `loop { … }` with `tokio::select! { run_<source>(), rx.changed() }`
- reconnects on drop (5s default) and on config change
- `SEEN_IDS_LIMIT = 100_000` — clear `seen_ids` when exceeded
- emits `OverlayMessage::Chat(ChatMessage { platform: Some("<source>"), .. })`
- logs mandatory points (see §6)

## 6. Logging standard

Format: `[SOURCE] message`, `SOURCE ∈ {VK, Twitch, YouTube, SimConnect,
SimBrief, Server, Setup, DATA, WS}`.

- `println!` — service events: spawn, connect, subscribe/join, retry, config change
- `eprintln!` — errors: connect failed, deser error, token fetch failed, rejected

Write the tag as a string literal at the start of the format string:

``rust
println!("[VK] connecting to {}", channel);
eprintln!("[Twitch] connect error: {e}");

## 7. Parser contract

`parse_<source>_*` functions:

- **pure** — no I/O, no `println!`, no network
- return `Option<ChatMessage>` or `Result<_, String>`
- `ChatMessage.platform` — `Some("vk" | "twitch" | "youtube")`
- `ChatMessage.segments` — structured content: `Text { text }` /
  `Smile { url, name, animated }`. Frontend renders `<img>` for smiles; if
  `segments` is empty or has no smiles, frontend falls back to plain
  `ChatMessage.text`. Parsers that don't support rich content (YouTube) leave
  `segments` empty.
- drop silently: empty text, deleted, duplicates (via `seen_ids`),
  twitch-bridged
- deser error — `eprintln!("[SOURCE] ... deser err: {e}")`, never panic
- no logging on each drop (avoid spam)

## 8. Badges & icons

- `crates/sources/src/badges.rs` — **single source** of status icon data URIs
- Icons: SVG data URI, baked into binary, zero network requests
- Platform-specific badges (VK `Маршал`, Twitch roles, YouTube member) keep
  their own `icon_url` from platform — `badges.rs` does not touch them
- `BadgeInfo.icon_url` — either `data:image/svg+xml,...` or absolute
  `https://...`; **no relative paths**

## 9. Config

- Each source gets `watch::Receiver<XxxSettings>`
- Mandatory fields: `enabled: bool`, `channel: Option<String>`
- `channel` accepts: `name`, `@name`, URL, or numeric ID — normalization in
  source-specific function (`normalize_channel` for Twitch,
  `parse_channel_input` for VK, `resolve_video_id` for YouTube)
- Early exit on `!cfg.enabled || channel.is_empty()` — **always log**
  (missing log = invisible bug; that is how YouTube/Twitch appeared "dead"
  after a refactor)
- Optional fields allowed (e.g. VK `connect_token` for manual override)

## 10. Verification checklist

Before commit:

- `cargo fmt --check`
- `cargo build -p sources` (full workspace if touching `overlay-core` /
  `overlay-config`)
- run, verify in log: `[SOURCE] connecting` → `connected` →
  `subscribed/joined` → messages reach overlay
- no new diagnostic `eprintln!`
- no commented-out code (delete or `TODO:` with date + reason)
- UTF-8 clean output — no mojibake

## 11. What NOT to do

- do not add new dependencies without discussion (already burned once:
  `reqwest` without `cookies` feature)
- do not change `broadcast::Sender<OverlayMessage>` signature without
  updating all watchers + frontend
- do not add network I/O to `*_parser.rs`
- do not hardcode tokens / channel IDs
- do not log raw JSON per push
- do not introduce macros in code without updating §6

## 12. Backlog

- **shared cache**: common `crates/sources/src/cache.rs` to replace
  `Lazy<Mutex<HashMap>>` in `vk.rs` and `yt.rs`
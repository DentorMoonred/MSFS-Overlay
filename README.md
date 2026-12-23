# MSFS Overlay

> [Russian version README](README.ru.md)

A lightweight, customizable streaming overlay suite for **Microsoft Flight Simulator 2024**, built with Rust and Tauri. Designed for flight sim streamers who want clean, native telemetry, live chat, and custom scene overlays in OBS Studio.

## Flight data monitornig features

- **Flight Monitoring Top Bar:** Displays live flight data directly from the simulator via **SimConnect** alongside route and flight details from **SimBrief**.
- **Live YouTube Chat:** Streams real-time YouTube chat messages into the overlay with role-based name colors and badge icons.
- **Stream Scene Overlays:** Includes dedicated, aviation-themed screens for **Intro**, **Intermission**, and **Outro**.
- **Custom Templates & Styling:** Modular template registry allowing CSS/HTML customization for your stream aesthetic.
- **Lightweight & Native:** Built on a modular Rust workspace (`crates/*`) with a Tauri UI and an embedded local HTTP server for low-latency OBS Browser Sources.

## Chat features

- Anonymous chat ingestion for **VK Live**, **Twitch**, and **YouTube Live** — **no account login needed**.
- Inline emote rendering for VK and Twitch chat messages.
- Unified status badges (broadcaster, moderator, verified, subscriber) across all three platforms.
- Automatic Twitch avatar lookup.

## Quick Start (Installation)

1. Go to the [**MSFS Overlay Releases**](https://github.com/DentorMoonred/MSFS-Overlay/releases) page and download the latest Windows installer.
2. Run the installer and launch **MSFS Overlay**.
3. Open **Settings** to configure your **SimBrief Username/Pilot ID**, **YouTube Stream ID**, and overlay options.
4. In **OBS Studio**, add a new **Browser Source** (`+` -> *Browser*), paste the overlay URL provided by the app, and set the canvas resolution (e.g., `1920x1080` or `2560x1080`).
5. All settings are saved in `%APPDATA%\msfs-overlay\` folder.

## Project Structure

The backend and local server are organized as a Rust workspace:
- `crates/app` — Tauri desktop application and UI entry point
- `crates/core` — Core telemetry data models and state management
- `crates/config` — Application and user configuration handling
- `crates/server` — Local web server serving overlays to OBS
- `crates/source-simconnect` — Native MSFS SimConnect telemetry integration
- `crates/source-simbrief` — SimBrief OFP flight plan fetcher
- `crates/source-youtube` — Live YouTube chat stream reader
- `crates/source-twitch` — Live Twitch chat stream reader
- `crates/template-registry` — Custom overlay template manager

## Building from Source

### Prerequisites
- [Rust](https://rust-lang.org) (latest stable toolchain)
- [Tauri CLI](https://tauri.app) (`cargo install tauri-cli`)
- [NSIS](https://nsis.sourceforge.io/) (`makensis` in `PATH`, if building the NSIS Windows installer)
- Microsoft Flight Simulator SDK (for SimConnect libraries, if required by your build setup)

### Build Commands
```bash
# Clone the repository
git clone [https://github.com/DentorMoonred/MSFS-Overlay.git](https://github.com/DentorMoonred/MSFS-Overlay.git)
cd MSFS-Overlay

# Build Tauri app / installer
cargo tauri build

# Or build workspace release binaries directly
cargo build --release --workspace
```

## Contributing & Forks

This project is completely open-source. Feel free to fork the repository, tweak the overlay styles, add new widgets, or submit pull requests!

## License

Distributed under the **MIT License**. See `LICENSE` for more information.

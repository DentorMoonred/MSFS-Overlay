# MSFS Overlay

A lightweight, customizable streaming overlay suite for **Microsoft Flight Simulator 2024**, built with Rust and Tauri. Designed for flight sim streamers who want clean, native telemetry and custom scene overlays in OBS Studio.

## Features

* **Flight Monitoring Top Bar:** Displays live flight data directly from the simulator via **SimConnect** alongside route and flight details from **SimBrief**.
* **Stream Scene Overlays:** Includes dedicated, aviation-themed screens for **Intro**, **Intermission**, and **Outro**.
* **Custom Templates & Styling:** Modular template registry allowing full CSS/HTML customization for your stream aesthetic.
* **Lightweight & Native:** Built on a modular Rust workspace (`crates/*`) with an embedded local HTTP server for zero-lag OBS Browser Sources.

## Quick Start (Installation)

1. Go to the [**MSFS Overlay v0.1.0 Release**](https://github.com) page and download the Windows installer (`MSFS Overlay_0.1.0_x64-setup.exe`).
2. Run the installer and open **MSFS Overlay**.
3. Configure your **SimBrief Username/Pilot ID** and preferred overlay settings in the app.
4. In **OBS Studio**, add a new **Browser Source** (`+` -> *Browser*), paste the overlay URL provided by the app, and set the resolution to match your canvas (e.g., `1920x1080` or `2560x1080`).
5. All settings saves in `%APPDATA%\msfs-overlay\` filder

## Project Structure

The backend and local server are organized as a Rust workspace:
* `crates/app` — Tauri desktop application and UI entry point
* `crates/core` — Core telemetry data models and state management
* `crates/config` — Application and user configuration handling
* `crates/server` — Local web server serving overlays to OBS
* `crates/source-simconnect` — Native MSFS SimConnect telemetry integration
* `crates/source-simbrief` — SimBrief OFP flight plan fetcher
* `crates/template-registry` — Custom overlay template manager

## Building from Source

### Prerequisites
* [Rust](https://rust-lang.org) (latest stable toolchain)
* [Tauri CLI](https://tauri.app) (`cargo install tauri-cli`)
* Microsoft Flight Simulator SDK (for SimConnect libraries, if required by your build setup)

### Build Commands
```bash
# Clone the repository
git clone https://github.com/DentorMoonred/MSFS-Overlay.git
cd MSFS-Overlay

# Build the release installer (.exe / .msi)
cargo tauri build
```

## Contributing & Forks

This project is completely open-source. Feel free to fork the repository, tweak the overlay styles, add new widgets, or submit pull requests!

## License

Distributed under the **MIT License**. See `LICENSE` for more information.

# MSFS Overlay

> [English version README](README.md)

Лёгкий и настраиваемый набор стриминговых оверлеев для **Microsoft Flight Simulator 2024** на базе **Rust** и **Tauri**. Создан для стримеров авиасимуляторов, которым нужны нативная телеметрия, живой чат и сцены для **OBS Studio**.

## Возможности

- **Верхняя панель мониторинга полёта:** выводит живые данные симулятора через **SimConnect** вместе с деталями маршрута и полёта из **SimBrief**.
- **Живой чат YouTube:** транслирует сообщения чата YouTube в оверлей в реальном времени с раскраской имён по ролям и иконками бейджей.
- **Сцены для стрима:** готовые экраны в авиационной стилистике для **Intro**, **Intermission** и **Outro**.
- **Кастомные шаблоны и стили:** модульный реестр шаблонов с гибкой настройкой CSS/HTML под стиль трансляции.
- **Лёгкость и нативность:** модульный workspace на Rust (`crates/*`) с интерфейсом Tauri и встроенным локальным HTTP-сервером для источников браузера в OBS с минимальной задержкой.

## Быстрый старт (установка)

1. Перейди на страницу [**MSFS Overlay Releases**](https://github.com/DentorMoonred/MSFS-Overlay/releases) и скачай актуальный установщик Windows.
2. Запусти установщик и открой **MSFS Overlay**.
3. В разделе **Settings** укажи свой **SimBrief Username/Pilot ID**, **YouTube Stream ID** и параметры оверлеев.
4. В **OBS Studio** добавь новый **Browser Source** (`+` -> *Browser*), вставь URL оверлея из приложения и задай разрешение холста (например, `1920x1080` или `2560x1080`).
5. Все настройки сохраняются в папке `%APPDATA%\msfs-overlay\`.

## Структура проекта

Бэкенд и локальный сервер собраны как workspace на Rust:
- `crates/app` — десктопное приложение на Tauri и точка входа UI
- `crates/core` — базовые модели телеметрии и управление состоянием
- `crates/config` — работа с конфигурацией приложения и пользователя
- `crates/server` — локальный веб-сервер, отдающий оверлеи для OBS
- `crates/source-simconnect` — нативная интеграция телеметрии MSFS через SimConnect
- `crates/source-simbrief` — загрузка полётного плана OFP из SimBrief
- `crates/source-youtube` — чтение потока живого чата YouTube
- `crates/source-twitch` — чтение потока живого чата Twitch
- `crates/template-registry` — управление шаблонами оверлеев

## Сборка из исходников

### Требования
- [Rust](https://rust-lang.org) (актуальный стабильный тулчейн)
- [Tauri CLI](https://tauri.app) (`cargo install tauri-cli`)
- [NSIS](https://nsis.sourceforge.io/) (`makensis` в `PATH`, если собираешь установщик Windows через NSIS)
- Microsoft Flight Simulator SDK (библиотеки SimConnect, если требуются текущей конфигурацией сборки)

### Команды сборки
```bash
# Клонировать репозиторий
git clone [https://github.com/DentorMoonred/MSFS-Overlay.git](https://github.com/DentorMoonred/MSFS-Overlay.git)
cd MSFS-Overlay

# Собрать приложение / установщик Tauri
cargo tauri build

# Или собрать релизные бинарники workspace напрямую
cargo build --release --workspace
```

## Участие в разработке и форки

Проект открытый — можно форкать репозиторий, править стили оверлеев, добавлять виджеты и присылать pull request.

## Лицензия

Распространяется под лицензией MIT License. Подробности смотри в файле `LICENSE`.
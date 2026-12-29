<div align="center">

<img src="docs/mockup/assets/win-glass.svg" width="88" alt="Win Glass">

# Win Glass

**Ultra-Light Liquid Glass Desktop Home Screen & Shell for Windows 11.**<br>
*HyperOS / iPadOS-inspired frosted-glass desktop experience in ~71 MB of private RAM, built natively for machines that value real performance.*

[![Build](https://github.com/HoangHai27012005/Win-Glass/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/HoangHai27012005/Win-Glass/actions/workflows/ci.yml)
[![License: GPL-3.0-or-later](https://img.shields.io/badge/license-GPL--3.0--or--later-e09a78)](LICENSE)
![Windows 11](https://img.shields.io/badge/Windows-11-2b7de9)
![Rust Native](https://img.shields.io/badge/Rust-Direct2D%20%2B%20Composition-b7410e)
![RAM ~71 MB](https://img.shields.io/badge/RAM-~71%20MB%20Private-2ea043)

[**Tiếng Việt (`README.md`)**](README.md) · [**Website**](https://hoanghai27012005.github.io/Win-Glass/) · [60s Quick Start](#60-second-quick-start) · [Highlights](#what-makes-win-glass-different) · [Performance](#real-world-resource-footprint) · [FAQ](#faq--troubleshooting) · [Architecture](#architecture)

</div>

---

<img src="docs/media/win-glass/home-live.png" width="100%" alt="Win Glass running live on Windows 11 with real DWM HostBackdropBrush Liquid Glass widgets, Smart Suggested Apps, squircle glass icons, and 4-way navigation">

> [!TIP]
> **Why Win Glass?** Unlike Electron or WebView2 desktop shells that easily consume 300-700 MB of RAM, **Win Glass** takes a distinct, performance-first direction built upon the open-source [Pilune](https://github.com/JunnDung/pilune) engine: delivering a full **Liquid Glass Desktop Home Screen, Continuous App Drawer, 19 Live System Widgets, and Smart Bar/Pill** rendered in **100% native Rust + Direct2D + `Windows.UI.Composition`**.

---

## 60-Second Quick Start

1. **Launch:** Run `Win-Glass-Setup.exe` (or `Pilune-Setup.exe`, no administrator privileges required). Win Glass automatically scans installed apps to seed your Home Screen and **Suggested Apps** bar.
2. **Toggle the Home Screen anytime:** Open **Settings → Overview** and flip the **Desktop Home screen** switch. Turning it off or exiting safely restores native Windows desktop icons.
3. **Customize via right-click:** Right-click empty desktop space, any app icon, folder, or widget to add widgets, enter Edit Mode, drag items across pages, resize or unwrap folders, or open file locations.
4. **Navigate & search fast:** Click **`⌃`** to open the **App Drawer**, **`⌄`** to open **Home Search**, or press **`Win`** for Start.
5. **1-command restore:** Run `.\pilune.exe --restore` (or `& "$env:LOCALAPPDATA\Programs\Pilune\pilune.exe" --restore`).

---

## What Makes Win Glass Different

### 1. True DWM Liquid Glass Desktop Home Screen
- **Hardware-Accelerated Frosted Glass (`HostBackdropBrush`):** Widgets, folders, and squircle app pedestals sample real-time Windows 11 DWM backdrop blur while keeping original native app icons crisp inside a specular glass rim.
- **Instant Home Screen Toggle:** Turn **Desktop Home screen** on or off right inside **Settings → Overview**, with automatic, safe syncing of native Windows desktop icon visibility.
- **Friendly Empty Pages & Cross-Page Dragging:** Empty pages show clear guidance with direct *Add widgets* and *Add apps* buttons. In Edit Mode, drag items directly onto page numbers `1..N`, the `+` button, or screen edges; when a page is full, new additions auto-place onto another page with room (or create a new page).
- **Zero Duplicate Clutter:** Automatically hides redundant page headers when `ClockLarge` or `WeatherCard` widgets are placed, and keeps your Home Dock distinct from apps already pinned on the Bar.

### 2. 19 Live Windows-Backed Widgets
Every widget connects to real Windows 11 APIs and hardware states, and **every widget opens its detail view on click** (including Large Clock, Focus Timer, Volume Card, and **inline account pagination right inside the AI Quotas widget**):

<img src="docs/media/win-glass/widgets-showcase.png" width="100%" alt="Live Windows 11 widgets in Win Glass: Smart Suggested Apps, Drives & Recycle Bin, Live Network Graph, Volume Slider, Clipboard, Quick Snap OCR, and Bluetooth">

| Category | Integrated Widgets |
|---|---|
| **Quick Toggles (`1×1`)** | **1-Click RAM Clean**, **Lock PC**, **Wi-Fi**, **Bluetooth**, **Night Light**, **Screen Snap & OCR** |
| **Smart & Controls (`4×1`, `2×1`)** | **Suggested Apps** *(ranks real launch frequency, active windows & pins while demoting OEM bloatware)*, **Volume Card** *(mouse-wheel control & click to open details)*, **Focus Timer (Pomodoro)** |
| **System & Productivity (`2×2`, `4×2`)** | **Drives & Recycle Bin**, **Live Network Speed (↓/↑ sparkline)**, **Recent Clipboard**, **Media Player**, **Weather & AQI**, **Large Clock**, **Calendar & Lunar Date**, **Quick Notes**, **CPU/RAM/GPU Monitor**, **AI Coding Quotas** *(inline account pagination directly on the widget)* |

<img src="docs/media/win-glass/widget-picker.png" width="100%" alt="Win Glass Widget Picker with live search, category filter, and cross-page badges">

- **Upgraded Widget Picker:** Features **live search**, **category filters**, **cross-page badges (`Page N`)** indicating where placed widgets currently live, and an empty state with a *Reset filters* button.

### 3. Continuous App Drawer & Resizable Glass Folders
- **POCO / HyperOS-Style Continuous Grid:** Seamless multi-column app grid without per-letter line breaks, paired with an instant **A–Z jump rail**, category tabs (*All, Social, Entertainment, Work, Tools*), icon color filtering, and accent-insensitive search.
- **WCAG AA Contrast & Empty State:** Text, labels, and action buttons maintain clear contrast on both dark and light backdrops, with a friendly empty state and *Reset filters* button when no apps match.
- **Flexible `2×2` & `1×1` Glass Folders:** Group apps into frosted folders with a **rename hint icon**, an **Unwrap** action available for every non-empty folder, inline size switching, and batch add/remove support.

<img src="docs/media/win-glass/app-drawer.png" width="100%" alt="Continuous App Drawer with high-contrast frosted glass backdrop, Suggested Apps bar, and A-Z quick rail">

### 4. 4-Way Navigation & Symmetric Right-Click Menus
- **On-Screen + Keyboard Navigation:** Clickable Liquid Glass **`‹` `•` `›` `⌃` `⌄`** capsule (**`‹` / `›`** switches pages, **`⌃`** opens the App Drawer, **`⌄`** opens Home Search; **`↑` `↓` `PageUp` `PageDown` `Esc`** and mouse wheel scroll inside overlay panels).
- **Right-Click = Mobile Long-Press:** Right-click empty desktop space, an App, a Folder, or a Widget for a cursor-positioned context menu with symmetric actions: *Bring forward*, *Send backward*, *Move to new page*, *Move to previous/next page*, add widgets, edit layout, resize/unwrap folders, run as Admin, reveal file location, or uninstall.

### 5. Full Smart Bar, Dynamic Pill & Utility Suite
- **Taskbar & Center Pill:** Word-by-word synced lyrics (LRCLIB), inline notification replies, live window hover previews, Vietnamese IME indicator support (**UniKey, EVKey, OpenKey**), and 1-click input language switching.
- **Built-in Control Center, 30-item Clipboard History, Screenshot Annotation & OCR, 30-Day Task Manager, and Safe Disk Cleanup.**

---

## Real-World Resource Footprint

| Metric | Measured Live on Windows 11 (`1920×1080`, 125% DPI) |
|---|---|
| **Total Private RAM** | **~71 MB** across all processes *(~66.5 MB main UI shell + two ~2.2 MB watchdog/space guards)* |
| **Standalone Executable** | **~24.6 MB** *(zero external runtimes: no `.NET`, `Node.js`, or `WebView2` required)* |
| **Config & Cache Disk Usage** | **~14 MB** *(30-day task history is strictly capped under 6 MB)* |
| **Idle CPU Usage** | **~0.0% – 0.1%** *(event-driven dirty rendering; zero background 60 FPS spin loops)* |
| **Fullscreen / Gaming Mode** | **Automatically suspends backdrop glass blur** and polls only sensors required by active widgets on the current page |
| **Graceful Hardware Fallbacks** | Runs cleanly on desktop PCs without Battery / Wi-Fi / Bluetooth, and automatically falls back to translucent surfaces if DWM transparency is disabled |

---

## Installation & Usage

### Option 1: Prebuilt Release (Recommended)
1. System requirement: **Windows 11 (x64)** (with translucent fallback support on Windows 10).
2. Download **`Win-Glass-Setup.exe`** or **`Pilune-Setup.exe`** from [**Releases**](https://github.com/HoangHai27012005/Win-Glass/releases) (`tools/package.ps1` emits both identical installers).
3. Launch the app: no administrator privileges required. Win Glass automatically scans your installed apps to build your Home Screen and **Suggested Apps** bar.

> [!NOTE]
> **Seamless Config Compatibility:** Win Glass preserves the `%APPDATA%\Pilune` configuration directory and internal `pilune.exe` binary name so existing configurations, notes, custom layouts, and app-usage rankings carry over without data loss.

### Instant Windows Restore
```powershell
.\pilune.exe --restore

& "$env:LOCALAPPDATA\Programs\Pilune\pilune.exe" --restore
```
*(A lightweight supervisor process also watches the shell: if it ever exits unexpectedly, native Windows desktop icons and taskbar are restored automatically).*

---

## Keyboard & Navigation Shortcuts

| Shortcut | Action |
|---|---|
| **Right-click on Home Screen** | Open context menu for Desktop / App / Folder / Widget |
| **`←` / `→`** *(on Home Screen)* | Switch Home pages left / right |
| **`⌃` / `⌄`** *(on-screen Home capsule)* | `⌃` opens App Drawer · `⌄` opens Home Search |
| **`↑` / `↓` / `PageUp` / `PageDown`** | Scroll inside overlay panels (App Drawer, Folders, Widget Picker, Settings) |
| **`Win`** | Open Start quick search |
| **`Win + A`** / **`Win + N`** / **`Win + V`** | Open Control Center / Notifications / Clipboard |
| **`Alt + Tab`** | Visual window switcher with keyboard filtering |
| **`Ctrl + Shift + Esc`** | Open built-in Task Manager |
| **`Print Screen`** | Region screenshot with annotation, blur, and OCR |

*(All shortcuts can be toggled or handed back to Windows under **Settings → Start (Shortcuts section)**).*

---

## FAQ & Troubleshooting

- **Why does the frosted glass look flatter or solid?**
  Win Glass uses Windows 11 DWM `HostBackdropBrush`. If *Transparency effects* are turned off in Windows Settings, you are on Remote Desktop, battery saver is active, or a fullscreen app is running, surfaces gracefully fall back to clean translucent layers for readability and performance.
- **Why is an app pinned to the Bar missing from the Home Dock?**
  To keep your workspace uncluttered, apps already pinned on the Bar are automatically hidden from the Home Dock. You can still launch them from the Bar, App Drawer, or place them on a Home page.
- **The AI Quotas widget shows no local source.**
  The widget reads strictly from locally signed-in CLI AI sources already on your PC (no API keys stored in Win Glass, no external telemetry). When multiple accounts are present, use the inline pagination buttons directly on the card.
- **How do I completely return to the default Windows 11 desktop?**
  Run `.\pilune.exe --restore` (or `& "$env:LOCALAPPDATA\Programs\Pilune\pilune.exe" --restore`). The native taskbar, work area, and desktop icons return immediately.

---

## Architecture

The workspace follows a strict unidirectional data flow so features stay concise and maintainable:

**Data flow:** `Action → Msg → App::on → Effect → Event`

1. Views emit pure **`Action`** values without performing I/O.
2. **`Msg`** normalizes user actions and incoming events.
3. **`pilune-core`** updates state inside **`App::on`** and emits declarative **`Effect`** commands.
4. **`pilune-platform`** executes **`Effect`** work (Win32, DWM, COM, Registry, networking, files) off the UI thread and returns **`Event`** results.
5. **`pilune-ui`** & **`pilune`** render dirty-tracked Direct2D + `Windows.UI.Composition` node trees.

| Crate | Path | Responsibility |
|---|---|---|
| `pilune-core` | `crates/core` | App state, `Action`/`Msg`/`Effect`/`Event`, TOML config, Home layout logic, Vietnamese/English localization |
| `pilune-platform` | `crates/platform` | Native Windows 11 integration (Win32, WinRT, DWM, COM, audio, Wi-Fi, Bluetooth, OCR, Task Manager, tray) |
| `pilune-ui` | `crates/ui` | Direct2D renderer, Composition `HostBackdropBrush`, grid layout, text measurement, vector icons, springs |
| `pilune` | `crates/app` | Main executable (`pilune.exe`), window loop, and views (Home, Drawer, Widget Picker, Bar, Pill, Settings) |
| `pilune-clean` | `crates/clean` | Safe system cleanup companion executable |
| `pilune-setup` | `crates/setup` | Standalone per-user installer embedding release binaries (no admin required) |

---

## Build from Source

Prerequisites:
- **Rust stable** (`x86_64-pc-windows-msvc`)
- **Visual Studio 2022 Build Tools** (*Desktop development with C++* workload + **Windows 11 SDK**)

```powershell
git clone https://github.com/HoangHai27012005/Win-Glass.git
cd Win-Glass

cargo build --locked --release -p pilune -p pilune-clean

cargo clippy --workspace --all-targets -- -D warnings

cargo test --workspace

.\target\release\pilune.exe

.\target\release\pilune.exe --restore
```

Build both **`dist\Win-Glass-Setup.exe`** and **`dist\Pilune-Setup.exe`**:
```powershell
.\tools\package.ps1
```

---

## Privacy & License

- **Offline-First & Zero Telemetry:** No account required and zero usage tracking. Optional network features (weather, lyrics, plugins) are documented transparently in [PRIVACY.md](PRIVACY.md) and [SECURITY.md](SECURITY.md).
- **License & Credits:** Licensed under [**GPL-3.0-or-later**](LICENSE). Win Glass is a customized fork focused on the **Liquid Glass Desktop Home Screen & lightweight performance optimization**, built on top of the open-source [Pilune](https://github.com/JunnDung/pilune) project and third-party crates listed in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

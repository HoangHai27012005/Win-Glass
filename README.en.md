<div align="center">

<img src="docs/mockup/assets/win-glass.svg" width="88" alt="Win Glass">

# Win Glass

**Ultra-Light Liquid Glass Desktop Home Screen & Shell for Windows 11.**<br>
*HyperOS / iPadOS-inspired frosted-glass desktop experience in ~71 MB of private RAM — built natively for machines that value real performance.*

[![Build](https://github.com/HoangHai27012005/Win-Glass/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/HoangHai27012005/Win-Glass/actions/workflows/ci.yml)
[![License: GPL-3.0-or-later](https://img.shields.io/badge/license-GPL--3.0--or--later-e09a78)](LICENSE)
![Windows 11](https://img.shields.io/badge/Windows-11-2b7de9)
![Rust Native](https://img.shields.io/badge/Rust-Direct2D%20%2B%20Composition-b7410e)
![RAM ~71 MB](https://img.shields.io/badge/RAM-~71%20MB%20Private-2ea043)

[**Tiếng Việt (`README.md`)**](README.md) · [**Website**](https://hoanghai27012005.github.io/Win-Glass/) · [Highlights](#what-makes-win-glass-different) · [Performance](#real-world-resource-footprint) · [Install & Usage](#installation--usage) · [1-Command Restore](#instant-windows-restore) · [Build from Source](#build-from-source)

</div>

---

<img src="docs/media/win-glass/home-live.png" width="100%" alt="Win Glass running live on Windows 11 with real DWM HostBackdropBrush Liquid Glass widgets, Smart Suggested Apps, squircle glass icons, and 4-way navigation">

> [!TIP]
> **Why Win Glass?** Unlike Electron or WebView2 desktop shells that easily consume 300–700 MB of RAM, **Win Glass** takes a distinct, performance-first direction built upon the open-source [Pilune](https://github.com/JunnDung/pilune) engine: delivering a full **Liquid Glass Desktop Home Screen, Continuous App Drawer, 19 Live System Widgets, and Smart Bar/Pill** rendered in **100% native Rust + Direct2D + `Windows.UI.Composition`**.

---

## What Makes Win Glass Different

### 1. True DWM Liquid Glass Desktop Home Screen
- **Hardware-Accelerated Frosted Glass (`HostBackdropBrush`):** Widgets, folders, and squircle app pedestals sample real-time Windows 11 DWM backdrop blur while keeping original native app icons crisp and unaltered inside a specular glass rim.
- **Clean Desktop Icon Management:** Automatically hides legacy Windows desktop clutter while active and safely restores native desktop icons the moment you exit or run `--restore`.
- **Zero Duplicate Clutter:** Smart deduplication automatically hides redundant page headers when `ClockLarge` or `WeatherCard` widgets are placed, and keeps your Home Dock distinct from apps already pinned on the Bar.

### 2. 19 Live Windows-Backed Widgets
Every widget connects to real Windows 11 system APIs and hardware states — zero static mockups:

<img src="docs/media/win-glass/widgets-showcase.png" width="100%" alt="Live Windows 11 widgets in Win Glass: Smart Suggested Apps, Drives & Recycle Bin, Live Network Graph, Volume Slider, Clipboard, Quick Snap OCR, and Bluetooth">

| Category | Integrated Widgets |
|---|---|
| **Quick Toggles (`1×1`)** | **1-Click RAM Clean**, **Lock PC**, **Wi-Fi**, **Bluetooth**, **Night Light**, **Screen Snap & OCR** |
| **Smart & Controls (`4×1`, `2×1`)** | **Suggested Apps** *(ranks real launch frequency, active windows & pins while demoting OEM bloatware)*, **Volume Card** *(with mouse-wheel control)*, **Focus Timer (Pomodoro)** |
| **System & Productivity (`2×2`, `4×2`)** | **Drives & Recycle Bin**, **Live Network Speed (↓/↑ sparkline)**, **Recent Clipboard**, **Media Player**, **Weather & AQI**, **Large Clock**, **Calendar & Lunar Date**, **Quick Notes**, **CPU/RAM/GPU Monitor**, **AI Coding Quotas** |

<img src="docs/media/win-glass/widget-picker.png" width="100%" alt="Win Glass Widget Picker with per-page duplicate prevention and instant add/remove">

### 3. Continuous App Drawer & Resizable Glass Folders
- **POCO / HyperOS-Style Continuous Grid:** Seamless multi-column app grid without awkward per-letter line breaks, paired with an instant **A–Z jump rail**, category tabs (*All, Social, Entertainment, Work, Tools*), icon color filtering, and accent-insensitive search.
- **Flexible `2×2` & `1×1` Glass Folders:** Group apps in edit mode, toggle folder sizes inline, rename, or batch-add apps with a single click.

<img src="docs/media/win-glass/app-drawer.png" width="100%" alt="Continuous App Drawer with high-contrast frosted glass backdrop, Suggested Apps bar, and A-Z quick rail">

### 4. 4-Way Navigation & Touch-Inspired Right-Click Menus
- **On-Screen + Keyboard Navigation:** Clickable Liquid Glass **`‹` `•` `›` `⌃` `⌄`** capsule for left/right page switching and up/down scrolling, alongside physical **`←` `→` `↑` `↓` `PageUp` `PageDown` `Esc`** keys and mouse wheel paging.
- **Right-Click = Mobile Long-Press:** Right-click anywhere on empty desktop space, an App, a Folder, or a Widget to open a cursor-positioned glass context menu (add widgets, enter edit mode, resize/unwrap folders, move items across pages, run as Admin, reveal file location, or uninstall).

### 5. Full Smart Bar, Dynamic Pill & Utility Suite
- **Taskbar & Center Pill:** Word-by-word synced lyrics (LRCLIB), inline notification replies, live window hover previews, and first-class Vietnamese IME indicator support (**UniKey, EVKey, OpenKey**).
- **Built-in Control Center, 30-item Clipboard History, Screenshot Annotation & OCR, 30-Day Task Manager, and Safe Disk Cleanup.**

---

## Real-World Resource Footprint

Designed so everyday laptops and resource-conscious PCs can enjoy a modern glass shell without lag:

| Metric | Measured Live on Windows 11 (`1920×1080`, 125% DPI) |
|---|---|
| **Total Private RAM** | **~71 MB** across all processes *(~66.5 MB main UI shell + two ~2.2 MB watchdog/space guards)* |
| **Standalone Executable** | **~24.6 MB** *(zero external runtimes — no `.NET`, `Node.js`, or `WebView2` required)* |
| **Config & Cache Disk Usage** | **~14 MB** *(30-day task history is strictly capped under 6 MB)* |
| **Idle CPU Usage** | **~0.0% – 0.1%** *(event-driven dirty rendering; zero background 60 FPS spin loops)* |
| **Fullscreen / Gaming Mode** | **Automatically suspends backdrop glass blur** and polls only sensors required by active widgets on the current page |
| **Graceful Hardware Fallbacks** | Runs cleanly on desktop PCs without Battery / Wi-Fi / Bluetooth, and automatically falls back to translucent surfaces if DWM transparency is disabled |

---

## Installation & Usage

### Option 1: Prebuilt Release (Recommended)
1. System requirement: **Windows 11 (x64)** (with translucent fallback support on Windows 10).
2. Download the latest installer or portable binary from [**Releases**](https://github.com/HoangHai27012005/Win-Glass/releases).
3. Launch the app — Win Glass automatically discovers your installed Start Menu / Taskbar apps to seed your Home Screen and **Suggested Apps** bar (no administrator privileges required).

> [!NOTE]
> **Seamless Config Compatibility:** Win Glass preserves the `%APPDATA%\Pilune` configuration directory and internal `pilune.exe` binary name so existing configurations, notes, custom layouts, and app-usage rankings carry over seamlessly without data loss.

### Instant Windows Restore
Restore the native Windows 11 Taskbar and Desktop icons at any time with a single PowerShell command:

```powershell
# Portable / local build:
.\pilune.exe --restore

# Installed copy:
& "$env:LOCALAPPDATA\Programs\Pilune\pilune.exe" --restore
```

*(A lightweight supervisor process also watches the shell — if it ever exits unexpectedly, native Windows desktop icons and taskbar are restored automatically).*

---

## Build from Source

Prerequisites:
- **Rust stable** (`x86_64-pc-windows-msvc`)
- **Visual Studio 2022 Build Tools** (*Desktop development with C++* workload + **Windows 11 SDK**)

```powershell
git clone https://github.com/HoangHai27012005/Win-Glass.git
cd Win-Glass

# Build optimized release binaries
cargo build --locked --release -p pilune -p pilune-clean

# Launch live
.\target\release\pilune.exe

# Stop and restore native Windows taskbar & desktop icons
.\target\release\pilune.exe --restore
```

To build the standalone user installer:
```powershell
.\tools\package.ps1
```

---

## Privacy & License

- **Offline-First & Zero Telemetry:** No account required and zero usage tracking. Optional network features (weather, lyrics, plugins) are documented transparently in [PRIVACY.md](PRIVACY.md) and [SECURITY.md](SECURITY.md).
- **License & Credits:** Licensed under [**GPL-3.0-or-later**](LICENSE). Win Glass is a customized fork focused on the **Liquid Glass Desktop Home Screen & lightweight performance optimization**, built on top of the open-source [Pilune](https://github.com/JunnDung/pilune) project and third-party crates listed in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

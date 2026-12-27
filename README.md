<div align="center">

<img src="docs/mockup/assets/pilune.svg" width="96" alt="">

# Pilune

**A fast, good-looking taskbar replacement for Windows 11, built for people who code.**

[![Build](https://github.com/JunnDung/pilune/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/JunnDung/pilune/actions/workflows/ci.yml)
[![License: GPL-3.0-or-later](https://img.shields.io/badge/license-GPL--3.0--or--later-e09a78)](LICENSE)
![Windows 11](https://img.shields.io/badge/Windows-11-2b7de9)
![Rust](https://img.shields.io/badge/Rust-stable-b7410e)
[![Good first issues](https://img.shields.io/github/issues/JunnDung/pilune/good%20first%20issue?label=good%20first%20issues&color=7057ff)](https://github.com/JunnDung/pilune/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22)

[Install](#install) · [Features](#features) · [Contribute](CONTRIBUTING.md) · [Plugins](docs/plugins.md) · [Tiếng Việt](README.vi.md)

</div>

<img src="docs/media/demo.webp" width="100%" alt="Pilune opening its main panel, agents, Start and Control Center">

> [!NOTE]
> Pilune is young. It runs on the maintainer's PC but has seen few other machines. Expect rough edges, and please [report them](https://github.com/JunnDung/pilune/issues/new/choose). One command brings the Windows taskbar back at any time.

## Why

The Windows taskbar shows which apps are open. Pilune also shows what you are doing: the song, the timer, the agent waiting for approval, the dev server on port 5173, how much of your AI limit is left. It is native Rust drawing through Direct2D and Windows.UI.Composition. There is no Electron and no web view.

On the development PC it used **16.5 MB** of private memory and **0.055 %** of the CPU while playing music with every widget group built in ([how it was measured](docs/do-hieu-nang.md), in Vietnamese).

## Features

Start a 15, 25, 50 or custom minute focus session from Focus, or click the moon beside a task for 25 minutes. In Settings → Apps, choose apps and domains to minimize during a session. The list starts empty. The pill can allow a distraction for five minutes. Focus shows seven days of activity and optional breaks of five minutes, or fifteen after four completed sessions in a day.

Join supported HTTPS meetings from Calendar. Change reminders in Calendar settings. Privacy can reset settings after a backup and optionally remove Pilune credentials.

Use Name from content in screenshot history. Automatic naming is off by default.

Resize or convert images from the shelf, clipboard preview or screenshot history. Open the output folder from the pill.

Add Teleprompter to the panel or open it from Shortcuts. Save a script, then use Space to pause, Left to restart and Up or Down to change speed.

| | |
|---|---|
| <img src="docs/media/music.jpg" alt="Music, with colors from the cover and live lyrics"><br>**Music, with colors from the cover and live lyrics** | <img src="docs/media/agents.jpg" alt="Coding agents, AI limits, ports and Git"><br>**Coding agents, AI limits, ports and Git** |
| <img src="docs/media/start.jpg" alt="Start with instant search"><br>**Start with instant search** | <img src="docs/media/control.jpg" alt="Control Center with sound per app"><br>**Control Center with sound per app** |
| <img src="docs/media/plugins.jpg" alt="29 plugins, one TOML file each"><br>**29 plugins, one TOML file each** | <img src="docs/media/switch.jpg" alt="Alt+Tab with previews and filtering"><br>**Alt+Tab with previews and filtering** |
| <img src="docs/media/widgets.jpg" alt="46 widgets, from weather to screen time"><br>**46 widgets, from weather to screen time** | <img src="docs/media/themes.jpg" alt="1,276 themes, or colors from your wallpaper"><br>**1,276 themes, or colors from your wallpaper** |

- **The pill** shows the clock, music, timers and notifications, and opens into a full panel on hover.
- **Your own system tray, Start and Control Center**, on every monitor, at the top or bottom edge.
- **Subscriptions** in Settings → Date and weather. Pick a service or enter a custom bill, a renewal date (DD/MM/YYYY) and an optional price. The pill reminds you at 9 am local time, by default three days ahead and on the due date. Current month and year totals stay separate by currency.
- **Mail** shows unread senders, subjects and dates. Add a mailbox under Settings → Date and weather → Mail. Gmail, iCloud and Yahoo support app passwords. Other accounts use automatic IMAP discovery. Microsoft and Google browser sign-in require [app registration](docs/dang-ky-dang-nhap.md) (Vietnamese).
- **29 plugins** for services such as Stripe, Vercel, Sentry, Linear, npm and crates.io. [Write one](docs/plugins.md) with a single TOML file.
- **English and Vietnamese**, switchable in Settings → Appearance.

Every image here is drawn by Pilune's own renderer from sample data. The [scene test](crates/app/tests/canh.rs) clicks real buttons to get there.

## Install

Pilune needs Windows 11 (x64). Get `Pilune-Setup.exe` from [Releases](https://github.com/JunnDung/pilune/releases), or [build it](#build-from-source). It installs for the current user without administrator rights. The installer is not code-signed yet, so SmartScreen may warn about an unknown publisher. Compare the SHA-256 on the release page first.

**To get the Windows taskbar back**, run this in PowerShell, or uninstall Pilune in Windows Settings → Apps:

```powershell
& "$env:LOCALAPPDATA\Programs\Pilune\pilune.exe" --restore
```

Pilune sends no telemetry. [PRIVACY.md](PRIVACY.md) lists every connection a feature can make, and [SECURITY.md](SECURITY.md) explains the optional administrator helper.

## Build from source

Install stable Rust (MSVC), Visual Studio Build Tools with *Desktop development with C++*, and the Windows SDK. Then:

```powershell
git clone https://github.com/JunnDung/pilune
cd pilune
cargo build --locked --release -p pilune -p pilune-clean
.\target\release\pilune.exe            # start
.\target\release\pilune.exe --restore  # stop and bring the taskbar back
```

`.\tools\dong-goi.ps1` builds the installer.

## Contributing

Bug reports from other PCs help most right now, especially with unusual monitors, scaling, laptops or Windows builds. If you want to write code, pick a [good first issue](https://github.com/JunnDung/pilune/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22), read [CONTRIBUTING.md](CONTRIBUTING.md) and see [how Pilune fits together](docs/architecture.md). Issues and pull requests are welcome in English or Vietnamese.

## License and credits

Pilune is [GPL-3.0-or-later](LICENSE). See [third-party notices](GIAY-PHEP.md) and [artwork credits](docs/mockup/assets/GIAY-PHEP.md). The painting is Thomas Cole's *View of Schroon Mountain* (1838), Cleveland Museum of Art, CC0. Product names and logos belong to their owners. They identify integrations and imply no affiliation or endorsement.

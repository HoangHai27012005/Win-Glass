# Pilune

[Tiếng Việt](README.vi.md) · [Contributing](CONTRIBUTING.md) · [Security](SECURITY.md)

Pilune is an experimental taskbar replacement for Windows 11, written in Rust. It combines an app launcher, window previews, a system tray and a central pill for the clock, music and timers. Optional widgets show system activity, Git projects and coding tool usage.

![Bar with sample music volume and pinned apps](docs/anh/bar.png)

![Day, month and year progress widget](docs/anh/progress.png)

Both images are rendered by tests with sample data and Vietnamese labels.

Choose a language in Settings → Appearance or set `ngon_ngu` under `[giao_dien]` to `"tu_dong"` (Windows), `"vi"` or `"en"`.

## Install and restore

Use a trusted build of `Pilune-Setup.exe` or build it below. Review the startup option before installing. Setup installs for the current user under `%LOCALAPPDATA%\Programs\Pilune`, adds a Start shortcut and launches Pilune. Starting Pilune hides the Windows taskbar. To stop it and restore the taskbar, run this in PowerShell:

```powershell
& "$env:LOCALAPPDATA\Programs\Pilune\pilune.exe" --restore
```

For a portable build, run `.\target\release\pilune.exe --restore` from the repository. Uninstall through Windows Settings → Apps → Installed apps. Removing saved settings and keys is optional.

## Administrator rights

Run Pilune as a normal user. Enabling the optional administrator helper prompts for UAC once. `pilune-clean.exe` installs `%ProgramFiles%\Pilune Helper\pilune-helper.exe` and registers the per-user task `Pilune Helper <SID>`. It can report Pilune shortcuts, bring windows forward, request that your own windows close and free up RAM. Force quit, privileged file deletion and startup changes request elevation separately. See [Security](SECURITY.md).

## What leaves the PC

Network activity depends on the features and accounts in use. Servers can see your IP address. Requests can include the following data.

- Weather and air quality send city queries or coordinates to Open-Meteo. Public IP lookup uses ipwho.is, latency checks ping 1.1.1.1, and exchange rates use the currency API on jsDelivr.
- Music lookup sends track, artist, album or duration to Apple Music/iTunes and LRCLIB. Wallpaper requests go to the Cleveland Museum of Art and Wallhaven, including their image hosts.
- News and calendars fetch configured RSS/Atom and ICS URLs. Mail connects to your IMAP server with account credentials. Site checks, web searches and downloads contact the selected destinations. Search terms go to the selected engine. Hyperdownload can receive download links and torrents locally.
- GitHub CLI requests pull requests and checks for repositories. Usage integrations invoke local tools such as Claude Code, Codex, Antigravity or T3 Code. Chat passes conversation content to the selected CLI or HTTPS API. Each tool may contact its own provider.
- Plugins send configured fields, API credentials and queries to their endpoints. Sign-in can contact OAuth providers, including Google. Bundled integrations include Stripe, Polar, Lemon Squeezy, Gumroad, Paddle, Dodo Payments, Shopify, Linear, Vercel, Sentry, Supabase, Resend, Plausible, DataFast, Dub, Instagram, X, Google Analytics, Search Console, YouTube, npm, crates.io, PyPI/PyPI Stats, LeetCode, DeepSeek, OpenRouter, CoinGecko and Twelve Data. Status checks query GitHub, Claude, OpenAI, Cloudflare, npm, Vercel and Supabase. Review [plugin definitions](crates/platform/plugin) before enabling them. Custom plugins can run commands or call MCP servers.

## Build from source

Use Windows 11, stable Rust (MSVC), Visual Studio Build Tools with Desktop development with C++, and the Windows SDK. In PowerShell at the repository root:

```powershell
cargo build --locked --release -p pilune -p pilune-clean
.\tools\dong-goi.ps1
```

The first command builds both executables in `target\release`. The script builds a bundled installer at `dong-goi\Pilune-Setup.exe`. Keep the helper beside the app for a portable build.

## Credits and license

See [third-party notices](GIAY-PHEP.md) and [mockup credits](docs/mockup/assets/GIAY-PHEP.md). Pilune is licensed under [GPL-3.0-or-later](LICENSE). Product names and logos, including Windows, GitHub, Claude and ChatGPT, belong to their respective owners. They identify integrations and do not imply affiliation or endorsement.

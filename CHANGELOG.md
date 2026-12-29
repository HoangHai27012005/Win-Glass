# Changelog

## 0.1.4 (2026-12-29)

- Significantly improved click responsiveness and idle CPU usage: 2-pass transparent-center `GlassRim`, removed full-screen backdrop glass & clip layers on Drawer/modals, keyed Drawer rows and letter anchors, `scroll_gen` short-circuit in `apply_frames`, fast corner scaling without layout pass in `decorate`, single-pass `recommended_apps(6)` without active-window churn, quantized music progress bar, async `Quotas::refresh` & `--probe` off the UI thread, cached `IVirtualDesktopManager`, and skipped Recycle Bin COM snapshots when unchanged.
- Fixed taskbar/dock overflow and stale pointer hover states: measured actual `pill_w` with `dock.labels`, reserved `Cluster::Status` space first, left 1.5px pill margin while keeping 1.65x zoom, guarded `dock_pointer` outside the Apps cluster, and cleared `self.dock` when launching an app/group/window.
- Fixed Home layout and settings preservation across restarts: prevented `seeded_fallback` from overwriting saved `[[home.pages]]`/`spots` when `Event::Installed` arrives after startup, logged TOML parse errors, flushed config on `WM_ENDSESSION`, and emitted `Event::Quit` before exiting in `ExitMode::GlobalStopped`.
- Fixed clicks and hand cursor on Edit Mode bottom toolbar buttons (`Wallpaper`, `Add app`, `Widgets`, `Settings`) and compact 1×1 folders by bubbling left-click and cursor checks from decorative `.hover(...)` children to their enclosing `.button(...)` ancestor.
- Added space-aware auto-placement for Home widgets and apps: when the current page is full, newly added widgets/apps automatically land on another page with room (or create a new page) and switch to it, rescuing any previously hidden unplaced entries; Widget Picker now shows the active page indicator.
- Added cross-page movement for widgets, apps, and folders: Edit Mode top page bar (`1..N`, `+`) with direct drag-and-drop onto page numbers or `+`, row-aligned left/right screen-edge drag drop zones, capacity-checked `MoveItemPage`, and right-click "Move to previous page" / "Move to next page" options.
- Polished Home Screen UX and navigation: added **Desktop Home screen** toggle in `Settings > Overview` with safe native icon sync, friendly empty pages with *Add widgets* / *Add apps* buttons, upgraded Widget Picker with live search, category filters, cross-page badges (`Page N`) and *Reset filters* empty state, click-to-open details across all 19 widgets including inline account pagination on AI Quotas, WCAG AA App Drawer contrast with *Reset filters* empty state, folder rename hint icon, *Unwrap* for all non-empty folders, and symmetric right-click context actions (*Bring forward / Send backward / Move to new page*).
- Packaging & repository hygiene: `tools/package.ps1` now emits both `Win-Glass-Setup.exe` and `Pilune-Setup.exe` (keeping `%APPDATA%\Pilune` and `pilune.exe` compatible), purged inline code/config comments workspace-wide (`undocumented_unsafe_blocks = "allow"`), and refreshed `README.md`, `README.vi.md`, and `README.en.md` with quick-start guide, FAQ, architecture overview, and build/test commands.

## 0.1.3 (2026-12-29)

- Fixed 1-click input language switching on the top bar: clicking the language badge immediately cycles to the next layout (`WM_INPUTLANGCHANGEREQUEST` with direct refresh and a spaced `Win+Space` fallback for UWP/TSF/elevated windows).
- Added free drag-and-drop repositioning for widgets, folders, and apps on the Home screen while in Edit mode, with a live drop-grid preview, hero-zone protection, smart swap/reflow on collisions, and persistent `spots` coordinates in config.
- Rebranded logo, installer, website, OG card, and docs to **Win Glass** (`https://hoanghai27012005.github.io/Win-Glass/`), while keeping `%APPDATA%\Pilune`, `pilune.exe`, and `Pilune-Setup.exe` compatible for existing installs and auto-updates.

## 0.1.2 (2026-12-28)

- The bar starts simple: Start, your apps and the status icons. Projects, PC usage, AI usage, GitHub and the wallpaper button are still in Settings > Bar > Widgets. If you never changed the old layout, you get the simple one too.
- The main panel starts with everyday tiles only. The coding ones are in Settings > Pill and notch.
- Clicking the input language on the bar switches it in every app, including Japanese and other input methods, and the label no longer lags one language behind.
- Moving the bar to the bottom gives the space at the top back even when something else still sits at the bottom, and space left behind by a bar that is gone is cleaned up.
- Settings opens on an Overview page: click a part of the miniature screen, or pick what you want to change, to go straight to its settings.
- Everything about the bar is on one page, split into Style and Widgets. Theme and text keeps only colors, text size, language and motion.
- Every settings page says in one line what it covers.

## 0.1.1 (2026-12-28)

- Settings has a Pill and notch page with the shape, position and hiding options first. Open it from the side list, by right-clicking the pill, by clicking the pill in the bar layout, or by searching for "notch".
- Bar position and language are no longer hidden under Advanced.
- Start shows the login name for accounts without a display name, and right-clicking the Windows button opens Pilune settings.
- The bar survives a moment without any display, such as locking a remote session.
- Startup apps on blocked or unreachable paths are no longer called missing, and missing air quality is no longer shown as good.
- Wi-Fi now explains blocked location access and links to Windows settings.
- Settings > About can copy system details and recent error codes for a bug report without sending anything.
- Game controllers show their battery: Xbox (four levels, or a percentage over Bluetooth), DualSense, DualShock 4, Switch Pro and Joy-Con.
- Device batteries can read standard HID reports and more Logitech peripherals, distinguish full from charging, and copy HID details for troubleshooting.
- The space of a bar or pill moved to the other edge is released again.
- The Sleep button works on PCs with Modern Standby, and the power buttons stay in place while asking to confirm.
- A bolt marks mice, keyboards and headphones that are charging.
- Vietnamese typing apps keep their own tray icon, and a newly installed one appears on the bar by itself.

## 0.1.0 (2026-12-28)

First version.

- Bar with app icons, window previews, its own system tray and 48 widgets, on every monitor. Drag items to reorder them, and right-click empty space for the quick menu.
- Pill with clock, music, timers, downloads, agents and the main panel. Scroll or drag between pages, and build your own.
- Windows notifications on the pill, with replies and app actions.
- Lyrics that light up word by word, and optional animated covers.
- Start with search, calculator and commands, Alt+Tab, window layouts and Control Center with Wi-Fi, Bluetooth, sound, displays and batteries.
- Clipboard history, screenshots with text recognition, a file shelf, file sorting and downloads.
- Focus sessions, calendar with meeting links, mail, subscriptions and a teleprompter.
- Task manager and cleanup tools.
- Coding agents, AI usage limits, dev ports, Docker, Git, GitHub, a drop-down terminal and AI chat.
- 29 plugins, 1,276 gallery themes and wallpapers for each display.
- English and Vietnamese.
- An installer that needs no administrator rights, updates from GitHub Releases checked by SHA-256, and an optional administrator helper.

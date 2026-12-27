# Changelog

## Unreleased

- Pilune appears as soon as you sign in. It starts from a logon task, because Windows 11 can hold back normal startup apps for more than a minute.
- Installed copies update themselves from GitHub Releases. The download is checked against its SHA-256 and installed the next time Pilune opens, or right away from Settings, About.
- The installer has a new look, shows each step and the version you are moving from, and reopens the existing copy if something goes wrong.
- Task Manager uses less CPU when the pointer moves between process rows.
- The README shows every feature group with a short animation, in English and Vietnamese.
- Sorting rules by type now create folders with English names when the interface is in English.
- Moving the mouse no longer wakes Pilune hundreds of times per second.
- Japanese combining marks now light up with their base characters in lyrics.
- Closing an older Pilune instance no longer restores Windows banners while its replacement is running.
- Wrapped lyrics stay visible when a single timing interval spans multiple lines.
- Selecting the current Settings page again keeps the option to undo a page reset.
- A replacement notification with different actions or a different sender now closes the previous reply form.
- Pilune leaves Windows banners and the recovery file untouched if the saved settings cannot be read.
- Settings now groups everyday controls into 11 sections. Music and lyrics and Notifications have their own pages. Search understands everyday phrases and opens advanced controls directly.
- Changed preferences are marked. Reset a page and undo it before leaving, without removing saved accounts or credentials.

- Expand notifications on the pill to reply, choose an option or use supported app actions. Calls, alarms and reminders stay visible. Windows banners remain enabled for alarms and apps with unsupported call controls.
- Notifications from registered apps appear on the pill. The Windows corner banner is hidden while Pilune runs, with its sound and history kept. Turn it off in Settings, Notifications.
- Lyrics light up word by word with a soft edge and a small lift, also for songs that only have line timing (word timing is estimated). The current line grows slightly.
- Clicking the pill opens lyrics when the song has them, and the first page for videos and songs without lyrics.
- Sharp album art now covers the whole lyrics page.
- Focus sessions now support tasks, optional breaks, local history and a seven-day chart. An opt-in block list minimizes distracting apps and browser windows during focus.
- Added meeting links and reminders, backed-up settings reset and optional credential removal.
- Name screenshots with local OCR and undo a history rename.
- Resize or convert images from the shelf, clipboard preview or screenshot history. Open the output folder from the pill.
- Added a local teleprompter with optional microphone level detection.
- Album art keeps its proportions at the top of the panel, fades into a dark tone from the cover and drifts slowly with the music when Apple has no motion artwork.
- Motion artwork needs about 16 MB of memory instead of 68 MB, starts faster and no longer wakes the GPU decoder.
- Added local subscription tracking, renewal and trial reminders, calendar logos and totals per currency.
- Playing music stays in the pill when a video starts in a browser or another app.
- Scrolling the wheel over the panel raises the next page from below. Dragging, arrow keys and page dots still slide sideways.
- Settings has a Wallpaper page with a preview of every display, the picture gallery and a file picker.
- Lyrics with damaged line breaks or singer tags on LRCLIB now read correctly. The music pill fits short titles and stays under 400 px.
- Battery levels of all connected devices in Control Center: Bluetooth, 2.4 GHz receivers and controllers. PCs without a battery no longer poll for one.
- Find, pair, connect and forget Bluetooth devices inside Control Center.
- Mail setup with optional Microsoft and Google browser sign-in, app password guidance and automatic IMAP discovery. Existing IMAP accounts keep their saved credentials.

## 0.1.0

First public version.

- Bar with app icons, window previews, system tray and 46 widgets, on every monitor
- Pill with clock, music, timers, notifications and the main panel
- Start with search, Alt+Tab, Control Center, clipboard history and Task Manager
- Coding agents, AI usage limits, dev ports, Docker, Git and GitHub
- 29 plugins and 1,276 themes
- English and Vietnamese
- Installer and an optional administrator helper

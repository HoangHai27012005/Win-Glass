# Write a plugin

A plugin is a folder with one `plugin.toml` in `%APPDATA%\Pilune\plugin\<name>\`. It can call a web API or run a command that prints JSON. Pilune draws the bar cluster and the card.

This one shows weekly npm downloads:

```toml
ten = "npm"                          # name
mo_ta = "Weekly downloads"           # description
nhom = "Viết code"                   # group in Settings
icon = "k-data-trending"             # built-in icon, or a PNG in the folder
nhip = 3600                          # seconds between reads, at least 30

[[o]]                                # a field the user fills in
khoa = "goi"
ten = "Package"
mac_dinh = "react"

[[hoi]]                              # a request; later ones can use earlier results
ten = "tuan"
url = "https://api.npmjs.org/downloads/range/last-month/{o.goi}"

[thanh]                              # what the bar shows
manh = [{ so = "{tuan.downloads[-7:].downloads|cong|gon}" }, { mo = "week" }]

[[the]]                              # blocks in the card, top to bottom
loai = "so_lon"
gia_tri = "{tuan.downloads[-7:].downloads|cong|gon}"
don_vi = "downloads this week"

[[the]]
loai = "bieu_do"
diem = "tuan.downloads.downloads"
```

Open Settings → Plugins → **Open plugins folder**, add the folder, press **Reload**, then add the plugin to the bar.

## Main keys

| Key | Meaning |
|---|---|
| `[[o]]` | Input field. `bi_mat = true` stores it in Windows Credential Manager. |
| `[[hoi]]` | HTTP request. `cach` is the method, `dau` the headers, `than` the body. |
| `lenh = ["python", "main.py"]` | Run a command instead of `[[hoi]]`. It prints JSON to stdout within 20 seconds. |
| `[thanh] manh` | Bar pieces: `so` number, `chu` text, `mo` dim text, `duong` line, `cot` columns, `vong` ring, `cham` dots. |
| `[[the]] loai` | Card block: `so_lon` big number, `dong` rows, `bieu_do` chart, `o_nhiet` heat map, `nut` buttons, `ghi_chu` note. |

Values use `{path|filter|filter}`. Common filters are `cong` (sum), `dem` (count), `gon` (short number), `tien:USD` (money), `phan_tram` (percent) and `luc` (relative time).

Requests may only use HTTPS or localhost, and only domains written in the file. Secrets never appear on the bar, in cards or in logs.

Bundled plugins are written in Vietnamese and translated by [`plugin-en.tsv`](../crates/core/src/plugin-en.tsv). Your own plugin can use any language.

The [full reference](plugin.md) covers every key and filter. It is in Vietnamese, and an English translation is a welcome contribution. The [29 bundled plugins](../crates/platform/plugin) are working examples.

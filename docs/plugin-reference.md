# Plugin reference

A plugin is a folder in `%APPDATA%\Pilune\plugin\<name>\` with a `plugin.toml` file, plus a `.png` icon if you draw your own. New to this? Start with [Write a plugin](plugins.md#write-a-plugin).

- `<name>` is the plugin's ID. If it matches a built-in widget, Pilune skips the plugin and writes a log entry.
- To put the plugin on the bar, turn it on in Settings, or add `<name>` to `[thanh] trai` (left) or `phai` (right) in `%APPDATA%\Pilune\config.toml`.
- A plugin runs while it is on the bar, while its card is open, or when you select **Check**. It stops while the PC is locked.
- **Check** calls the real data source, including commands in external plugins. Only try plugins you trust. A successful check shows the result and saves. After an error your draft stays on the page.

## `plugin.toml`

Keys are Vietnamese words without accents, the same as in `config.toml`. Values can use any language.

```toml
ten = "npm"                  # name
mo_ta = "Package downloads"  # description
nhom = "Viết code"           # group in Settings
icon = "i-node"              # a PNG in the plugin folder, or a built-in icon ("i-node", "k-globe", ...)
nhip = 3600                  # seconds between reads, at least 30 (default 300)
huong_dan = "https://…"      # optional page that explains how to get a key (http/https)

[[buoc]]                     # setup steps, numbered in this order; `link` is optional, fixed, HTTPS
chu = "Open npm and find the package you want to follow."
link = "https://www.npmjs.com/search"

[[buoc]]
chu = "Copy the package name into the field below."

[[o]]                        # a field the user fills in
khoa = "goi"                 # key
ten = "Package"              # label
goi_y = "react"              # placeholder
giai_thich = "The name at the top of the package page."
mac_dinh = "react"           # default
# bi_mat = true              # secret: stored in Windows Credential Manager
# khong_bat_buoc = true      # may be left empty
# la_ten_mien = true         # may be used as the domain in a url, for self-hosted services

[[hoi]]                      # requests run in order; later ones can use earlier results
ten = "tuan"
url = "https://api.npmjs.org/downloads/range/last-month/{o.goi}"
# cach = "POST"              # GET by default; also POST, PUT, PATCH, DELETE, HEAD
# dau = { Authorization = "Bearer {o.key}" }   # headers
# than = '{"query":"{o.goi}"}'                 # body
# neu = "{o.goi}"            # when empty, skip this request without an error
# cho_loi = true             # on error, leave the result empty and go on
# mang = "data"              # paging, up to 10 pages: the array to join
# con = "{trang.has_more}"   # there is another page unless this is empty, false or 0
# them = "&starting_after={trang.data[-1].id}" # added to the url; {trang_so} counts from 2

[thanh]                      # pieces on the bar; the icon is added for you
manh = [
  { so = "{tuan.downloads[-7:].downloads|cong|gon}" },
  { mo = "week" },
]

[[the]]                      # blocks in the card, top to bottom
loai = "so_lon"
gia_tri = "{tuan.downloads[-7:].downloads|cong|gon}"
don_vi = "downloads/week"
ghi_chu = "{o.goi}"
```

Plain fields are saved in `config.toml` under `[plugin.<name>]`. Fields with `bi_mat = true` go to Windows Credential Manager.

## Run a command (`lenh`)

Instead of `[[hoi]]`, a plugin can run a command that prints JSON to stdout:

```toml
ten = "My command"
lenh = ["python", "main.py"]
nhip = 60
```

- It runs in the plugin folder without a window, for at most 20 seconds and 1 MB of output. After that the whole process tree is stopped.
- Every `[[o]]` field, secrets included, is passed as an environment variable named `PILUNE_<KEY>`: upper case, with other characters replaced by `_`.
- Templates read the result as `{lenh.…}`.
- If the JSON has `thanh` (an array of pieces, or `{ "manh": [...] }`) or `the` (an array of blocks), Pilune uses it as is. Field names match `plugin.toml`, and `{…}` is not replaced.

## Templates: `{path|filter|…}`

- `{nay}` is the current time in Unix seconds and works everywhere. While paging there are also `{trang}`, the current response, and `{trang_so}`, the next page number, starting at `2`.
- A path follows keys (`a.b`), items (`[0]`, `[-1]`) and slices (`[a:b]`, `[-7:]`, `[:5]`). A key after an array takes that key from every item (`downloads[-7:].downloads`).
- In a `[[the]]` block with `lap`, write a key of the current item directly (`{name}`) or as `{muc.name}`. Other names are still looked up at the root.
- Missing data becomes an empty string.

| Filter | Result |
|---|---|
| `cong` | Sum of an array. |
| `dem` | Number of items, keys or characters. |
| `gon`, `gon:+` | Short number, such as 1.2K. `:+` adds a plus sign to positive numbers. |
| `so`, `so:2`, `so:+` | Number with separators, a fixed number of decimals, or a plus sign. |
| `tien:USD`, `tien:=path` | Money. `=` reads the currency from the data, as in `tien:=thu.data[0].currency`. |
| `xu:USD`, `xu:=path` | Money given in the smallest unit, such as cents. Currencies without decimals (`VND`, `JPY`, `KRW`, `CLP`, …) are not divided. |
| `phan_tram`, `phan_tram:+` | Percent, optionally with a plus sign. |
| `chia:100`, `chia:=path` | Divide. |
| `cong_them:10`, `tru:10`, `nhan_voi:100` | Add, subtract, multiply. Each also accepts `=path`. |
| `dao` | Reverse an array. |
| `phang` | Flatten an array of arrays. |
| `giay` | Seconds as `2:14`. |
| `hoa` | Upper case. |
| `url` | Percent-encode everything outside RFC 3986 unreserved characters. |
| `luc` | ISO 8601 or Unix time as relative time, such as “5 min ago”. |
| `ngay`, `ngay:nam` | Date as `25/12` or `25/12/2026`. |
| `lui:30` | The time 30 days earlier, in Unix seconds: `{nay\|lui:30}`. |
| `iso`, `iso:ngay` | RFC 3339 in UTC, or a local `YYYY-MM-DD` date. |
| `theo_ngay:<time key>:<number key>:<days>` | Group by local day into an array of exactly that many days, today last. Keys can be nested. An empty number key counts items. For an object `{"<Unix seconds>": number}` write `theo_ngay:::365`. |
| `loc:<key>=<value>`, `loc:<key>!=<value>` | Filter an array. Separate several values with `/`: `loc:status=paid/succeeded`. |
| `json` | Parse a JSON string. |
| `doi:none=tot,minor=canh_bao,*=xau` | Replace a value from a table. `*=` covers the rest, missing data included. |
| `phan:<path>` | Divide by the largest number in that array, giving 0 to 1. |
| `cat:40` | Cut text longer than 40 characters and add `…`. |
| `hoac:text` | Text to use when the value is empty. |
| `dau` | Color name from the sign: `tot` above 0, `xau` below 0, `mo` at 0. |

Strings that hold numbers, such as `"345.67"`, count as numbers in filters and charts.

## Several pages

Add `mang`, `con` and `them` to a request to join up to 10 pages:

```toml
[[hoi]]
ten = "thu"
url = "https://api.stripe.com/v1/charges?created[gte]={nay|lui:30}&limit=100"
dau = { Authorization = "Bearer {o.key}" }
mang = "data"
con = "{trang.has_more}"
them = "&starting_after={trang.data[-1].id}"
```

Later pages keep the first page's domain and redirect rules. Reading stops when `con` is empty, `false` or `0`, when the array is empty, or after 10 pages.

## Remember a number each day (`[[nho]]`)

For services that only report the current number, such as followers:

```toml
[[nho]]
ten = "theo_doi"
gia_tri = "{u.followers_count}"
```

- After each read Pilune saves today's number, up to 90 days, in `%LOCALAPPDATA%\Pilune\plugin-nho\<name>.json`.
- Templates read it as `nho.theo_doi`, an array of `{ngay, so}` with the oldest first. `diem = "nho.theo_doi.so"` draws a chart, and `{nho.theo_doi[-1].so|tru:=nho.theo_doi[0].so|so:+}` shows the change.
- Changing a field, such as the account, clears the history. Secrets and `{google.token}` are not allowed here.

## Google service accounts (`[google]`)

```toml
[[o]]
khoa = "khoa_json"
ten = "Google service account JSON"
bi_mat = true

[google]
khoa = "khoa_json"
quyen = ["https://www.googleapis.com/auth/webmasters.readonly"]   # scopes
```

- The field must have `bi_mat = true`. The user pastes the JSON or a path to it. Pilune reads the file once and keeps only `client_email` and `private_key`, because Credential Manager allows 2,560 bytes per entry.
- Pilune signs an RS256 JWT with Windows CNG and exchanges it at `https://oauth2.googleapis.com/token` only. The `token_uri` in the file is ignored. The token stays in memory until 5 minutes before it expires.
- Use `{google.token}` in `dau`, `than` or `url` of a request.

## Bar pieces (`[thanh] manh`)

Each piece is an inline table. Add `neu = "{…}"` to hide it when the value is empty.

| Piece | Shows |
|---|---|
| `{ so = "…" }` | Number with rolling digits. |
| `{ chu = "…", mau = "…" }` | Text, optionally colored. |
| `{ mo = "…" }` | Dim text. |
| `{ icon = "i-node" }` | Extra icon. |
| `{ thanh = "0.6" }`, `{ vong = "0.75" }` | Progress bar or ring, 0 to 1. |
| `{ duong = "path", mau = "…" }` | Small line chart. |
| `{ cot = "path" }` | Small columns, starting at 0. |
| `{ cham = ["tot", "canh_bao", "xau"] }` | Status dots. |

Colors for `mau`: `tot` good, `canh_bao` warning, `xau` bad, `nhan` accent, `mo` dim. Leave it out for normal text.

## Card blocks (`[[the]]`)

Every block accepts `neu = "{…}"` and is hidden when the value is empty.

| `loai` | Keys |
|---|---|
| `so_lon` (big number) | `gia_tri`, `don_vi` (unit), `ghi_chu` (note), and one of `icon`, `vong` (ring, with `vong_chu` for its text), `vach` (0 to 4 bars), `cung` (arc, 0 to 1). |
| `o_nho` (tiles) | `muc = [{ gia_tri = "…", nhan = "…", ghi_chu = "…" }]`, where `nhan` is the label. |
| `ten_phan` (heading) | `ten`. |
| `dong` (rows) | Repeat over an array with `lap = "path"` and `toi_da = 6`, or list fixed rows in `muc`. Row keys: `tieu_de` (title), `phu` (subtitle), `gia_tri`, `mau`, `icon`, `duong` (line), `thanh` (bar at the end, 0 to 1), `thanh_duoi` (bar below, 0 to 1), `bam` (link to open), `chep` (text to copy), `mo` (dim). |
| `bieu_do` (chart) | `diem = "path"`, `cot = true` for columns, `nhan = ["…", "…"]` for labels. |
| `o_nhiet` (heat map) | `ngay = "path"`, an array of whole numbers per day, today last. |
| `ghi_chu` (note) | `chu`. |
| `nut` (buttons) | `muc = [{ ten = "…", url = "https://…", chinh = true }, { ten = "…", chep = "…" }]`. At most one `chinh = true` (main button) per card. |

## Safety rules

- Requests must use `https://` or `http://localhost`.
- The domain in `url` must be written in `plugin.toml`, or come from a field with `la_ten_mien = true` that is not a secret.
- Secrets and `{google.token}` are allowed only in `dau`, `than` and `url`, never on the bar, in the card or in `[[nho]]`. Commands receive secrets through environment variables, never through arguments.
- A request that carries a secret does not follow redirects to another domain.
- `bam` and button `url` accept only `http://` and `https://`.
- Errors and logs contain the plugin name and a short reason, never keys or full addresses. After an error the last good result stays, and the wait before the next read doubles, up to 1 hour.

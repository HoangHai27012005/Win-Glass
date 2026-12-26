# Viết plugin cho Pilune

Mỗi plugin là một thư mục trong `%APPDATA%\Pilune\plugin\<tên>\` chứa file `plugin.toml` (và ảnh icon `.png` nếu tự vẽ).

- `<tên>` là mã của plugin (`Plugin::id`). Nếu trùng tên một tiện ích có sẵn thì Pilune bỏ qua và ghi nhật ký.
- Để đặt plugin lên thanh, thêm `<tên>` vào `[thanh] trai` hoặc `phai` trong `%APPDATA%\Pilune\config.toml`, hoặc bật trong cửa sổ Cài đặt.
- Plugin chạy khi nằm trên thanh, đang mở thẻ hoặc khi bạn bấm **Kiểm tra**. Khi khoá máy thì dừng.
- **Kiểm tra** gọi nguồn dữ liệu thật, kể cả lệnh của plugin ngoài. Chỉ thử plugin bạn tin cậy. Pilune hiển thị kết quả và tự lưu khi thành công. Nếu lỗi, bản nháp còn trong trang để bạn sửa.
- Mỗi mục `[[buoc]]` là một câu hướng dẫn, có thể kèm `link` HTTPS cố định. Pilune đánh số theo thứ tự khai báo. Plugin cũ có thể bỏ qua các mục này.

## Cấu trúc `plugin.toml`

Mọi khoá viết bằng tiếng Việt không dấu, cùng nếp với `config.toml`:

```toml
ten = "npm"
mo_ta = "Lượt tải của một gói"
nhom = "Viết code"
icon = "i-node"              # tên PNG trong thư mục plugin (vd "icon.png"), hoặc tên icon có sẵn ("i-node", "k-globe", ...)
nhip = 3600                  # giây giữa các lần đọc, tối thiểu 30 (mặc định 300)
huong_dan = "https://…"      # trang hướng dẫn lấy khoá (chỉ http/https), không bắt buộc

[[buoc]]
chu = "Mở npm rồi tìm gói bạn muốn theo dõi."
link = "https://www.npmjs.com/search"

[[buoc]]
chu = "Chép tên gói vào ô dưới."

[[o]]                        # ô người dùng điền
khoa = "goi"
ten = "Tên gói"
goi_y = "react"
giai_thich = "Tên ở đầu trang gói trên npm."
mac_dinh = "react"
# bi_mat = true              # cất trong Windows Credential Manager
# khong_bat_buoc = true      # cho phép bỏ trống
# la_ten_mien = true         # cho phép dùng làm tên miền trong url (vd dịch vụ tự dựng)

[[hoi]]                      # hỏi mạng lần lượt; bước sau dùng được kết quả bước trước
ten = "tuan"
url = "https://api.npmjs.org/downloads/range/last-month/{o.goi}"
# cach = "POST"              # mặc định GET; hỗ trợ GET, POST, PUT, PATCH, DELETE, HEAD
# dau = { Authorization = "Bearer {o.key}" }
# than = '{"query":"{o.goi}"}'
# neu = "{o.goi}"            # rỗng thì bỏ qua bước này, không tính là lỗi
# cho_loi = true             # lỗi thì để trống kết quả bước này và chạy tiếp bước sau
# mang = "data"              # hỏi nhiều trang (tối đa 10): mảng cần nối
# con = "{trang.has_more}"   # còn trang khi khác rỗng, khác false và khác 0
# them = "&starting_after={trang.data[-1].id}" # nối vào url; có {trang_so} từ 2

[thanh]                      # các mảnh hiện trên thanh (không cần thêm icon, giao diện tự đặt)
manh = [
  { so = "{tuan.downloads[-7:].downloads|cong|gon}" },
  { mo = "tuần" },
]

[[the]]                      # các khối trong thẻ, từ trên xuống
loai = "so_lon"
gia_tri = "{tuan.downloads[-7:].downloads|cong|gon}"
don_vi = "lượt/tuần"
ghi_chu = "{o.goi}"
```

Giá trị các ô không bí mật nằm trong `config.toml` tại `[plugin.<tên>] <khoa> = "..."`. Ô có `bi_mat = true` nằm trong Windows Credential Manager.

## Nguồn bằng lệnh ngoài (`lenh`)

Thay cho `[[hoi]]`, có thể chạy một lệnh in JSON ra stdout:

```toml
ten = "Lệnh riêng"
lenh = ["python", "main.py"]
nhip = 60
```

- Lệnh chạy trong thư mục của plugin, không hiện cửa sổ, tối đa 20 giây và 1 MB stdout. Quá giờ thì cả cây tiến trình bị dừng.
- Mọi ô `[[o]]` (gồm cả ô bí mật) được truyền qua biến môi trường `PILUNE_<KHOA>` (viết hoa, ký tự khác chữ/số đổi thành `_`).
- Kết quả JSON được đặt tên là `lenh` để dùng trong mẫu `{lenh.…}`.
- Nếu JSON trả về có sẵn khoá `thanh` (mảng mảnh hoặc `{ "manh": [...] }`) hoặc `the` (mảng khối), Pilune dùng thẳng với cùng tên trường như `plugin.toml` (các chuỗi dùng nguyên văn, không thay `{…}`).

## Mẫu và bộ lọc `{đường.dẫn|bộ lọc|…}`

- Biến dựng sẵn: `{nay}` là thời điểm hiện tại (giây Unix), dùng được cả trong `[[hoi]]`, `[thanh]` và `[[the]]`. Khi hỏi nhiều trang, có thêm `{trang}` (phản hồi trang hiện tại) và `{trang_so}` (số trang kế tiếp, bắt đầu từ `2`).
- Đi theo khoá (`a.b`), phần tử mảng (`[0]`, `[-1]`), cắt mảng (`[a:b]`, `[-7:]`, `[:5]`), và lấy một khoá của mọi phần tử trong mảng (`downloads[-7:].downloads`).
- Trong `[[the]]` có `lap`, viết trực tiếp tên khoá của phần tử hiện tại (`{name}`) hoặc `{muc.name}`; khoá khác vẫn tra ở gốc (`{o.goi}`, `{tuan.…}`).
- Dữ liệu thiếu trả về chuỗi rỗng, không làm sập plugin.
- Các bộ lọc:
  - `cong`: tổng các số trong mảng.
  - `dem`: số phần tử mảng, khoá của đối tượng, hoặc ký tự chuỗi.
  - `gon`: số gọn tiếng Việt (`1,2 N`, `3,4 Tr`, `5 T`), `gon:+` thì có dấu cộng khi dương.
  - `so` / `so:2` / `so:+`: định dạng số có dấu chấm nghìn, phẩy thập phân (cố định số chữ số thập phân nếu có `:n`, thêm dấu `+` nếu có `:+`).
  - `tien:USD` / `tien:=đường.dẫn`: định dạng tiền tệ (`USD`, `EUR`, `GBP`, `JPY`, `VND`, hoặc mã khác); dấu `=` ở đầu lấy mã tiền từ dữ liệu (vd `tien:=thu.data[0].currency`).
  - `xu:USD` / `xu:=đường.dẫn`: số tính theo đơn vị nhỏ nhất (vd cent của Stripe), chia 100 rồi định dạng; riêng tiền không có số lẻ (`VND`, `JPY`, `KRW`, `CLP`, …) thì không chia.
  - `phan_tram`: định dạng phần trăm (`2,3%`, `-0,8%`), `phan_tram:+` thì có dấu cộng khi tăng.
  - `chia:100` / `chia:=đường.dẫn`: chia cho một số hoặc giá trị từ dữ liệu.
  - `tru:10` / `tru:=đường.dẫn`, `cong_them:10` / `cong_them:=đường.dẫn`, `nhan_voi:100` / `nhan_voi:=đường.dẫn`: cộng, trừ, nhân với số hoặc giá trị từ dữ liệu. Chuỗi chứa số (vd `"345.67"`) được tính như số ở mọi bộ lọc số và mảng biểu đồ.
  - `dao`: đảo ngược thứ tự mảng.
  - `phang`: gộp mảng của các mảng thành một mảng.
  - `giay`: đổi số giây thành `2:14`.
  - `hoa`: chuyển thành chữ in hoa.
  - `url`: mã hoá phần trăm toàn bộ ký tự ngoài nhóm RFC 3986 không dành riêng (dùng cho một đoạn đường dẫn hoặc tham số như địa chỉ Search Console).
  - `luc`: đổi chuỗi ISO-8601 hoặc giây/mili giây Unix thành thời gian tương đối (`"5 phút trước"`, `"hôm qua"`).
  - `ngay` / `ngay:nam`: đổi ISO-8601 hoặc Unix thành `"25/12"` hoặc `"25/12/2026"`.
  - `lui:30`: lùi 30 ngày từ một mốc giờ (ra giây Unix, vd `{nay|lui:30}`).
  - `iso` / `iso:ngay`: đổi mốc giờ thành RFC 3339 UTC (`2026-12-25T03:00:00Z`) hoặc ngày `YYYY-MM-DD` theo giờ máy (`iso:ngay`).
  - `theo_ngay:<khoá giờ>:<khoá số>:<số ngày>`: gom theo từng ngày (giờ máy) thành mảng dài đúng `<số ngày>` với phần tử cuối là hôm nay; khoá có thể nhiều tầng (`attributes.created_at`), bỏ trống khoá số để đếm; dùng được cả trên đối tượng `{"<giây Unix>": số}` (viết `theo_ngay:::365`).
  - `loc:<khoá>=<giá trị>` / `loc:<khoá>!=<giá trị>`: lọc mảng theo giá trị (nhiều giá trị cách nhau bằng `/`, vd `loc:status=paid/succeeded`).
  - `json`: tách chuỗi JSON thành đối tượng hoặc mảng để đi tiếp.
  - `doi:none=tot,minor=canh_bao,*=xau`: đổi giá trị theo bảng ánh xạ (`*=` cho phần còn lại, kể cả khi thiếu dữ liệu).
  - `phan:<đường.dẫn>`: chia cho số lớn nhất của mảng ở đường dẫn gốc (ra 0..1, dùng cho `thanh` hoặc `thanh_duoi`).
  - `cat:40`: cắt chữ dài quá 40 ký tự kèm dấu `…`.
  - `hoac:chữ thay thế`: dùng chữ thay thế khi giá trị trống hoặc thiếu.
  - `dau`: đổi số thành tên màu theo dấu (`tot` khi `> 0`, `xau` khi `< 0`, `mo` khi `= 0`), dùng cho trường `mau`.

## Hỏi nhiều trang (`[[hoi]]`)

Thêm `mang`, `con` và `them` vào một bước `[[hoi]]` để tự động nối tối đa 10 trang:

```toml
[[hoi]]
ten = "thu"
url = "https://api.stripe.com/v1/charges?created[gte]={nay|lui:30}&limit=100"
dau = { Authorization = "Bearer {o.key}" }
mang = "data"
con = "{trang.has_more}"
them = "&starting_after={trang.data[-1].id}"
```

Mỗi trang kế tiếp giữ nguyên tên miền và chính sách chuyển hướng an toàn của trang đầu; dừng khi `con` trống / `false` / `0`, mảng rỗng, hoặc đủ 10 trang.

## Nhớ một số mỗi ngày (`[[nho]]`)

Dùng cho dịch vụ chỉ trả về con số hiện tại mà không có lịch sử (như người theo dõi trên X, Instagram):

```toml
[[nho]]
ten = "theo_doi"
gia_tri = "{u.followers_count}"
```

- Mỗi lần đọc xong, Pilune ghi con số của hôm nay (ghi đè trong cùng ngày theo giờ máy), giữ tối đa 90 ngày trong `%LOCALAPPDATA%\Pilune\plugin-nho\<tên>.json` ở luồng nền.
- Dùng trong mẫu qua `nho.theo_doi` (mảng `{ngay, so}`, cũ nhất trước), ví dụ `diem = "nho.theo_doi.so"` để vẽ biểu đồ và `{nho.theo_doi[-1].so|tru:=nho.theo_doi[0].so|so:+}` để tính chênh lệch.
- Đổi ô nhập (đổi tài khoản) thì lịch sử cũ tự bị bỏ. Không được đưa ô bí mật hoặc `{google.token}` vào `[[nho]]`.

## Đăng nhập Google bằng tài khoản dịch vụ (`[google]`)

```toml
[[o]]
khoa = "khoa_json"
ten = "Khoá JSON của tài khoản dịch vụ Google"
bi_mat = true

[google]
khoa = "khoa_json"
quyen = ["https://www.googleapis.com/auth/webmasters.readonly"]
```

- Ô `khoa_json` phải có `bi_mat = true`. Người dùng dán cả nội dung file JSON của Google Cloud hoặc đường dẫn tới file (Pilune đọc file một lần rồi cất nội dung).
- Vì Windows Credential Manager giới hạn 2.560 byte mỗi mục, Pilune chỉ cất `client_email` và `private_key`, và báo lỗi rõ nếu vượt giới hạn.
- Pilune ký JWT RS256 bằng CNG từ khoá PEM PKCS#8, đổi lấy access token tại đúng `https://oauth2.googleapis.com/token` (không tin `token_uri` trong file JSON), giữ token trong RAM tới trước hạn 5 phút.
- Dùng `{google.token}` trong `dau`, `than`, `url` của `[[hoi]]`. Khoá và token không ra log, không ra thanh hay thẻ, và chỉ gửi tới tên miền khai trong `plugin.toml`.

Tên màu hỗ trợ ở `mau`: `tot`, `canh_bao`, `xau`, `nhan`, `mo` (mặc định là chữ sáng thường).

## Mảnh trên thanh (`[thanh] manh`)

Mỗi phần tử trong `manh` là một bảng inline (thêm `neu = "{…}"` để ẩn khi trống):

- `{ so = "…" }`: số trượt chữ số khi đổi.
- `{ chu = "…", mau = "…" }`: chữ có màu.
- `{ mo = "…" }`: chữ mờ.
- `{ icon = "i-node" }`: icon phụ.
- `{ thanh = "0.6" }`, `{ vong = "0.75" }`: thanh tiến độ hoặc vòng (0 tới 1).
- `{ duong = "đường.dẫn", mau = "…" }`: đường nhỏ.
- `{ cot = "đường.dẫn" }`: cột nhỏ (giữ đáy ở 0).
- `{ cham = ["tot", "canh_bao", "xau"] }`: hàng chấm trạng thái.

## Khối trong thẻ (`[[the]]`)

Mọi khối đều nhận `neu = "{…}"`; nếu biểu thức ra chuỗi trống thì khối bị ẩn.

- `so_lon`: `gia_tri`, `don_vi`, `ghi_chu`, cùng một trong `icon`, `vong` (+ `vong_chu`), `vach` (0..4), `cung` (0..1).
- `o_nho`: `muc = [{ gia_tri = "…", nhan = "…", ghi_chu = "…" }]`.
- `ten_phan`: `ten = "…"`.
- `dong`:
  - Lặp theo mảng: `lap = "đường.dẫn"`, `toi_da = 6`, cùng `tieu_de`, `phu`, `gia_tri`, `mau`, `icon`, `duong` (đường nhỏ), `thanh` (0..1 ở cuối dòng), `thanh_duoi` (0..1 dưới dòng), `bam = "https://…"`, `chep = "…"`, `mo = true`.
  - Tĩnh: dùng `muc = [{ tieu_de = "…", gia_tri = "…", … }]`.
- `bieu_do`: `diem = "đường.dẫn"` (hoặc mảng số trong JSON trực tiếp), `cot = true|false` (mặc định đường; tự đưa về 0..1, giữ đáy ở 0 khi là cột), `nhan = ["…", "…"]`.
- `o_nhiet`: `ngay = "đường.dẫn"` (mảng số nguyên theo ngày, phần tử cuối là hôm nay).
- `ghi_chu`: `chu = "…"`.
- `nut`: `muc = [{ ten = "…", url = "https://…", chinh = true }, { ten = "…", chep = "…" }]`. Mỗi thẻ tối đa một nút `chinh = true`.

## An toàn

- `[[hoi]]` chỉ cho phép `https://` hoặc `http://localhost`.
- Tên miền trong `url` phải viết sẵn trong `plugin.toml`, trừ ô có `la_ten_mien = true` (và không phải `bi_mat`).
- Ô `bi_mat = true` và `{google.token}` chỉ được đặt trong `dau`, `than`, `url` (hoặc biến môi trường của `lenh` đối với ô bí mật), không được hiện trong `[thanh]`, `[[the]]`, `[[nho]]`, đối số `lenh`, lỗi hay nhật ký.
- Yêu cầu có gắn ô bí mật sẽ không đi theo chuyển hướng sang tên miền khác.
- `bam` và `nut.url` chỉ nhận địa chỉ `http://` và `https://`.
- Lỗi hiển thị và nhật ký chỉ ghi tên plugin và lý do ngắn, không chứa khoá hay địa chỉ đầy đủ. Khi lỗi, mặt cũ được giữ lại và lần hỏi tiếp theo giãn gấp đôi (tối đa 1 giờ).

# Đo hiệu năng

Mục tiêu nằm ở mục 9.1 của [bản thiết kế](superpowers/specs/2026-12-24-pilune-design.md). Máy đo: hai màn hình 1920×1080, 16 luồng, 16 GB RAM, Windows 11 26300.

Đo bằng `powershell -File tools\do.ps1` với bản release. CPU tính theo phần trăm cả máy. Dòng có người chạm máy trong lúc đo thì số của `dwm.exe` không dùng được, vì thao tác của người đó cũng làm nó tăng.

| Ngày | Commit | RAM riêng | Commit bộ nhớ | CPU Pilune | `dwm.exe` tăng | Cảnh |
|---|---|---|---|---|---|---|
| 24/12/2026 | 35d6406 | 15,2 MB | 23,2 MB | 0,33% | không dùng được | Đang phát nhạc, có người dùng máy. Sóng nhạc còn phải tô lại từng cột |
| 24/12/2026 | 1464628 | 10,4 MB | 27,7 MB | 0,04% | chưa đo | Đủ mọi phần của Đợt 1, 2, 3. Bản chạy thật có ẩn taskbar, không ai chạm máy, đo 30 giây từ giờ CPU của từng luồng |
| 25/12/2026 | 02c9860 | 16,5 MB | 23,8 MB | 0,055% | chưa đo | Đủ Đợt 4: 39 tiện ích, 25 plugin. Bản chạy thật có ẩn taskbar, đang phát nhạc, đo 30 giây |

Số đo khác, bản chạy thật có ẩn taskbar:

| Mục | Mục tiêu | Đo được 24/12/2026 |
|---|---|---|
| Bản canh chừng | dưới 3 MB | 1,4 MB, ngày 25/12 là 1,3 MB |
| Tắt đột ngột rồi taskbar hiện lại | dưới 3 giây | 0,23 giây |
| Thanh tự mở lại | | 2,2 giây |
| Mở mọi trang và thẻ hai lượt, đóng 15 giây, so với lúc đầu | chênh không quá 5 MB | không tăng (−0,8 MB RAM riêng, −2,8 MB commit). Đợt 3 có thêm thẻ hình nền: −1,5 MB và −2,1 MB |

## Bộ nhớ sau khi mở hết mọi trang

Đo bằng `pilune.exe --bar --khong-an-taskbar --check`, commit bộ nhớ sau khi mở mọi trang, thẻ và cả cửa sổ Cài đặt hai lượt rồi nghỉ.

| Commit | Trước | Sau |
|---|---|---|
| b31575b | 69,0 MB | 42,6 MB |

Ba nguyên nhân, tìm bằng cách đo từng chặng rồi xem kích thước từng khối trong heap:

- Hẹn trả bộ nhớ 15 giây bị lùi mỗi lần có mặt vẽ mới. Thanh đổi con số mỗi giây, nên lần dọn chưa bao giờ chạy.
- Mỗi dòng chữ đã dựng giữ chừng 37 KB, nhớ tới 256 dòng dù thẻ đã đóng.
- Heap kiểu cũ của Windows giữ lại trang trống. `pilune.manifest` bật heap kiểu mới, trả trang trống về máy.

Đừng gọi `ID2D1Device::ClearResources` để dọn thêm: lần vẽ sau nó tạo lại gấp ba, commit vọt từ 57 lên 87 MB.

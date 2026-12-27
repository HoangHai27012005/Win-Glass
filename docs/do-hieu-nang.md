# Đo hiệu năng

Máy đo: hai màn hình 1920×1080, 16 luồng, 16 GB RAM, Windows 11 26300.

Đo bằng `powershell -File tools\do.ps1` với bản release. CPU tính theo phần trăm cả máy. Dòng có người chạm máy trong lúc đo thì số của `dwm.exe` không dùng được, vì thao tác của người đó cũng làm nó tăng.

| Ngày | Commit | RAM riêng | Commit bộ nhớ | CPU Pilune | `dwm.exe` tăng | Cảnh |
|---|---|---|---|---|---|---|
| 24/12/2026 | 35d6406 | 15,2 MB | 23,2 MB | 0,33% | không dùng được | Đang phát nhạc, có người dùng máy. Sóng nhạc còn phải tô lại từng cột |
| 24/12/2026 | 1464628 | 10,4 MB | 27,7 MB | 0,04% | chưa đo | Đủ mọi phần của Đợt 1, 2, 3. Bản chạy thật có ẩn taskbar, không ai chạm máy, đo 30 giây từ giờ CPU của từng luồng |
| 25/12/2026 | 02c9860 | 16,5 MB | 23,8 MB | 0,055% | chưa đo | Đủ Đợt 4: 39 tiện ích, 25 plugin. Bản chạy thật có ẩn taskbar, đang phát nhạc, đo 30 giây |
| 28/12/2026 | 85c1da3 | 35 → 45–47 MB | chưa đo | 0,1% | chưa đo | Bản chạy thật có ẩn taskbar, trong lúc máy được dùng, không kiểm soát người dùng làm gì. RAM lúc 6 phút và lúc 70 phút sau khi mở. CPU đo trong 60 giây (0,92 giây CPU, 16 luồng). Tính cả 71 phút là 0,27% |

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

## Đợt 6, đo từng cửa sổ trên desktop ẩn (27/12/2026)

Dùng bản dev, không debug info, không incremental, hai luồng biên dịch, ưu tiên thấp. Bộ nhớ riêng ở đây là PrivateUsage theo KiB (1 KiB = 1.024 byte). Không ép Windows thu hồi bộ nhớ. Đếm toàn bộ luồng và handle của tiến trình thử, kể cả thư viện Windows. Mỗi chế độ chạy trong tiến trình mới.

### Đọc số liệu của bản đang chạy

Đọc thụ động một lần, không bật hay tắt Pilune. Các tiến trình không cùng lúc với bốn mẫu log cũ.

| Tiến trình | Việc làm | Byte riêng | Handle | Luồng |
|---|---|---:|---:|---:|
| Không tham số | Canh tiến trình thanh, phục hồi taskbar khi có sự cố | 2.220.032 | 183 | 2 |
| `--giu-cho` | Giữ vùng AppBar với Explorer | 2.277.376 | 172 | 2 |
| `--bar` | Thanh, cửa sổ, thu thập dữ liệu và vẽ | 40.898.560 | 855 | 44 |

Trong hai mẫu `[ram]` đầu và cuối đợt tăng, bộ nhớ riêng đi từ 47.230.976 lên 82.219.008 byte, handle 959 → 1.306, GDI 50 → 54, USER 68 → 69. Heap mặc định tăng 17.801.127 byte đang dùng, 24.027.136 byte đã commit. Các lớp ảnh tăng 2.332 byte, ảnh clipboard gốc tăng 2.253.118 byte, bộ đếm chữ tăng 6.524 byte. Không cộng các cột heap với ảnh vì chúng chồng lấn. Log cách nhau 30 phút, thiếu loại handle và thời điểm mở từng cửa sổ. Không thể gán toàn bộ mức tăng cho Tác vụ từ log này.

### Tách chi phí nạp lần đầu

Chạy riêng `cargo test -j 2 -p pilune-platform --lib measure_cold_taskmgr -- --ignored --nocapture --test-threads=1`. Tách tiến trình là cần thiết vì các bài khác cũng gọi COM và Shell. Bài chỉ in bộ đếm, lấy tiến trình thật trên máy để có đủ icon, kiểm chữ ký của một tệp Windows cục bộ.

| Mốc | KiB riêng | Handle | GDI |
|---|---:|---:|---:|
| Đầu tiến trình | 2276 | 191 | 0 |
| COM | 2364 | 198 | 0 |
| Lấy icon chung từ Shell | 5228 | 340 | 40 |
| Tạo bộ lấy mẫu | 6524 | 348 | 40 |
| Đọc thông tin và mô tả tiến trình | 7040 | 348 | 40 |
| Mạng, sau đó đĩa | 7104 | 360 | 40 |
| Mẫu Tiến trình đầu | 10036 | 513 | 40 |
| Mẫu 10 và mẫu 50 | 11284 | 555 | 40 |
| Đóng, trả bộ lấy mẫu và COM | 9388 | 524 | 40 |
| Kiểm chữ ký đầu | 11760 | 656 | 40 |
| Kiểm chữ ký lần 50 | 10900 | 656 | 40 |

Từ đầu tới khi đóng tăng 333 handle, trong đó lần đầu dùng Shell đã tăng 142. Tra chữ ký lần đầu thêm 132, 49 lần tiếp theo không tăng. Các bước dùng chung thư viện Windows. Thanh thật đã dùng Shell từ trước nên không lấy tổng mức tăng trên tiến trình mới làm lời giải cho 347 handle trong log.

Trước khi sửa, 50 lần đọc chữ ký còn 100 tham chiếu DLL chưa trả. Sau sửa còn 0, kiểm bằng bộ đếm ngay tại chỗ nạp và nhả. Đây là tham chiếu của trình nạp, không quy đổi thành 100 handle. 100 đường dẫn khác nhau từng để lại 100 mục chữ ký. Nay dọn khi đủ 64, còn 36 sau lượt 100 để không đọc lại chữ ký vừa xem. Đóng là bỏ cả bảng. Với một việc chờ trong hàng đợi rồi đóng và mở lại, chỉ kiểm tra trạng thái mở còn sót 1 mục. Kiểm thêm thế hệ cửa sổ dưới cùng khoá với bảng còn 0. Không giữ khoá khi tra tệp.

### Đóng mở lặp

Chạy `cargo run -j 2 -p pilune --example do_ram -- task`, thay đối số cuối bằng từng chế độ dưới đây. Ví dụ tự tạo desktop ẩn. Vòng 0 làm nóng bằng chính thao tác sẽ đo, sau đó lặp 50 vòng. Cột cuối đo sau 31 giây để đi qua cả hai hạn dọn 15 giây. Tác vụ đợi dữ liệu thật, các trang khác dùng dữ liệu mẫu. Terminal dựng Tabs và Screen 80×24 nhận văn bản, không chạy shell. Alt+Tab dựng bộ chuyển cửa sổ bằng sự kiện nội bộ. Không gắn hook, không phát phím, không chạy hiệu ứng hệ thống. Pill có 10 bước kéo cho mỗi lần lật. Cửa sổ nguồn làm mẫu luôn ở nền, chỉ đếm byte lớp của cửa sổ đang thử.

Mỗi ô lần lượt ghi **KiB riêng / handle / GDI / USER / luồng**. Lớp ảnh bằng **0 byte** tại mọi mốc đóng trong bảng.

| Chế độ | Sau làm nóng | Sau 50 vòng | Sau nghỉ |
|---|---|---|---|
| Tác vụ `task` | 32320 / 521 / 43 / 12 / 15 | 37444 / 526 / 43 / 12 / 20 | 17112 / 517 / 43 / 10 / 18 |
| Cài đặt `settings` | 24856 / 261 / 3 / 10 / 9 | 27440 / 261 / 3 / 10 / 14 | 11360 / 262 / 3 / 9 / 16 |
| Start `start` | 11960 / 240 / 1 / 10 / 9 | 12020 / 240 / 1 / 10 / 10 | 8404 / 241 / 1 / 9 / 12 |
| Pill và lật trang `pill` | 18364 / 258 / 1 / 10 / 11 | 22244 / 262 / 1 / 10 / 14 | 11736 / 263 / 1 / 9 / 15 |
| Terminal `term` | 14312 / 242 / 1 / 10 / 10 | 11100 / 244 / 1 / 10 / 12 | 7916 / 245 / 1 / 9 / 14 |
| Alt+Tab, dựng khung mẫu ban đầu | 8716 / 239 / 1 / 10 / 8 | 8676 / 239 / 1 / 10 / 8 | 8696 / 240 / 1 / 9 / 9 |
| Lời `loi` | 11928 / 249 / 1 / 10 / 11 | 11932 / 252 / 1 / 10 / 11 | 8172 / 253 / 1 / 9 / 12 |

Trong lượt phụ, đọc module chứa địa chỉ bắt đầu luồng của riêng tiến trình đo. Từ lúc nóng tới sau vòng 50, Cài đặt giữ 2 luồng có điểm vào trong tệp thử, số luồng bắt đầu ở ntdll tăng 8 → 11. Tác vụ lần lượt 3 → 2 và 9 → 12. Số luồng tăng trong hai lượt này nằm ở phía Windows. Không suy ra mọi luồng ntdll đều vô hại chỉ từ địa chỉ bắt đầu.

| Cùng kịch bản 50 vòng | Trước | Sau |
|---|---|---|
| `luong`, tạo rồi bỏ Worker, KiB và số luồng | 2128 → 4628, 6 → 56 | 2096 → 2096, 5 → 5 |
| `luong`, bỏ nguồn khi Worker tạm dừng, số ảnh còn sống | 50/50 | 0/50 |
| `ve`, cùng giao diện mẫu, sau nghỉ 31 giây, KiB riêng / byte bộ đệm chữ | 20452 / 77469 | 14888 / 4848 |
| `vong`, thêm mẫu Tác vụ thật, sau nghỉ 16 giây, KiB riêng / handle | 25848 / 536 | 24812 / 535 |

Hai lượt `vong` mất 70 và 93 giây kể cả thời gian nghỉ. Chỉ so ở mốc nghỉ chung. Lượt sau nghỉ tiếp đến giây 31 còn 19564 KiB và 527 handle. Chạy riêng nguồn dữ liệu `nen` trên nền cũ, sau làm nóng 14212 KiB / 542 handle, sau 50 vòng và nghỉ 16 giây còn 14360 / 541. Không thấy xu hướng tăng theo số lần mở như trong log hai giờ.

- Trước đây hàng đợi giữ luôn luồng và công việc lặp đã huỷ khi ngủ. Nay chủ cuối đánh thức luồng để thoát sau việc đã nhận. Hàng đợi giữ tham chiếu yếu, chủ nguồn giữ công việc. COM của luồng được trả khi luồng thoát. Thanh thật dùng chung một Worker, phép thử tạo 50 Worker chỉ để phát hiện lỗi vòng đời.
- Nếu bỏ thêm mặt vẽ trong lúc chờ dọn, lượt đầu bỏ qua chữ mới dùng chưa đủ 15 giây. Nay hẹn thêm một lượt, không lùi lượt đầu. Chữ được dùng lại để tránh dựng layout mỗi khung, giới hạn 256 layout và 128 định dạng. Bộ đếm chữ là phần có thể đếm trực tiếp, không gồm hết đối tượng DirectWrite.
- Icon chung của chương trình chỉ có một bản. Mẫu nhận diện icon trống giữ tối đa 8 kích thước. Mỗi lần lấy tối đa 24 icon tiến trình mới. Bảng exe chỉ tồn tại theo phiên theo dõi, lọc theo tiến trình còn sống khi vượt số mục PID cộng 64 để tránh tra lại ứng dụng vừa khởi động lại.

### Lần thức trong một phút

Chạy `cargo test -j 2 -p pilune --lib wake_measure::minute -- --ignored --nocapture`. Một phút chung cho các cảnh, mỗi mã WM_TIMER có một bộ đếm. Dùng Worker và nguồn Tác vụ thật. Dựng trạng thái thanh bằng mẫu, không phát nhạc, không chạy game, không đổi nguồn màn hình và không cài hook. Timer phím, đồng hồ và khay chỉ dùng chu kỳ tương ứng, không thực thi tác vụ hệ thống. Đồng hồ mô phỏng phút tròn. Mẫu khay trước đo riêng với SetCoalescableTimer 1.000 ms, dung sai 100 ms. Chênh một nhịp có thể do biên khoảng đo và bộ lập lịch.

Nền có khay, phím, đồng hồ phút và Worker, mỗi nguồn lần lượt 60/10/1/30 trước, 59/9/1/30 sau. Khi tắt màn hình Worker không gọi nguồn nào. Bảng cộng số lần của các nguồn đã đo theo điều kiện hoạt động của từng cảnh.

| Cảnh mô phỏng | Trước / phút | Sau / phút | Phần thêm vào nền |
|---|---:|---:|---|
| Đứng yên không nhạc | 101 | 99 | Không |
| Phát nhạc, thấy sóng | 648 | 647 | Sóng 547 → 548 |
| Tác vụ, trang Tiến trình | 218 | 214 | Kiểm hiển thị 59 → 59, mẫu thật 58 → 56 |
| Game toàn màn hình, ẩn thanh | 101 | 99 | Không |
| Game, bật chạm mép | 1055 | 1057 | Dò mép 954 → 958 |
| Màn hình tắt | 71 | 69 | Bỏ Worker |
| Màn hình tắt, Tác vụ đang mở | 130 | 69 | Kiểm hiển thị 59 → 0 |
| Nhạc và Start trên màn hình duy nhất | 648 | 99 | Sóng bị che 547 → 0 |
| Nhạc và thông báo terminal thay cho sóng | 648 | 99 | Sóng bị che 547 → 0 |

Chỉ hai thay đổi có chủ đích là dừng kiểm hiển thị Tác vụ khi máy nghỉ và bỏ sóng khi không còn màn hình nào vẽ sóng. Khi quay lại, Tác vụ kiểm ngay trạng thái che. Khi còn màn hình khác vẽ sóng, nhịp vẫn là 100 ms. Không tính dao động nhỏ ở các hàng còn lại là tối ưu.

Đây là số lần phát timer hoặc chạy nguồn, không phải số lần chuyển ngữ cảnh do ETW đếm. Một luồng có thể xử lý nhiều tin liền nhau. Không cộng thêm cho mỗi nguồn dùng chung Worker. Không tính thông báo bất chợt, tiến trình con bên ngoài, plugin người dùng, lịch hẹn cá nhân hay thời gian vẽ GPU. Không đo được độ mượt trên desktop thật bằng cách này.

### Trang lời trong một phút phát

Chạy `cargo test -j 2 -p pilune --test anh_loi -- --test-threads=1 --nocapture` trên desktop ẩn. Bài `one_minute_of_lyrics_on_each_page` dùng đồng hồ mô phỏng, một màn hình và lời tự viết, mỗi câu dài 3 giây. Mỗi lần đến hạn do `wake_deadlines` trả về, dựng lại bảng và so cây lớp. Đếm một lần dựng lời khi cây có vùng lời và một lần vẽ câu khi lớp câu được thêm hoặc phải vẽ lại. Có tính lần mở đầu.

| Trang đang mở | Dựng lời | Vẽ lớp câu |
|---|---:|---:|
| Trang chính, lời ẩn | 0 | 0 |
| Trang lời | 21 | 28 |

Trang chính không hẹn giờ cho lời. Trang lời tính cả câu đệm sát hai mép và lần đón câu ở mốc 60 giây. Đây là số thao tác của giao diện, không đo số khung hình GPU hay chi phí giải mã video. Thử kéo giữa hai trang thường với 6, 60 và 120 bước đều dựng một cây và vẽ 8 lần. Với danh sách cuộn và bìa dùng chung, 60 bước sang trang lời dựng một cây, vẽ 6 lần. Chiều ngược lại dựng một cây, vẽ 16 lần.

### Đối chiếu nguồn đánh thức

| Nguồn | Nhịp hoặc điều kiện |
|---|---|
| `worker.rs` | Một nhịp chung 2 giây, chạy ngay khi đăng ký. Chờ vô hạn nếu không có nguồn hoặc đang nghỉ, việc xếp hàng vẫn đánh thức được. |
| Mỗi nhịp chung | Máy, theo dõi thay đổi agent và thông báo, token khi cần, site, tải Hyper khi hoạt động, lưu lượng, đĩa, lịch. Các nguồn tự kiểm tra mốc thay đổi và hạn thử lại trước khi làm việc nặng. |
| Bội số 2 giây | Cổng 6 giây, Docker 16 giây, liên kết app ghim, dev, nguồn và pin 10 giây, ping 20 giây. |
| Mỗi 30 giây | Nhàn rỗi, hook, kiểm tra GitHub, kho dự án đang xem, thông tin máy, thùng rác, nhắc nghỉ, thời tiết, tin tức và thư. Đây là lượt xét hạn, ví dụ thư và GitHub thường cách 5 phút mới tải, không gửi yêu cầu mỗi nhịp. Danh sách ổ đĩa và card mạng cũng có hạn 30 giây. |
| Các nhịp dài | Tiền tệ và lịch sử Tác vụ nếu bật 60 giây, đếm commit 5 phút, múi giờ 15 phút. Ghi RAM khi đã đến hạn 30 phút, không lập timer riêng. |
| `plugins.rs`, `media.rs`, lời | Plugin chờ Condvar tới lịch gần nhất của tiện ích được dùng, giãn khi lỗi. Gộp đổi thư mục 300 ms. GSMTC nhận sự kiện và gộp cập nhật. Lời hẹn theo dòng kế, tua và hạn quay về vị trí đang phát. |
| `keys.rs`, `status.rs`, `tray/host.rs` | Kiểm phím 6 giây, 250 ms lúc chọn. Đồng hồ theo đầu phút, dung sai 500 ms. Khay kiểm cửa sổ mỗi giây, kiểm tiến trình mỗi 5 lượt, gộp thay đổi 30 ms, khôi phục 2 giây, dự phòng 3 giây. Hình nền và đỉnh âm lượng chỉ hẹn sau sự kiện. |
| `apps.rs`, `catalog.rs`, `landing.rs` | Gộp cửa sổ 16/80 ms, danh mục 2 giây sau thông báo Shell, thử lại sau Explorer 3 giây. Icon do yêu cầu và sự kiện, không có vòng quét icon khi đứng yên. |
| `app.rs::next_wake` | Chọn hạn gần nhất cho Alt+Tab, icon, hover, thanh, dock, Start, điều khiển, lập trình, dọn, widget, Tác vụ, pill, thông báo, xác nhận, menu, cài đặt, giao diện, lịch, quota và tải xuống. Giây đồng hồ, OTP, đếm ngược, tiến độ nhạc khi nhìn thấy. Hẹn giờ bị che chỉ cần mốc kết thúc. |
| `shell.rs` | Một timer theo hạn trên, sóng 100 ms, chạm mép toàn màn hình 50 ms nếu bật, kiểm Tác vụ 1 giây, menu khay 100 ms, ổn định popup 150 ms, terminal 16/140 ms lúc hoạt động, chuyển vị trí tối đa 620 ms, nghỉ ảnh 10 giây, chế độ kiểm tra 500 ms. |
| `win.rs` | Khi cần mới hẹn chuyển động, lật trang 15 ms, thu nhỏ 30 ms, nhập 10 ms, chú giải 400 ms, cuộn khi kéo 16 ms, bỏ lớp ẩn và dọn tài nguyên sau 15 giây. |
| `procs.rs`, `taskmgr.rs` | Lấy mẫu khi hoạt động, ban đầu đợi 160 ms giữa hai mẫu, sau đó 1 giây trừ thời gian xử lý, có thể đánh thức khi đổi trang. Tác vụ tạm dừng chờ Condvar và trả adapter, đóng thoát vòng lặp. |
| Sự kiện và hạn ngắn | Âm thanh, hiển thị, Wi-Fi, radio, thiết bị nhận, clipboard, tải xuống, file, sắp xếp, chụp, tray và thư chờ tin, I/O hoặc hạn xử lý, có bước gộp hay thử lại khi đang làm việc. Luồng chậm và luồng riêng thoát khi hết việc. |
| Tiến trình hỗ trợ | Canh thanh và giữ chỗ chờ handle hoặc tin Windows, giữ chỗ thử lại 250 ms khi chưa ổn định. Hook chờ tối đa 85 ms phía gửi. Git, plugin, quota, hỏi đáp, OAuth, terminal, trợ thủ quyền, cài đặt, dọn và thao tác cửa sổ có hạn riêng khi đang chạy lệnh, ví dụ chờ thoát lệnh plugin 15 ms/lượt. |

Để rà lại khi thêm nguồn, tìm trong mã ngoài bài thử bằng `rg -n 'Set(Coalescable)?Timer\(|\.every\(|recv_timeout|wait_timeout|::sleep\(|WaitFor(Single|Multiple)Object|next_wake|next_delay' crates`. Phân biệt lúc chờ vô hạn, chờ có hạn sau sự kiện và timer lặp.

## Luồng giao diện khi đứng yên, 27/12/2026

Trên máy thật, bản 3829163 dùng 63,2 giây CPU luồng chính trong 73 phút, riêng một phút gần như không thao tác tăng 1,3 giây. Không chạy lại hay điều khiển thanh của người dùng. Bảng dưới dùng **cùng bài phát lại** trên nền bda18cf có gắn bộ đo (1f10e5c) và sau tối ưu (24fe9fd).

```powershell
$env:CARGO_PROFILE_DEV_DEBUG=0
$env:CARGO_PROFILE_TEST_DEBUG=0
$env:CARGO_INCREMENTAL=0
cargo test -j 3 -p pilune --lib --features measure shell::timings::measured -- --ignored --nocapture --test-threads=1
```

Chạy ưu tiên thấp, profile test, không tối ưu hoá. Mỗi lần mở desktop riêng, tạo hai cặp cửa sổ thật trên hai màn hình mẫu 1920×1080 ở tỉ lệ 100%, dùng cùng mẫu App và icon 32 px. Lấy trung vị ba lượt sau khi đã mở thử các bảng. Đưa dữ liệu mẫu qua hàng đợi và App::on theo thời gian mô phỏng, xử lý tin cửa sổ và gọi Direct2D, Composition thật. Không chờ hết một phút ngoài đời. Mỗi lượt có 30 mẫu máy, 60 thay đổi chú thích khay, 12 cập nhật agent, một lần cập nhật danh sách thông báo, hạn mức và đồng hồ phút. Bài nhạc có 6 cập nhật vị trí, 15 câu, 600 nhịp 100 ms với đỉnh âm lượng xác định trước. Hạn Wake lấy từ App, làm tròn tới nhịp kế. Tổng cộng 126 tin có nhạc và 106 tin không nhạc, chưa tính sóng.

| Trong một phút mẫu | Trước | Sau |
|---|---:|---:|
| CPU luồng thử có nhạc, GetThreadTimes | 968,75 ms | 296,88 ms |
| CPU luồng thử không nhạc | 171,88 ms | 78,12 ms |
| Không nhạc, số lần dựng thanh / pill / vẽ mặt | 70 / 70 / 114 | 8 / 8 / 114 |
| Có nhạc, số lần chuyển bộ khung vào Win | 1.292 | 42 |
| Chỉ các nhịp sóng, dựng pill / vẽ mặt | 1.200 / 0 | 0 / 0 |

Từng khâu khi có nhạc, tính riêng thời gian tường bằng Instant, trừ khâu con khỏi khâu cha. Không cộng các thời gian này vào giờ CPU. Các mốc đếm có chi phí riêng. Số lần vẽ gồm cả vẽ lại mặt đã có. Một lượt chuyển lớp có thể gọi nhiều phương thức COM.

| Khâu | Lần trước → sau | ms trước → sau |
|---|---:|---:|
| Đưa vào và lấy ra khỏi hàng đợi | 126 → 126 | 0,46 → 0,42 |
| App::on | 126 → 126 | 13,36 → 11,07 |
| Dựng thanh, gồm tìm chỗ cho lời | 110 → 20 | 172,53 → 15,44 |
| Cập nhật riêng cụm máy | 0 → 60 | 0 → 8,26 |
| Dựng pill | 1.310 → 48 | 64,00 → 2,26 |
| Layout | 10.124 → 738 | 218,89 → 21,08 |
| So khung và sao chép khi khác | 1.420 → 68 | 39,18 → 2,73 |
| Win::apply_frames, phần còn lại | 1.292 → 42 | 96,96 → 5,52 |
| Tách lớp và băm | 1.676 → 126 | 21,44 → 1,94 |
| Diff lớp | 1.676 → 126 | 22,02 → 1,80 |
| Đồng bộ lớp, phần còn lại | 1.676 → 126 | 104,63 → 28,02 |
| Vẽ mặt | 210 → 210 | 21,26 → 16,77 |
| Chuyển động lớp qua Composition | 4.680 → 4.680 | 106,26 → 72,48 |
| Bơm tin Windows | 600 → 600 | 120,11 → 91,21 |

Layout tốn nhất trước khi sửa. Sau sửa, bơm tin Windows và chuyển động lớp chiếm nhiều nhất. Số lần vẽ giữ nguyên vì trước đó sóng đã dùng lớp co giãn. DirectWrite chỉ tạo thêm 8 layout chữ ở lượt đầu cả trước và sau, hai lượt còn lại không tạo thêm. Chi phí trước đây nằm ở việc duyệt, đo và đặt lại cây.

- Phân tích một giá trị đỉnh cho cả hai màn hình. Cập nhật bốn lớp trang trí theo tâm, ghi lại vị trí trong cây lớp để lần diff sau so đúng. Giữ chuyển động Composition 100 ms giữa hai mẫu. Cho sóng lặp tự do sẽ mất quan hệ với đỉnh âm thanh và khoảng lặng. Vẫn dừng timer khi không thấy sóng.
- Mẫu máy đổi số trong cùng bề rộng chỉ cập nhật cụm đó. Nếu rộng thêm, chẳng hạn chạm 100%, tính lại cả thanh. Khi chỉ đến hạn đổi lời thì dựng pill. Nếu trùng hạn khác, đang kéo hoặc có bảng mở, dùng đường dựng chung. Khi tính khoảng trống cho lời, dùng lại vị trí lúc đứng yên để thử ba vị trí chuột.
- Chênh CPU mẫu khoảng 69% có nhạc và 55% không nhạc. Không suy ra cùng mức giảm ở bản release. Bài không đọc thiết bị âm thanh, cài hook, lấy dữ liệu cá nhân, thực thi hiệu ứng nền hay đo GPU. Trên máy thật nhịp 100 ms có thể chỉ chạy khoảng 548 lần/phút. Không có bản ghi từng tin của người dùng. Các lượt chạy nhanh có thể được Windows gộp khung khác với chạy trực tiếp.

### Mở bảng và khởi động

Đo từ lúc lấy lệnh nội bộ tới khi RequestCommitAsync hoàn thành trên desktop ẩn. Bảng dùng lần mở đầu và trung vị 5 lần mở lại, đơn vị ms. Gồm App::on, dựng cửa sổ đích và chuyển khung đầu cho compositor. Dùng dữ liệu mẫu, Tác vụ hiện khung ban đầu trước dữ liệu tiến trình, Alt+Tab đặt độ trễ chủ ý bằng 0. Không tính hook, thời gian nạp dữ liệu thật, các cửa sổ khác hoặc thời gian quét ra màn hình.

| Cửa sổ | Đầu trước → sau | Mở lại trước → sau |
|---|---:|---:|
| Start | 19,49 → 26,33 | 11,58 → 11,22 |
| Pill | 49,90 → 58,83 | 27,00 → 27,29 |
| Cài đặt | 72,22 → 78,11 | 29,82 → 36,17 |
| Tác vụ | 36,05 → 30,20 | 22,21 → 21,93 |
| Alt+Tab | 36,43 → 40,31 | 26,06 → 26,50 |
| Clipboard | 17,19 → 17,15 | 11,38 → 11,04 |

Không lần nào trong hai lượt đo trên quá 120 ms lần đầu hoặc 50 ms lần sau. Lần mở lại lâu nhất sau sửa là Cài đặt 44,34 ms. Thời gian này gồm cả chờ compositor. Chưa xác nhận độ trễ hay độ mượt trên màn hình đang dùng.

| Mốc cộng dồn từ lúc bắt đầu dựng mẫu, ms | Trước | Sau |
|---|---:|---:|
| Ui::new | 74,26 | 70,00 |
| Tạo App mẫu | 76,91 | 72,65 |
| Tạo bốn cửa sổ | 81,78 | 78,30 |
| Gọi hiện cả hai thanh và pill | 132,44 | 124,42 |
| Hoàn thành commit | 150,60 | 147,35 |

Đây là một lượt khởi động giao diện mẫu mỗi bản. Chưa đo từ main của tiến trình thanh thật do giới hạn không khởi chạy Pilune. Bật feature `measure` có thêm mốc `[startup]` từ main qua cấu hình, vùng thanh, khay và phím, nguồn dữ liệu, App, các cửa sổ tới sau lần render đầu. Cần đo các chặng này trên một lần chạy được phép trước khi đổi thứ tự khởi động. Có thể xét dời đọc danh mục Start trong Catalog::start, tra tên hiển thị bằng NetUserGetInfo và làm mới hạn mức sang sau khung đầu. Giữ nguyên thứ tự giành vùng thanh, khay và phím để tránh nháy.

### Cửa sổ kiểm thử WGC

Đặt cửa sổ thường ngoài mọi màn hình, buộc vẽ, GdiFlush và DwmFlush vẫn nhận điểm giữa đen. Dùng WS_EX_LAYERED với alpha 255 để giữ mặt riêng và vẽ đồng bộ, vẫn kiểm tra vị trí trước khi hiện, không nhận kích hoạt. Qua 11 lượt liên tiếp, cùng kiểm tra danh sách gồm và loại trừ HWND, kích thước 200×140 và BGRA giữa ảnh [196, 122, 40, 255]. Không đổi mã chụp khi sử dụng thật.

## Handle rò và các luồng nền, 27/12/2026

Trên máy thật, bản 3829163 lên 1.496 handle sau 73 phút, trong đó 448 khoá registry. Đo lại từng lời gọi Shell trong `catalog/measure_shell.rs`:

| 50 lần mở một lối tắt `.lnk` | Khoá registry |
|---|---:|
| Mở trong tiến trình thanh, trước khi sửa | 194 → 3.722 |
| Mở qua tiến trình con `--mo-loi-tat` | 10 → 10, tổng 200 handle không đổi |

Phần mở rộng Shell của app khác giữ khoá sau khi luồng STA đã thoát, nên không giải phóng được từ phía Pilune. Tiến trình con chỉ sống tới khi Shell nhận lệnh. File chạy, thư mục và app có AppUserModelID vẫn mở trong tiến trình thanh.

- Khay và thông báo tra tên tiến trình bằng một lời gọi `process_names::list` thay cho ToolHelp. Icon khay gửi lại đúng hình cũ thì bỏ bước thu nhỏ. Ảnh kiểu cũ có mặt nạ luôn được đọc đủ.
- Kết nối SQLite chỉ đọc của T3 Code được dùng lại tối đa 60 giây khi có thay đổi liên tục, trả ngay khi yên.
- Khi mọi thanh đều bị che bởi app toàn màn hình và không có bảng, Cài đặt hay Tác vụ nào mở, các nguồn chỉ phục vụ thanh ngừng lấy số: máy, agent, token, ping, ổ đĩa, lưu lượng, plugin, khay, thông báo. Thanh hiện lại thì lấy ngay một lượt. Nhắc lịch, tải file và Kho tạm vẫn chạy. Thông báo đến trong lúc đó nằm trong lịch sử, không bật lại hàng loạt trên pill.

## Khởi động, luồng nghỉ và CPU nhân ngày 27/12/2026

Dùng profile test với debug và incremental tắt, `-j 2`. Chạy từng nhóm riêng với `--ignored --nocapture --test-threads=1`. Dùng desktop ẩn cho cửa sổ mẫu. Không khởi chạy thanh thật hoặc lấy mẫu tiến trình người dùng.

### Khung đầu

Ba tiến trình mới chạy `perf_startup_catalog`, `perf_startup_name` và `perf_startup_slow`. Trung vị đọc, giải mã và nhân bản danh mục 282 mục là 2,93 ms, tra tên 4,05 ms, xếp một việc rỗng vào luồng chậm mới 0,16 ms. Bước cuối chỉ đại diện chi phí giao việc của Quotas::refresh, không gọi dịch vụ. Giữ thời điểm làm mới hạn mức.

Chạy `pilune` với `--features measure`, lọc `shell::timings::measured_startup`. Đặt `PILUNE_MEASURE_SERIAL=1` để đọc tuần tự, bỏ biến để đọc song song. Đảo thứ tự sau mỗi cặp, tám cặp trên cùng bản thử. Chỉ đọc danh mục và tên, không in hay dùng dữ liệu cá nhân trong cảnh mẫu. Đo như bài mở bảng ở trên, trung vị theo tiến trình, đơn vị ms.

| Mốc | Tuần tự | Song song |
|---|---:|---:|
| Chờ dữ liệu trên UI | 8,02 | 0,17 |
| Gọi hiện thanh và pill | 188,58 | 169,23 |
| Hoàn tất commit | 209,99 | 190,60 |
| Mở Start lần đầu | 26,90 | 28,36 |
| Mở lại Start, trung vị năm lần | 17,84 | 18,39 |

Worker đọc trong lúc tạo Ui. Luồng chính lấy kết quả trước khi tạo Sources, giữ thứ tự vùng thanh → khay → phím và thứ tự gửi dữ liệu. Nếu đọc quá lâu vẫn phải chờ. Không có bước nạp mới khi mở Start. Trung vị mở tăng 1,46 và 0,55 ms, lần đầu cao nhất 62,22 → 36,01 ms. Chưa xác nhận được độ trễ trên máy đang sử dụng. Có biên dịch chạy đồng thời ở đầu đợt đo, thời gian compositor dao động. Chỉ phần chờ dữ liệu được tách trực tiếp, không quy hết chênh lệch khung mẫu cho thay đổi này. Chưa đo từ main của thanh thật.

### Luồng chờ

Đây là đường gọi tới điểm chờ đọc từ mã. Không thể xác định stack thực của 36–47 luồng đã quan sát, nhất là các luồng của COM, Windows và WARP, khi không lấy mẫu bản thật. Luồng Rust bên dưới dùng kích thước ngăn xếp mặc định. Không tính toàn bộ vùng đặt trước vào RAM.

| Luồng | Đường gọi và điều kiện |
|---|---|
| Chính | Vòng tin → host_proc, hàng đợi, cửa sổ và Composition thuộc luồng UI |
| nen | worker::run → Condvar, một hạn chung cho các nguồn lặp |
| Trạng thái | files::write_state → recv hoặc recv_timeout, gộp 250 ms và thử lại khi kho bị khoá |
| Cấu hình | files::watch → chờ I/O thư mục và tín hiệu dừng |
| Ghi cấu hình | Trước đây Files::open_in → recv. Nay Files::edit tạo khi có lệnh, thoát sau khi báo bản đã ghi |
| Khay | tray::host::run_thread → GetMessageW |
| Phím | keys::start_with_health → GetMessageW và một luồng nhận kênh riêng để không làm chậm hook |
| Thu nhỏ | landing::run → GetMessageW, trả lời vị trí cửa sổ |
| Nhạc | media::run → recv sự kiện GSMTC hoặc hạn gộp |
| Thông báo | notices::run → tín hiệu và đọc kho ngoài nhịp chung |
| Tìm file | find::worker_loop → Condvar, giữ OLE DB và thông tin mở gần đây cho Start |
| Plugin | plugins::run_loop → Condvar, có thể chạy lệnh lâu. plugins::watch_dir chờ I/O riêng |
| Kho tạm | clips::run_thread → tin cửa sổ khi bật |
| Tải file | downloads::watch → I/O thư mục và hạn tiến độ khi bật |
| Sắp xếp | sort::watch::run_loop → theo dõi thư mục khi có quy tắc |
| Hook agent | hooks::pipe::listen → chờ pipe khi bật |
| Tai nghe | radio::run_headset_watcher → recv sự kiện thiết bị |
| Đầu thu | receiver::run → recv hoặc hạn đọc thiết bị |
| Đưa cửa sổ lên | raise::run → Condvar sau cú bấm đầu. Nay hết 1,5 giây không lệnh thì thoát vì lịch sử đối chiếu cũng hết hạn |
| Cửa sổ nghỉ | procs::quiet_messages khi bật tuỳ chọn tương ứng |

Luồng chậm, lệnh riêng, token, IPC ảnh động, đọc chi tiết máy, mixer, radio, độ sáng và Tác vụ phụ thuộc công việc hoặc bảng đang mở. Không đưa vòng tin và chờ I/O vào nen vì một lần chặn sẽ làm trễ mọi nguồn.

- `perf_startup_files` mở sáu kho tạm trong một tiến trình thử, lấy số luồng sau một giây. Bản 972d480 có 23 luồng ở cả hai lượt, sau có 17, bớt một mỗi kho. Handle 229–235 → 224, có dao động của thư viện. Bài config_writer_restarts_after_draining kiểm tra ba lượt tạo lại và đọc ngược giá trị đã ghi.
- `idle_thread_releases_queue` kiểm tra luồng chờ của raise kết thúc và hạ cờ. Trước đây chờ vô hạn nên sau khi hết hạn còn 1 luồng, nay còn 0. Bài bấm dồn dùng desktop riêng và hàm đưa lên giả.
- Start bỏ hai bảng băm icon và mã đã hỏi sau 15 giây, bỏ phản hồi trễ. DirectWrite giới hạn 256 bố cục và 128 định dạng. WarpPainter::trim bỏ chữ ít dùng và gọi DXGI Trim theo số chữ hoặc dung lượng mặt đã thả. Giữ ngưỡng hiện tại do chưa có số đo ủng hộ dọn sớm hơn.

### CPU của nen

`pilune-platform`, nhóm `perf_poll_*` chạy trực tiếp từng bộ đọc, đo GetThreadTimes sau làm nóng. Không cộng thành CPU tiến trình. Việc ngoài luồng, callback phụ thuộc cấu hình, mạng, bảng mở và thay đổi phiên chưa được đo đầy đủ.

| Bộ đọc lúc nghỉ | Lượt đo | Lần/phút | ms CPU/phút mẫu |
|---|---:|---:|---:|
| Máy, thẻ đóng | 360 | 30 | 16,93 |
| Thùng rác gồm đối chiếu danh sách | 30 | 2 | 10,42 |
| Hai mốc tệp T3 | 2.000 | 30 | 5,86 |
| Chọn lại card mạng | 100 | 2 | 6,25 |
| Lưu lượng | 5.000 | 28 | 1,84 |
| Mốc WAL thông báo | 10.000 | 30 | 2,20 |
| Danh sách ổ | 500 | 2 | 1,31 |
| Pin | 100 | 6 | 0,94 |
| Theo dõi liên kết | 10.000 | 6 | 0,03 |
| Thời gian nhàn rỗi | 100.000 | 2 | dưới độ phân giải, 77 chu kỳ/lần |

Khi nguồn không đổi, máy đứng đầu nhóm đo. Chỉ tách tên engine khi bộ đếm tăng, vẫn đọc mọi giá trị và giữ nhịp. Tám cặp đảo thứ tự `perf_poll_machine` xen với đo khởi động, mỗi bên 360 lượt/cặp, bản 972d480 → bản ghép có e1c6996. Trung vị 1,107 → 0,955 ms CPU/lượt, 3,44 → 3,36 triệu chu kỳ/lượt. Đây là toàn bộ mẫu máy, không phải thời gian riêng của bộ phân tích GPU. Tải máy và số engine thay đổi, chênh chu kỳ nhỏ. Không so trực tiếp số tuyệt đối với bảng đo ở lượt trước.

Khi T3 ghi liên tục, đọc agent đứng đầu nhóm đo. Ba cặp xen kẽ `perf_poll_agents`, mỗi bên 50 lượt dùng lại kết nối chỉ đọc. Trung vị 15,47 → 6,46 triệu chu kỳ/lượt, 5,00 → 1,875 ms CPU/lượt. Ở 10 lượt/phút khi kết quả không đổi là 50,00 → 18,75 ms CPU/phút. Không đổi truy vấn hay nhịp. Bộ đệm SQLite đề nghị riêng cho kết nối tăng từ 128 lên 1.024 KiB, có thể giữ thêm khoảng 896 KiB khi hoạt động. Kết nối được bỏ ở nhịp đầu mốc tệp không đổi và làm mới sau 60 giây đọc liên tục. Mức cải thiện phụ thuộc kích thước chỉ mục và dữ liệu, không áp dụng cho mở kết nối mới.

### Chi phí từng thao tác UI

`pilune` với `--features measure`, lọc `shell::timings::measured_messages`. GetThreadTimes trên cửa sổ riêng, đơn vị ms tổng. Không truy vấn cửa sổ người dùng.

| Thao tác | Lượt | Nhân | Ứng dụng |
|---|---:|---:|---:|
| Bơm tin rỗng | 100.000 | 62,50 | 46,88 |
| PostMessage WM_NULL rồi bơm | 100.000 | 875,00 | 187,50 |
| SetTimer và KillTimer | 100.000 | 437,50 | 31,25 |
| GetWindowRect và GetWindowThreadProcessId cùng luồng | 100.000 | dưới độ phân giải | dưới độ phân giải |
| raise, hai SetWindowPos | 10.000 | 203,13 | 15,63 |

Đưa lên tốn nhất mỗi lượt nhưng chỉ gọi khi đổi hiện hoặc tiêu điểm. apply_area kiểm tra hình chữ nhật trước khi đặt lại. DwmFlush chỉ thấy ở đường chụp và ví dụ. Ngay cả 600 cặp gửi và bơm/phút theo mẫu này chỉ tương ứng 5,25 ms nhân/phút. Chưa có tần suất và chi phí xử lý tin thật, truy vấn chéo tiến trình hoặc ngăn xếp để quy 14 giây CPU trong 46 phút cho nguồn cụ thể. Giữ nguyên hành vi UI.

## Bìa động Apple Music trên Windows 11 (27/12/2026)

Chạy riêng `cargo test -j 2 -p pilune-platform --lib live_apple_latency -- --ignored --nocapture`. Dùng thư mục đệm tạm trống, chất lượng Vừa (486 px), một lượt mỗi album rồi đọc lại từ đĩa. Ba album công khai có clip là Dawn FM, After Hours và Midnights. Một album khác không trả bìa động ở cả hai vùng nên không tính vào thời gian có khung đầu. Không đọc phiên nhạc của máy. Đơn vị ms, mỗi cột là trung vị riêng.

| Khâu | Trước | Sau khi dùng URL đầy đủ và dùng lại phiên |
|---|---:|---:|
| Chờ sau khi đổi bài, theo cấu hình | 1.500 | 220 |
| Tìm album | 251 | 36 |
| Trang album, gồm chuyển hướng | 1.497 | 556 |
| Riêng chuyển hướng 301 | 663 | 0 |
| HLS tổng | 161 | 34 |
| HLS mức đã chọn | 47 | 32 |
| MP4, khoảng 1,3–1,5 MB | 251 | 96 |
| Từ yêu cầu tới file sẵn sàng | **3.791** | **1.049** |
| Từ file tới tín hiệu khung đầu khi khởi tạo mới | 666 | 519 |
| Từ yêu cầu tới tín hiệu khung đầu | **4.387** | **1.530** |
| Đọc lại file đã đệm | 3 | 3 |
| Từ yêu cầu có đệm tới khung đầu nếu vẫn phải khởi tạo mới | 476 | 515 |

| Album | File trước → sau | Khung đầu trước → sau |
|---|---:|---:|
| Dawn FM | 3.629 → 1.963 | 4.387 → 2.502 |
| After Hours | 3.791 → 1.049 | 4.307 → 1.530 |
| Midnights | 3.897 → 918 | 4.564 → 1.437 |

Các lượt trên đo tới tín hiệu `FIRSTFRAMEREADY` của tiến trình thử không cửa sổ, trước khi chồng thời gian khởi tạo bộ giải mã lên thời gian tải. Hai trong ba file sẵn sàng dưới 1,5 giây. Không xoá đệm hệ thống hoặc CDN. Độ trễ mạng, tải máy và thứ tự chạy có thể ảnh hưởng nhiều tới mẫu nhỏ này. Cả ba khớp ngay khi tìm album, nên tìm bài vẫn là phương án dự phòng.

### Chuẩn bị bộ giải mã trong lúc tải

Lượt kiểm sau khi ghép nhánh đo tới khi tạo được cọ Composition từ khung đầu. Bài thử dùng cùng tiến trình con giải mã và giao thức điều khiển với ứng dụng. Khi bảng mở, khởi tạo bộ giải mã ngay khi thấy HLS vuông của Apple. Khi đã có file trong đệm, bài thử vẫn khởi tạo tiến trình mới để làm mốc đối chiếu.

| Album | Có file (ms) | Còn đợi sau khi có file (ms) | Tổng tới cọ (ms) | Khởi tạo mới từ đệm, gồm đọc file (ms) | Lấy lại cọ đã có (µs) |
|---|---:|---:|---:|---:|---:|
| Dawn FM | 2.006 | 304 | 2.311 | 507 | 30 |
| After Hours | 508 | 328 | 836 | 469 | 35 |
| Midnights | 1.298 | 408 | 1.707 | 491 | 36 |
| **Trung vị** | **1.298** | **328** | **1.707** | **491** | **35** |

Với `PILUNE_ART_TRACE=1`, trung vị khởi tạo Media Foundation và D3D trước khi gán nguồn là 161 ms, trong đó D3D mất 135 ms ở ba lượt tải mới. Thời gian trang album dao động 48–1.045 ms. Không thể quy toàn bộ chênh lệch tổng giữa hai lượt cho bộ giải mã.

Cột cuối đo từ lúc gửi lệnh tiếp tục tới lúc lấy lại cọ sau khi bộ giải mã báo đã tạm dừng. Chưa tính bố cục, hiệu ứng mờ dần 300 ms hay thời gian quét ra màn hình. Khi bảng đóng, chỉ giữ khung đầu tối đa 10 giây. Sau hạn này cần khởi động lại khi mở bảng. Bài `art_idle_releases_once_and_only_reopens_on_demand` mô phỏng thời hạn, việc vẽ lại, mở bảng sát hạn và đổi album.

Bài riêng `prepared_worker_exits_when_released` khởi tạo tiến trình con thật không cửa sổ, chờ phản hồi rồi bỏ bộ phát. Handle tiến trình chuyển từ đang chạy tới đã thoát trong 60 ms ở lượt đo này. Thử riêng với đồng hồ mô phỏng ở trên, chưa đo RAM của thanh đang chạy hay độ trễ hẹn giờ Windows thực tế.

## Bìa ở đầu bảng nhạc, 27/12/2026

Đo cửa sổ mẫu 438 × 846 DIP ở 100%, tắt kính, ngoài màn hình, không lấy tiêu điểm. Cùng dữ liệu mẫu cho ba trạng thái, giữ nhạc ở trạng thái phát. Ảnh tĩnh dùng `cover.png` trong kho. Video là bìa dọc 3:4 của Dawn FM lấy qua nguồn Apple của Pilune ở mức Vừa, chạy bằng tiến trình giải mã riêng. Bố cục cũ đặt video trên 438 × 846 DIP. Bố cục mới đặt video trên 438 × 584 DIP, giảm 31% diện tích lớp video, và dùng 438 × 438 DIP cho bìa vuông. Phần dư dưới ảnh là màu tối lấy từ bìa.

Mỗi lượt mở một tiến trình thử mới, chờ 2 giây rồi đo 30 giây. Bảng ghi trung vị từng cột qua ba lượt. Với video, cộng hai tiến trình trong mỗi lượt trước khi lấy trung vị.

| Trạng thái | CPU trong 30 s (ms) | CPU toàn máy (%) | GPU theo PID (%) | Private (MiB) | Working set (MiB) | Mặt vẽ BGRA (MiB) |
|---|---:|---:|---:|---:|---:|---:|
| Ảnh đứng yên | 0 | 0,000 | 0,00 | 19,88 | 2,06 | 5,463 |
| Ảnh trôi, vòng 24 s | 0 | 0,000 | 0,00 | 19,66 | 2,13 | 5,463 |
| Video Apple, bố cục cũ | 1.515,63 | 0,316 | 7,93 | 85,27 | 14,63 | 6,850 |
| Video Apple, bố cục mới | 1.453,13 | 0,303 | 7,84 | 87,65 | 14,81 | 5,725 |

- Lấy chênh lệch thời gian kernel và user từ `GetProcessTimes`, chia cho thời gian đo và 16 luồng logic. Hai trạng thái ảnh có cùng ba mẫu 0, 0 và 15,625 ms khi xếp tăng dần. Không phân biệt được chênh lệch CPU ở độ phân giải này. Thử chuyển giữa chạy, dừng và chạy lại giữ cùng bộ điều khiển và không phát sinh lần vẽ bitmap nào.
- Lấy hai mẫu `Win32_PerfRawData_GPUPerformanceCounters_GPUEngine` cách nhau 24,2–24,5 giây trong mỗi lượt 30 giây. Cộng chênh lệch `RunningTime` theo từng PID rồi chia cho chênh lệch `Timestamp_Sys100NS`. Tiến trình bảng có 17 engine, đều không tăng. Tiến trình giải mã có 14 engine, tổng 7,70–8,24% trước và 7,79–7,94% sau. Khoảng đo giao nhau. Chưa đủ căn cứ kết luận GPU giảm. Bộ đếm này không tính công việc của DWM và cửa sổ ngoài màn hình có thể bị Windows bỏ qua khi ghép hình.
- RAM lấy ở cuối khoảng đo. Working set thay đổi theo áp lực bộ nhớ. Cột mặt vẽ lấy từ `Win::layer_bytes`, không tính swap chain. Không chụp ảnh trong chính tiến trình đo hiệu năng. Máy còn có tác vụ biên dịch và thử nghiệm khác, nên chênh lệch nhỏ về RAM và GPU có thể do tải máy.
- Dùng ví dụ `bia_tu_dong` của crate `pilune` ở profile dev. Truyền lần lượt chế độ (`tinh`, `dong`, `video`), thư mục ảnh, thư mục đệm thử. Khi in `READY`, hai số tiếp theo là PID bảng và PID giải mã (0 nếu không có). Chế độ `anh` chụp từng bảng cao 846, 265 và 548 DIP bằng Windows Graphics Capture với hai ảnh mẫu và video. Chế độ `khung` chụp sáu ảnh cách nhau 4 giây. Đối chiếu bố cục trước bằng cùng ví dụ với `panel.rs` trước 4535686. Không mở thanh thật, không đọc phiên nhạc cá nhân.

## Bìa động giải mã bằng CPU, 27/12/2026

Bộ phát `IMFMediaEngine` trên GPU được thay bằng bộ giải mã H.264 của Windows chạy một luồng CPU và swap chain WARP. Đo trên Ryzen có AMD Radeon tích hợp, clip mức Vừa 394 × 526, chỉ tính tiến trình `--bia-dong`.

Bản thử riêng dựng release, bộ nhớ Private sau từng bước:

| Bước | GPU (MB) | CPU + WARP (MB) |
|---|---:|---:|
| Thiết bị D3D | 26,8 | 0,9 |
| Mở file, bộ giải mã | 28,4 | 5,1 |
| Có khung đầu | 63,9 | 15,6 |
| Đỉnh khi phát | 64,2 | 16,1 |

Cột GPU đo `IMFSourceReader` có DXVA, chưa đưa hình ra màn hình. Hai cột cộng dồn theo thứ tự khởi tạo khác nhau, nên chỉ so hai dòng cuối. Driver đồ hoạ và bộ giải mã GPU chiếm phần lớn RAM, không phải khung hình.

- Đặt số luồng giải mã bằng 1: CPU 2,96% một nhân. Để mặc định: 14,00%, RAM như nhau. Đây là số lấy mẫu theo nhịp 15,6 ms nên dao động mạnh (1–12% trên cùng một clip). Đo bằng `QueryProcessCycleTime` thì khoảng 11,2 triệu chu kỳ mỗi khung: giải mã 6,6, đổi màu 3,1, đưa ra 1,0, đọc file 0,5. Đổi màu sau đó chuyển sang SSE2, nhanh khoảng 2,2 lần khi đo riêng.
- Bộ giải mã giữ lại 16 khung. Khi lặp chỉ tua file về đầu, không xoá bộ giải mã. Thử ba vòng trên 24 clip trong bộ đệm: không mất khung nào ở chỗ nối.
- Mốc thời gian trong clip có vài khung trùng nhau ở ranh giới đoạn, nên nhịp phát theo tốc độ khung khai báo, không theo mốc.
- Màu so với bộ đổi màu của Windows trên 18 khung của ba clip: 13 khung khớp từng byte. Bốn khung lệch trung bình dưới 0,01, một khung lệch 0,999 trên 255, ở các điểm vượt dải màu.
- Ví dụ `bia_dong_ngoai`, bản dev: Private của tiến trình phụ 67,83 → 16,26 MB, khung đầu 590 → 201–285 ms.

## RAM sau nhiều lần mở bảng, 27/12/2026

Đo PrivateUsage (KiB) trên Windows 11 bằng ví dụ `do_ram lau 2000`, bản dev có SegmentHeap, không debug info hay incremental. Mỗi tiến trình mới giữ thanh mẫu, đợi một giây rồi lấy mốc trước khi mở bảng lần đầu. Trên desktop riêng, 200 lần cho từng nhóm gồm Cài đặt có cuộn, Alt+Tab, Điều khiển, Start, đổi bài và lời, ảnh kho tạm, thông báo, Trang chủ, Mã và Terminal. Chỉ dùng sự kiện nội bộ và dữ liệu giả. Chờ thêm 31,5 giây để qua hai hạn dọn. Bài thử kiểm tra lớp vẽ về 0, tối đa hai ảnh bìa và kho tạm còn sống, Private tăng tối đa 5 MiB.

| Phương án | Mới mở | Sau nghỉ | Commit trong vùng đặt trước 32 MiB sau nghỉ | Thời gian 2.000 lượt, ms |
|---|---:|---:|---:|---:|
| Mặc định A | 10620 | 24612 | 10940 | 65158 |
| Mặc định B | 9708 | 24576 | 10800 | 67318 |
| Đệm texture 1 MiB A | 10596 | 15048 | 1596 | 65476 |
| Đệm texture 1 MiB B | 10612 | 14988 | 1592 | 67716 |
| Đệm texture 256 KiB | 10640 | 14892 | 1004 | 62708 |
| Thêm HeapCompact, ClearResources(0), rồi tối ưu heap lần nữa | 10772 | 14440 | 748 | 64618 |
| Bản cuối 1 MiB, đã bỏ mã đo tạm | 10712 | 14924 | 1592 | 47514 |

Hai lượt 1 MiB giảm khoảng 9,4 MiB sau nghỉ. Giữ mức này để có chỗ tái dùng texture khi vẽ. Hạ tiếp còn 256 KiB chỉ bớt 96–156 KiB Private trong mẫu trên. Thời gian đo có tải khác trên máy, chưa đo độ mượt khi tương tác thật.

- Gắn bộ đếm tạm tại timer của WarpPainter, giữ nguyên ngưỡng note_freed và tuổi chữ. Trong lượt 1 MiB A, một lần dọn đi từ 53.536 xuống 37.380 KiB sau DXGI Trim, rồi 22.056 sau HeapOptimizeResources. Lần cuối từ 18.340 xuống 18.340 rồi 15.048. HeapCompact và ClearResources không giảm thêm ngay tại lần cuối của lượt thử riêng (16.384 trước và sau cả hai). Sau lần ClearResources trước đó, lần Trim kế tiếp mới thu hồi 7.000 KiB. Không thêm bước xoá toàn bộ đệm.
- Hai lượt A cùng còn 1.288 KiB cấp phát Rust so với 420 ban đầu, gồm bìa 400 KiB và ảnh kho tạm 225 KiB. Heap mặc định dùng/commit sau nghỉ lần lượt 3.468/6.336 và 3.412/6.308 KiB. Chênh lệch Private đi theo vùng 32 MiB của đường vẽ D2D/WARP. Các vùng đặt trước 16 MiB cũng xuất hiện khi chỉ chạy tìm tệp. Rust và COM cùng có thể dùng heap mặc định, không cộng dồn các số này. VirtualQueryEx không chỉ ra chủ của từng khối hay phân biệt chính xác phân mảnh với trang trống để tái dùng.
- Bản thật chỉ đọc số liệu. Trong 22 mẫu [ram] cuối, Private từ 32.014.336 lên 56.721.408 byte rồi quanh 57 triệu byte nhiều giờ, cuối 67.330.048 byte. Heap mặc định dùng/commit từ 13.307.285/16.904.192 lên 23.357.790/32.194.560 byte. Lúc kiểm tra có 41–44 luồng. Một mẫu có 41 vùng có trang bảo vệ (ước tính ngăn xếp) tổng 1.568 KiB commit. 68 vùng 64 KiB riêng gồm 59 đọc ghi và 9 có nhiều mức bảo vệ. Địa chỉ bắt đầu 24 luồng thuộc Pilune, 11 thuộc ntdll, 6 thuộc thư viện khác. Không gộp các vòng tin và I/O chặn vào luồng nền chung. Chưa chạy lại thanh thật 10,5 giờ hoặc xác định phần tăng của từng thư viện trên máy thật.

### Tìm tệp từ Start

Dùng `do_ram tim <kho thử>` với chỉ mục Git 50.000 đường dẫn dạng `lib/workspace/src/component/item_00000.rs`, cùng một blob rỗng. Tìm hai lần liên tiếp, nghỉ 16,5 giây rồi tìm lại. Có truy vấn Windows Search nên thời gian phụ thuộc hệ thống.

| KiB | Trước | Sau |
|---|---:|---:|
| Private trước tìm | 2268 | 2052 |
| Private sau lần hai | 12224 | 7272 |
| Rust sau lần hai | 7882 | 2737 |
| Private khi nghỉ | 12136 | 3444 |
| Rust khi nghỉ | 7882 | 2 |

Thay ba chuỗi mỗi tệp bằng hai dãy phân cách NUL cho mỗi kho, chỉ giữ tối đa tám kho đang tìm. Luồng tìm tệp được tạo lúc cần và thoát sau 15 giây rảnh, thả OLE DB và danh mục Git, giữ xếp hạng gần đây. Khi nghỉ còn 9 thay vì 10 luồng trong tiến trình thử. Lần tìm nóng mất 128 → 139 ms, lần tìm lại sau nghỉ 115 → 360 ms do cần mở lại và đọc chỉ mục. Thao tác chạy ngoài luồng giao diện. Không quy mức tiết kiệm trên kho giả này cho phiên thật.

## Chu kỳ CPU và số lần chờ, 27/12/2026

Bổ sung cho bảng “Đối chiếu nguồn đánh thức” phía trên. Đóng nghĩa là còn thấy thanh, mở là mở đúng nơi dùng dữ liệu. Chỉ tính nguồn đã bật. Dấu = giữ nhịp cột đóng. Chi phí là chu kỳ CPU mỗi lượt trên luồng gọi, dấu — là chưa đo. Nguồn theo sự kiện không tự đặt giờ lúc rảnh. Nhiều nguồn dùng chung một lần thức của Worker.

| Nguồn | Đóng | Mở | Chu kỳ/lượt |
|---|---|---|---:|
| Worker | Condvar tới hạn gần nhất trên lưới 2 s, nhận lệnh ngay | = | — |
| CPU, RAM và GPU | 2 s | Thêm tiến trình PDH 2 s sau mẫu đầu 300 ms, KMT ở thẻ GPU | 1.844.176 đóng, riêng KMT 51.753.989 |
| T3 | Mốc DB và WAL mỗi 2 s, đọc sau 2–6 s nếu có đổi | = | 516.117 hai mốc, 4.867.189 đọc ấm |
| Phiên, token và hook agent | Xét đuôi file 2 s nếu hiện agent, tìm lại 30 s, hook chờ pipe và dọn 30 s | Thêm đọc token theo yêu cầu | — |
| Thông báo | WinEvent gộp 60 ms, WAL 2 s, tìm lại host 10 s khi mất | = | 249.230 mốc, 2.368.095 với 30 tin giả |
| Cổng và Docker | Khi có agent và chưa theo dõi cổng, ghi cha con 10 s | 6 s và 16 s theo trang | 3.238.710 danh sách tiến trình, 2.507.823 danh sách cổng |
| Git và GitHub | Thư mục gộp 2 s, commit 5 phút, GitHub xét 30 s và tải 5–30 phút | Dự án 30 s, GitHub nếu cũ hơn 60 s | — |
| Hạn mức AI | Hạn 30 phút, mốc đặt lại hoặc sự kiện, hoãn khi vắng hoặc toàn màn hình | Xét tuổi dữ liệu 5 phút, Antigravity hơn 10 phút khi mở thẻ | — |
| Nhàn rỗi, nhắc nghỉ | 30 s | = | 94 đọc mốc nhập liệu |
| Mạng, ping, site | Byte 2 s, chọn card 30 s hoặc mất mạng, ping 20 s, site xét 2 s và thử 60 s hoặc sau khi ngắt nhịp | = | 163.363 đếm byte, 7.995.882 chọn card |
| Ổ đĩa, thùng rác, thông tin máy | 30 s | Thêm hoạt động đĩa 2 s | 1.503.021 danh sách ổ, 16.663.917 thùng rác |
| Pin, nguồn, cảm biến | Sự kiện nguồn, tiện ích pin 10 s, đầu thu HID theo sự kiện gộp 600 ms, hạn 5 phút, thử lại 15 s | Nguồn 10 s, nhiệt GPU theo thẻ máy | 856.768 pin |
| Lịch và múi giờ | Lịch xét 2 s, tải 15 phút hoặc theo yêu cầu, múi giờ 15 phút | = | — |
| Thời tiết, tin, thư, tiền tệ | Xét 30/30/30/60 s, bình thường tải 30 phút / 15 phút / 5 phút / 1 ngày | Theo hạn và yêu cầu | — |
| Plugin | Condvar tới hạn tiện ích đang dùng, giãn khi lỗi, đổi file gộp 300 ms | Xét lại khi cũ 30 s | — |
| Tiến trình, Tác vụ | Lịch sử tùy chọn 60 s | Mẫu đầu cách 160 ms, sau 1 s trừ thời gian xử lý, tạm dừng chờ Condvar | — |
| Đồng hồ, trạng thái | Đầu phút dung sai 500 ms, giây khi bật, hình nền gộp 300 ms, bàn phím theo foreground, WTS và registry theo sự kiện | Wi-Fi 2 s khi cần, Bluetooth gộp 200 ms, tai nghe 400 ms, âm thanh theo callback, WMI độ sáng theo yêu cầu | — |
| Cửa sổ, icon | ShellHook, WinEvent foreground, thu nhỏ, hiện/ẩn, đổi tên, cloak, vị trí cửa sổ trước, gộp 16/80 ms. Liên kết ghim 10 s, danh mục gộp 2 s, landing thử lại 3 s | Theo dõi biên khi cần, UIA Focus theo yêu cầu hạn 1,5 s | — |
| Khay | Kiểm HWND 1 s dung sai 100 ms, PID mỗi 5 lượt, icon theo tin, gộp 30 ms, khôi phục 2 s, dự phòng 3 s | Menu 100 ms | — |
| Phím, toàn màn hình | Luồng phím chờ tin, kiểm hook 6 s, chạm mép 50 ms khi bật và phù hợp | Alt+Tab kiểm 250 ms, chuyển 16 ms tối đa 800 ms | — |
| Nhạc | GSMTC theo sự kiện gộp 150 ms, giữ dừng 60 s, ổn định tua 1 s, sóng 100 ms khi thấy, lời theo câu kế | Tiến độ 1 s khi ô nhạc hiện, dừng sóng nếu mọi pill bị che, trả bìa sau 10 s | 3.251 lọc tiến độ mẫu |
| Timer UI | Một hạn gần nhất của wake_deadlines, đổi màn hình 200 ms, chuyển chỗ 620 ms, dọn lớp ẩn 15 s | Popup 150 ms, Tác vụ 1 s, terminal 16/140 ms, prompt 125 ms, chuyển trang 15 ms, thumbnail 30 ms, nhập 10 ms, tooltip 400 ms, cuộn kéo 16 ms | — |
| Clipboard, file, tải | Listener và I/O, thử ghim lại 2 s khi lỗi, writer thoát sau 2 s | Tải 1 s, Hyper 2 s khi có việc, chờ tốc độ theo kết nối | — |
| Lệnh tạm thời | Không lặp lúc nghỉ | Git 10/20 ms, plugin 15 ms, quota 10 ms, hỏi đáp 50 ms, OAuth 80/200 ms, mail và HTTP theo hạn, snapshot tối đa 800 ms, điều khiển cửa sổ 8–10 ms | — |
| Trợ thủ | Canh taskbar chờ handle/tin, AppBar thử lại 250 ms khi chưa ổn định, client quyền chờ sự kiện, khi nối chờ 200 ms, trợ thủ 30 ms | Cài đặt, sắp xếp, dọn và terminal chờ pipe, tiến trình hoặc hạn riêng. Sau dọn đo một lần sau 60 s | — |

### Kiểm tra thời gian chờ

- Ba mẫu chỉ đọc tiến trình thật qua QueryProcessCycleTime và QueryThreadCycleTime, dài 20,22 / 20,39 / 20,39 s, lần lượt 495 / 1.750 / 1.243 triệu chu kỳ tiến trình. Không biết trạng thái phát nhạc, bảng hay thao tác trong mẫu. Không dùng làm đối chứng sau sửa vì không được thay thanh thật.
- Trên luồng riêng mô phỏng bằng SetTimer trong 60,02 s, có 548 nhịp sóng và 59 nhịp kiểm bộ đo âm thanh. Bỏ timer thứ hai, trả thiết bị ngay khi sóng dừng hoặc đổi đầu ra. Không giảm tốc độ sóng. Kiểm hook 6 s, kiểm che Tác vụ 1 s và trả bìa 10 s dùng SetCoalescableTimer với dung sai 100 ms. Không đo số lần Windows thực sự gộp.
- Worker ẩn thanh, nguồn thanh 2 s, nguồn nền 10 s. Bài `worker::tests::hidden_bar_waits` đếm số lần vào wait_timeout cho ba lượt nền. Chạy riêng mã Worker bằng rustc --test, trước 11 lần trong 20,053 s, sau hai lượt cùng 2 lần trong 20,014 và 20,012 s. Có thể lệch một lần do luồng đo đọc trước hoặc sau khi Worker ngủ lại. Lượt cuối nhận mẫu sau 155 µs khi hiện thanh. Không cộng số này thành số chuyển ngữ cảnh của máy. Khi vẫn có nguồn hoạt động 2 s thì nhịp chung không giảm. Khóa máy dừng poll, mở khóa xử lý mỗi nguồn quá hạn một lượt, không chạy bù nhiều lượt.
- Bản test Cargo chạy lại riêng bài trên ghi 3 lần chờ trong 20,006 s, nhận mẫu sau 77 µs. Năm bài Worker thường cũng qua, gồm kiểm tra hiện lại trong khi chờ nguồn nền 60 s.

### Tách chi phí sóng, lời và tiến độ

Chạy `shell::timings::closed_cycles` với feature `measure`, `--ignored --exact --nocapture`. Bốn lượt mỗi bên trên desktop riêng, cửa sổ ngoài màn hình, hai màn hình mẫu. So với `f0c1139` trước thay đổi sóng. Đo QueryThreadCycleTime luồng UI, profile test, cùng kịch bản “Luồng giao diện khi đứng yên” ở trên. Một lượt phát lại một phút sự kiện, không chờ theo thời gian thực. Không tính đọc thiết bị, tiến trình giải mã, luồng khác hay GPU.

| Trung vị, triệu chu kỳ/phút mô phỏng | Trước | Sau |
|---|---:|---:|
| Không nhạc | 249,1 | 226,5 |
| Nhạc và lời | 888,5 | 767,2 |
| Riêng 600 bước sóng trong hàng trên | 244,0 | 165,2 |

- Dùng lại một ScalarKeyFrameAnimation cho hai mép của mỗi cột, cập nhật đích ở cùng mốc 1,0. Chỉ đổi mép khi pixel đích thay đổi. Giữ 100 ms và phản ứng với đỉnh âm thanh. Bản thử dùng biểu thức động tốn 264 triệu chu kỳ cho sóng nên đã bỏ. Bản cuối giảm khoảng 32% chi phí sóng ở lượt đo chính. Khi chạy thêm bốn lượt lúc Clippy đang chạy, trung vị sóng 189,5 triệu, tổng nhạc 883,1 triệu. Không quy chênh lệch lúc không nhạc cho thay đổi sóng. Chưa chứng minh giảm 50% toàn tiến trình ở cả hai trạng thái.
- Có nhạc vẫn dựng 20 thanh, 48 pill và vẽ 210 mặt cho hai màn hình. Không nhạc tương ứng 8, 8 và 114. Riêng thay 14 câu sau câu đầu mất trung vị 79,12 triệu chu kỳ, khoảng 5,65 triệu/câu cho hai pill, tính đoạn dựng và cập nhật giao diện. Không tính bơm tin sau đó. Bài kiểm tra 600 lần đổi chiều cao ở 125% DPI không vẽ lại mặt và khớp cây cuối.
- Khi đóng, không có Wake mỗi giây cho tiến độ. Nếu nguồn gửi vị trí mỗi giây đúng dự đoán, bài `media::tests::perf_poll_timeline` tốn 3.251 chu kỳ/mẫu gồm tạo dữ liệu giả, 100.000 mẫu không gửi thêm Event::Media sau mẫu đầu. Không tính COM của GSMTC. Phát lại riêng sáu lần ép gửi Media/phút để đo đường cập nhật, trung vị 60,83 triệu cho sáu lần, khoảng 10,14 triệu/lần. Không cộng với nhịp tiến độ bình thường.
- Các số nền dùng `perf_poll_*` của pilune-platform, từng tên đầy đủ với `--ignored --exact`. Máy 360 lượt, riêng CPU và RAM 89.712 chu kỳ, KMT 30 lượt. T3 2.000 lượt mốc và 50 lượt mỗi kiểu đọc, mở lại 42.455.913 chu kỳ so với 4.867.189 khi dùng lại. Mốc WAL thông báo 10.000, tin giả 500, nhàn rỗi 100.000, danh sách tiến trình 60, TCP 100, chọn card 100, byte 5.000, pin 100, ổ đĩa 500, thùng rác 30. Đây là chi phí các hàm đọc riêng lẻ, không cộng thành CPU tiến trình.

## Luồng giao diện khi đổi tiêu đề liên tục (27/12/2026)

Đo bằng QueryThreadCycleTime trên desktop riêng, bản test không tối ưu, không debug info.
So 5 cặp xen kẽ từ 7793636 (8d2778f thêm bộ đo) và bản cuối có bộ đếm WinEvent và ba tối ưu.
Mỗi lần phát lại khối lượng 10 giây theo nhịp ảo. Cộng chu kỳ các đoạn chạy riêng
trước khi lấy trung vị. Không tính WM_NULL đối chứng, khởi động hay phần tạo WinEvent kiểm tra.

| Khối lượng | Trước (triệu chu kỳ) | Sau | Giảm |
|---|---:|---:|---:|
| 125 lần cập nhật, 20 HWND, 80 NAMECHANGE mỗi lần | 386,2 | 56,0 | 85,5% |
| 125 lần cập nhật App và giao diện mẫu | 348,7 | 17,0 | 95,1% |
| Hai đoạn trên + 1.000 tin khay + hit-test và rê 125 Hz | 864,5 | 197,7 | 77,1% |
| Cùng tải, hit-test và rê 1.000 Hz | 959,1 | 301,7 | 68,5% |

Tổng 1.000 Hz từng cặp (triệu) là 1.059,7/301,7, 959,1/371,6, 1.082,0/324,3,
813,7/246,2 và 705,8/278,2. Sau sửa vẫn tốn chủ yếu ở WM_NCHITTEST, WM_MOUSEMOVE
và xử lý khay. Tin khay dùng danh sách ẩn giống nhau, không qua Explorer.
Không suy rộng sang CPU thực khi không có đợt đổi tên. Chưa đo trên bản đang chạy.

- `apps::tests::cpu_titles` trong pilune-platform phát 1.000 NotifyWinEvent giả,
  bơm sau mỗi 10 tin. Bản cuối trải đều trong khoảng một giây trước khi đo tiêu đề. Chính luồng đăng ký nhận đủ 1.000 callback trong lượt kiểm tra,
  500 bị loại theo object, 333 theo child, 167 qua lọc. Đây là tỷ lệ đầu vào tự chọn.
  Gọi trực tiếp mất khoảng 268/275/2.204 chu kỳ tương ứng ở lượt đầu, gồm bộ đếm test.
  Chỉ đọc lại tiêu đề nếu một HWND đổi tên, PID còn khớp và không xen thay đổi khác.
  Vẫn giữ timer 80 ms và nâng lên nhịp nhanh khi cần.
- `shell::timings::cpu_working` trong pilune với feature measure gửi tin đồng bộ
  đến HWND ngoài màn hình. Lượt nền đầu có 125 lần dựng thanh, 1.250 lần layout,
  không paint. Riêng bar 130 triệu, layout 97 triệu, pill 5,8 triệu. Lượt sau sửa
  không dựng, layout hay paint khi chỉ đổi tên. Lúc dựng ban đầu, diff 0,38 triệu,
  paint 11,1 triệu, cập nhật vùng 8,46 triệu, đặt độ mờ kính 0,02 triệu.
- `keys::tests::cpu_input` đo logic không cài hook, khoảng 611 chu kỳ/phím và
  106 chu kỳ/di chuyển. Hook chạy trên luồng riêng. Chưa tính CallNextHookEx hay
  chi phí Windows đánh thức luồng. Hook thông báo chỉ nghe PID của host.
- Chạy từng bài đo với tên đầy đủ và `--ignored --exact --nocapture`.
  Nhật ký CPU ghi tổng tích luỹ, rồi các khoảng vòng tin đến mốc đã kết thúc gần nhất.
  Nhóm lay gồm GetMessageW, WinEvent và tin đồng bộ trong lúc chờ. Sau dấu | là các
  nhóm chi tiết có thể lồng nhau, không cộng vào tổng. loc đếm lần lượt HWND rỗng,
  object sai, child sai và qua lọc. quet đo mọi lượt quét, mau-sukien chỉ tính số mẫu
  và chu kỳ mẫu (1/32 callback qua lọc). Không ghi nội dung hay HWND.

Đo bổ sung trong cùng 5 vòng, xen bản chỉ thêm đo trước bản cuối. Quét đầy đủ
125 lượt với 20 HWND giảm từ 150,6 xuống 132,7 triệu chu kỳ khi dùng lại cờ app
đã đọc trong cùng lượt duyệt, tránh hỏi lại DWM. Bốn cặp giảm, một cặp tăng.
Khoảng dao động 135–465 và 121–278 triệu. Phát 1.000 NotifyWinEvent trong khoảng
1,02 giây trên bản cuối tốn trung vị 128,7 triệu chu kỳ, gồm cả bên phát, bơm,
timer và chờ. Không dùng số đó làm chi phí riêng của callback. Trung vị gọi trực tiếp
callback hợp lệ là 2.420 chu kỳ khi lấy mẫu, so với 6.410 nếu đo từng callback.

Nhật ký 30 phút của 8d2778f chỉ có 103 lô app (372 triệu chu kỳ). Kịch bản ép đổi
tên trên đây dùng để kiểm tra đường xử lý đắt khi có tải. Cần đối chiếu các nhóm
vòng tin mới trên máy thật để xác định phần CPU còn thiếu khi dùng bình thường.

## Nút và trả lời thông báo trên pill (27/12/2026)

Đo trong cùng bản test debug, SQLite trong RAM, 30 toast văn bản giả, 3 cặp × 500 lượt đọc snapshot. Bản đối chứng dùng hàm đọc từ nhánh gốc với trường toast mặc định để cùng kiểu dữ liệu. Tổng thời gian từng đợt trước 443,47 / 442,80 / 450,22 ms, sau 411,89 / 463,61 / 471,10 ms. Trung vị 0,887 → 0,927 ms/lượt (+0,040 ms). Không có bằng chứng tăng tốc. Đoạn này không tính tra cứu COM, ứng dụng xử lý URI, icon, ghi registry hay vẽ. Tra cứu CLSID dùng chung trong một lần đọc theo ứng dụng, đăng ký mới dùng tín hiệu WAL sẵn có.

Thử COM qua CoRegisterClassObject với GUID ngẫu nhiên, callback nhận đúng app, đối số và cặp khoá/giá trị Unicode giả. Không thử app thật, cuộc gọi thật hoặc thao tác trên taskbar.

## Cài đặt dễ dùng hơn · 28/12/2026

Khảo sát trên dữ liệu mẫu 900 × 640. Trước khi sửa, Giao diện chiếm 6 khung, Start và phím chiếm 5. Nhạc, tải xuống và báo tin cùng nằm sau nút Cách hoạt động của Pill. Quyền quản trị xuất hiện trước các phím hay dùng, nhãn “Vỏ” khó hiểu và trang sắp xếp chưa có thư mục chỉ hiện hai nút. Kho tiện ích lặp nhiều hàng trước khi đến liên kết plugin. Bảng chọn ô Pill rút gọn tên dài bằng dấu ba chấm.

### 12 thao tác

Đếm từ trang Bố trí thanh theo ảnh và hành động gắn với từng nút. Mỗi ô là số lần bấm / số lần cuộn theo khung nhìn, gồm nút lưu hoặc xác nhận, kéo thanh trượt tính một lần. Không tính gõ chữ, hộp chọn tệp của Windows hoặc lấy đường dẫn từ Google. Ghim thực hiện qua menu ứng dụng trên thanh. Tổng cộng giảm từ 32 xuống 28 lần bấm và từ 13 xuống 0 lần cuộn. Đây là kiểm tra đường đi trên mẫu, chưa đo người dùng thật.

| Việc | Trước | Sau | Đường đi mới |
|---|---:|---:|---|
| Đổi chiều cao thanh | 2 / 3 | 2 / 0 | Cỡ và màu sắc → Chiều cao thanh |
| Đổi chủ đề hàng đầu | 2 / 0 | 2 / 0 | Cỡ và màu sắc → Chủ đề |
| Chọn hình nền trên máy | 2 / 0 | 2 / 0 | Hình nền → Chọn file |
| Tự ẩn thanh | 2 / 3 | 2 / 0 | Cỡ và màu sắc → Tự ẩn thanh |
| Tắt lời bài hát | 3 / 0 | 2 / 0 | Nhạc và lời → Lời bài hát |
| Tắt bìa động | 3 / 0 | 2 / 0 | Nhạc và lời → Bìa album động |
| Chỉ hiện trên pill | 3 / 1 | 2 / 0 | Thông báo → Chỉ hiện thông báo trên pill |
| Chặn một ứng dụng | 4 / 1 | 3 / 0 | Thông báo → Chặn ứng dụng → Lưu |
| Ghim hoặc bỏ ghim | 2 / 0 | 2 / 0 | Bấm phải biểu tượng → Ghim hoặc Bỏ ghim |
| Đổi phím Terminal | 3 / 3 | 3 / 0 | Phím tắt và Start → Sửa → Lưu |
| Nối Google Lịch | 3 / 1 | 3 / 0 | Lịch và thời tiết → Nối thêm lịch → Lưu |
| Đặt lại từ đầu | 3 / 1 | 3 / 0 | Riêng tư và đặt lại → Đặt lại từ đầu → Xác nhận |

### Chi phí dựng trang đầu

Dùng bản test không có thông tin gỡ lỗi. Mỗi phiên bản chạy 7 tiến trình độc lập. Mỗi tiến trình tạo cùng dữ liệu mẫu và bộ vẽ trước khi đo, dựng trang mặc định và tính bố cục 101 lần. Lấy trung vị theo tiến trình rồi lấy trung vị của 7 kết quả. Bộ nhớ tính bằng chênh lệch PrivateUsage trước và sau vòng lặp. Không đo khởi tạo cửa sổ, GPU, thao tác bàn phím thật hay bộ nhớ của Pilune đang chạy.

| Chỉ số | Trước | Sau |
|---|---:|---:|
| Dựng cây và bố cục | 2.077 µs | 1.390 µs |
| Bộ nhớ riêng tăng thêm | 2.724 KiB | 1.256 KiB |

Trang đầu chỉ dựng bốn tiện ích khi chưa lọc. Chọn nhóm, tìm kiếm hoặc bấm Xem tất cả tiện ích để xem phần còn lại. Kết quả có thể thay đổi theo tải máy. Khi mở toàn bộ danh sách, chi phí dựng các ô vẫn còn.

### Kiểm tra giao diện và cấu hình

Đối chiếu 39 ảnh trước và 82 ảnh sau, gồm trang thu gọn và mở rộng. Ba trang Cỡ và màu sắc, Nhạc và lời, Thông báo có thêm ảnh Việt và Anh ở 900 × 400, vẽ 150% trên nền tối và nền xanh sáng hơn. Đây là màu nền mẫu, không kiểm tra giao diện sáng của Windows. Khi đổi chiều cao, lời bài hát và thời gian hiện tin, dấu thay đổi và nút đặt lại xuất hiện. Chỉ các tuỳ chọn trong phạm vi đặt lại của trang được khôi phục. Các kết nối, quyền quản trị và dữ liệu riêng được giữ nguyên.

Bài kiểm tra đối chiếu 101 cặp mục và khoá viết trực tiếp trong mã giao diện cũ. Các khoá sinh động không thuộc danh sách tĩnh này. Kiểm tra riêng trên cây giao diện mẫu cho thao tác đặt lại và hoàn tác, tìm không dấu, vị trí nút và vùng bấm. Chạy lại cả ba crate sau khi cập nhật đường đi trong bài thử, 1.410 bài đạt, 60 bài bỏ qua. Một bài thử kho đăng nhập Windows lỗi ở lượt đầu và đạt ở lượt sau, chưa xác định nguyên nhân.

## Rà lỗi sau khi gộp · 28/12/2026

Đo bằng bài thử Rust với dữ liệu mẫu trên Windows. Mỗi tình huống dưới đây chạy một lượt trước và một lượt sau sửa, không đo CPU hoặc RAM của Pilune thật.

| Tình huống | Trước | Sau |
| --- | --- | --- |
| Banner, tệp ghi dở và hai phiên chồng nhau | 6/8 đạt | 8/8 đạt |
| Đổi thông báo cùng mã khi đang trả lời | Còn trang trả lời cũ | Đóng trang, xóa bản nháp, 0 lệnh gửi |
| Chọn lại trang vừa đặt lại | Mất bản hoàn tác | Giữ đến khi chuyển trang |
| Một khoảng hát trải qua nhiều dòng, rộng 110 px bố cục | Thiếu dòng | Đủ mọi dòng do DirectWrite trả về |
| Hai chữ kana có dấu kết hợp | 4 nhịp | 2 nhịp |

Credential Manager chỉ dùng tiền tố thử. Kiểm tra khóa riêng xác nhận bài xóa tiền tố không giữ khóa chung trước sửa và có giữ sau sửa. Phép thử tạm chạy hai luồng, mỗi luồng 32 lượt cố định, kiểm tra từng lần ghi, thay và xóa. Không thấy lần đọc cũ nào ở cả hai đợt, nên chưa xác nhận nguyên nhân của lần trượt trước đây. Đã bỏ phép đo tạm, giữ cả hai bài thử gốc.

Không chạy quy trình thay phiên thật, tắt máy, gỡ cài đặt, hook hệ thống, phát nhạc hoặc kích hoạt thông báo thật. Kiểm tra banner chỉ dùng HKCU\Software\PiluneTest.

Lượt cuối sau khi bỏ phép đo tạm đạt 44 bài core, 29 bài platform và 5 bài UI. Hai bài có dấu ignore giữ nguyên. Bài TitleBatch ở crate app đạt trong lượt kiểm tra riêng. Clippy toàn workspace với mọi target và -D warnings trả mã 0.

## CPU nền và tin khay, 28/12/2026

Đối chiếu mã từ 85c1da3. Số nền được giao của 5c4c3ff là 148 triệu chu kỳ/phút ở khay. Trong 30 phút có 12.670 tin 0x4EF và 6.982 tin WM_COPYDATA. Chưa biết tỷ lệ từng loại gói bên trong 0x4A.

- Mọi tin qua một khoá đếm mã trong BTreeMap (có thể cấp phát khi gặp mã mới), thêm bộ đếm nguyên tử theo nhóm. Không ghi nhật ký từng tin.
- 0x4EF hỏi trạng thái nhận thông báo. Kiểm PID đích, phân biệt tin hàng đợi (PostMessageW) và tin đồng bộ. Tin đồng bộ trùng cả hai tham số trong 250 ms lấy kết quả có sẵn. Trượt thì chuyển tiếp với hạn 1 giây. Không đọc icon, mở tiến trình hay phát sự kiện.
- 0x4A mượn tối đa 4 KiB. Hỏi vị trí icon khoá bản đồ vị trí, trả ngay khi biết. Hỏi appbar tra bộ nhớ đệm 250 ms theo mã và dữ liệu, riêng vị trí còn chép kết quả qua bộ nhớ chung. Tin sửa icon có thể cấp phát UTF-16 và String cho chú thích. Luôn chuyển tiếp tin icon kể cả bong bóng trùng, giữ kết quả đích và ngoại lệ lần thêm đầu. Không thể bỏ qua ảnh chỉ vì HICON trùng vì Windows có thể dùng lại handle.
- Ảnh màu có alpha so dấu vân tay điểm ảnh, kích thước và ô trước khi thu nhỏ. Ảnh cũ đọc cả mặt nạ. Chỉ tra thông tin tiến trình khi thêm, đổi chủ hoặc cập nhật bản dự phòng. Đổi đích bấm mới đồng bộ bảng đích khi sửa. Thay đổi thấy được đánh dấu bẩn và gộp sự kiện sau 30 ms khi không tạm dừng.

### Việc lúc yên và luồng chính

Đo release bằng QueryThreadCycleTime, trung vị 5 lần chạy riêng từng bài với --ignored --exact. Đơn vị chu kỳ/lượt. Không thay đổi thuật toán ở bảng này.

| Nguồn | Bài đo | Lượt mỗi lần | Trung vị |
|---|---|---:|---:|
| Mẫu máy khi đóng thẻ | machine::perf_poll_machine | 360 | 1.589.217 |
| Chỉ CPU và RAM | cùng bài | 360 | 116.675 |
| Riêng KMT | cùng bài | 30 | 50.049.129 |
| Mốc DB và WAL | agents::perf_poll_agents | 2.000 | 361.689 |
| Truy vấn T3 mở lại | cùng bài | 50 | 27.696.739 |
| Truy vấn T3 dùng lại | cùng bài | 50 | 6.849.539 |

- Worker chờ Condvar tới việc hoặc hạn gần nhất. Mỗi nhịp 2 giây khi thanh hiện có mẫu máy, mốc T3 nếu bật, WAL thông báo dự phòng, xét nhu cầu token, lưu lượng và hoạt động đĩa nếu dùng. Chi tiết các nguồn còn lại ở bảng nhịp phía trên. Mẫu máy khoảng 47,7 triệu chu kỳ/phút, vẫn dùng cho lịch sử CPU/GPU/RAM và kiểm tra RAM tự động khi đóng thẻ. KMT chỉ chạy khi xem GPU hoặc PerfLib không cho được số. Không bỏ lịch sử hay giãn nhịp.
- Hai mốc T3 khoảng 10,85 triệu chu kỳ/phút. Khi không đổi đã bỏ kết nối và không truy vấn. Theo dõi thư mục có thể nhận cả thay đổi tệp khác và không bảo đảm thấy từng lần ghi WAL khi tệp còn mở. Chưa có phép đo chứng minh thay bằng sự kiện vừa nhanh hơn vừa giữ độ trễ. Khi kết quả ổn định và T3 vẫn ghi, nhịp đọc giãn đến 6 giây. Token không quét khi danh sách trống. Chưa tìm thấy việc tốn trên ngưỡng có thể bỏ an toàn.
- Threadpool chờ vô hạn ở registry nền màn hình, radio, mic, camera và giao diện. Chờ tiến trình thoát là một lần. WinRT nhạc đăng ký thuộc tính, phát và dòng thời gian của phiên chính, chỉ theo dõi phát ở phiên khác. Các đăng ký được gỡ khi bỏ đối tượng. Không thấy timer định kỳ thừa trong các đường này. Chưa quy được chu kỳ từng luồng ntdll cho từng callback.
- main dùng GetMessageW. Bộ đếm re gồm di chuyển, hit-test và con trỏ, hen-gio là WM_TIMER, noi-bo gồm mọi mã từ WM_APP trở lên. Callback chạy trong khi chờ được tính vào lay. Số chung 63 triệu chu kỳ/phút không phân tách ba nhóm. Không có mẫu mới chỉ rõ phần thừa nên giữ nguyên.

### Nhận diện luồng

Đặt tên ở 20 vị trí tạo luồng trong platform, gồm phim, phim-gui, ghi-trang-thai, doi-cau-hinh, ghi-cau-hinh, sap-xep, chi-tiet-may và các luồng phụ trợ lệnh, terminal, mạng, plugin. Không đổi vòng chờ hay ưu tiên. Chưa xác định luồng Rust khoảng 50 triệu chu kỳ/phút trong bản thật là luồng nào.

files::tests::perf_startup_files, --ignored --exact, release, 5 lần mỗi bên, mỗi lần mở 6 kho tạm. Trung vị số luồng ghi trạng thái và theo dõi cấu hình có tên tăng từ 0/12 lên 12/12. Thời gian mở 112,09 → 133,90 ms, khác tải biên dịch nên không suy ra chi phí đặt tên. Mục tiêu là nhận diện, không tính là giảm CPU. Không cài hook để đo tên hai luồng phím.

### Phát lại tin khay

Bài tray::host::replay::cycles, --ignored --exact, release. Hai HWND_MESSAGE ngoài màn hình, cùng một luồng nhận, luồng gửi riêng. Đích giả trả 37 và đếm số lần chuyển tiếp. Dùng QueryThreadCycleTime cho luồng nhận, tính cả GetMessageW và đích giả. Không chạy Shell_TrayWnd, Explorer hay vòng hẹn giờ thật. Tạm dừng phát sự kiện, kiểm cờ thay đổi. Chạy 5 cặp đảo thứ tự trước/sau, mỗi số là trung vị của 5 trung vị, mỗi lần 7 lô × 1.000 tin sau làm nóng. Có tải biên dịch đồng thời trong một phần phép đo.

| Chu kỳ/tin | Trước | Sau |
|---|---:|---:|
| 0x4EF trùng | 66.263 | 67.587 |
| 0x4EF khác tham số | 87.532 | 90.102 |
| 0x4A hỏi trạng thái appbar trùng | 64.152 | 66.655 |
| 0x4A sửa chú thích trùng | 98.601 | 104.512 |
| 0x4A bong bóng lặp | 104.765 | 106.266 |
| 0x4A ảnh và chú thích trùng | 436.082 | 368.508 |

Dùng lại một DC bộ nhớ riêng trên luồng khay, trả khi đổi màn hình hoặc thoát luồng. Vẫn lấy bitmap mới từ GetIconInfo mỗi lần và so điểm ảnh trước khi thu nhỏ. Ảnh giảm ở cả 5 cặp (406.123 → 311.389, 416.664 → 323.730, 436.082 → 421.446, 485.275 → 374.127, 441.362 → 368.508). Chênh hai trung vị 67.574 chu kỳ/tin, giảm 15,5%. Đạt khoảng 5 triệu chu kỳ/phút nếu có 74 tin ảnh/phút, tương ứng khoảng 32% tổng 0x4A ở mẫu được giao. Chưa biết tỷ lệ thật. Không quy mức giảm này cho toàn khay.

Các hàng không có ảnh không đi qua DC và dao động theo tải. Giữ nguyên đường trả lời sớm 250 ms, không mở rộng thời hạn. Không bỏ kiểm PID, không chặn chuyển tiếp icon hay bong bóng. Chênh lớn nhất của các hàng 0x4A không ảnh là 5.911 chu kỳ, tương ứng khoảng 1,38 triệu/phút nếu toàn bộ 0x4A đều như hàng đó. Chưa có bằng chứng để thêm bộ nhớ đệm cho chú thích hoặc đổi bộ đếm tin.

## Di chuột đánh thức luồng chính, 28/12/2026

Đếm WinEvent thụ động 40 giây trên máy thật khi có di chuột: hook vị trí của cửa sổ đang dùng nhận 8.598 sự kiện con trỏ (hwnd rỗng, OBJID_CURSOR) và chỉ 11 sự kiện cửa sổ. Hook đổi tên toàn máy, đã bỏ trước đó, chỉ có 91 sự kiện con trỏ, nên nó không phải nguồn chính như ghi nhận ban đầu.

Windows không cho lọc theo đối tượng. Lúc chuột đi, Pilune gỡ hook và xem khung cửa sổ đang dùng mỗi 150 ms. Con trỏ đứng yên khoảng 1 giây thì nghe lại, nên lúc yên không có nhịp hẹn giờ nào.

`apps::tests::cpu_cursor`, --ignored --exact, bản debug, 1.000 sự kiện giả trong 5 giây, 5 cặp xen kẽ. Trung vị chu kỳ luồng nhận mỗi 5 giây: 206.060.320 → 18.191.417 (giảm 91%). Số lần bị gọi: 1.000 → 31. Cặp đầu của đường cũ chỉ nhận 431 sự kiện. Chưa đo trên bản chạy thật.

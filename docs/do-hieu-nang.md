# Đo hiệu năng

Máy đo: hai màn hình 1920×1080, 16 luồng, 16 GB RAM, Windows 11 26300.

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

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

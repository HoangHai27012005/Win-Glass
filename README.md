# Pilune

Thanh thay taskbar cho Windows 11, dành cho việc coding. Viết bằng Rust.

- Thanh trên cùng màn hình, ở giữa là một viên pill hiện giờ, nhạc, hẹn giờ, mã đăng nhập và trạng thái của các agent AI.
- Hạn mức Claude, Codex và Antigravity, đọc thẳng từ từng công cụ. Có thể bật T3 Code làm nguồn thay thế.
- Tìm kiếm bằng phím Win và Alt+Tab có ảnh cửa sổ.
- Hàng app phóng to theo chuột như Dock của macOS, dừng chuột trên app thì xem trước được các cửa sổ của nó.
- Dự án Git đang làm, PR và CI trên GitHub, cổng dev, container Docker, server cần theo dõi, thời gian code.
- Khay hệ thống, Control Center, CPU, GPU, RAM và dọn RAM.
- Kho tạm nhớ 30 mục vừa chép, chỉ giữ trong RAM.
- 33 tiện ích bật tắt tuỳ ý: lịch tháng có âm lịch, thời tiết, không khí, mặt trời, mặt trăng, tỷ giá, tin tức, giờ thế giới, bấm giờ, đếm ngược, nghỉ mắt, mạng, độ trễ, ổ đĩa, pin, thời gian dùng máy, đổi đơn vị, lấy màu, ghi chú và đồ nghề code (JSON, Base64, băm, UUID, giờ Unix, JWT).
- 25 plugin kèm sẵn: Stripe, Polar, Lemon Squeezy, Gumroad, Paddle, Dodo, Shopify, Linear, Vercel, Sentry, Supabase, Resend, Plausible, DataFast, Dub, YouTube, npm, crates.io, PyPI, LeetCode, DeepSeek, OpenRouter, tiền số, cổ phiếu và trạng thái dịch vụ. Tự viết thêm bằng một file `plugin.toml`, xem [docs/plugin.md](docs/plugin.md).
- Đổi hình nền từng màn hình từ tranh CC0, Wallhaven hoặc thư mục ảnh của bạn.
- Màu của thanh đi theo hình nền.

## Trạng thái

Chạy được hằng ngày trên Windows 11, đang trong giai đoạn dùng thử. Giao diện mẫu nằm ở [docs/mockup/index.html](docs/mockup/index.html), số đo RAM và CPU ở [docs/do-hieu-nang.md](docs/do-hieu-nang.md).

## Build và chạy

Cần Rust 1.100 trở lên và Visual Studio Build Tools.

```
cargo build --release -p pilune
target\release\pilune.exe             chạy, taskbar của Windows tạm ẩn
target\release\pilune.exe --restore   thoát và trả lại taskbar
```

Pilune tắt đột ngột thì một tiến trình canh chừng tự trả lại taskbar rồi mở lại thanh.

Chuột phải vào pill rồi chọn **Cài đặt Pilune** để đổi vị trí thanh, thứ tự cụm, màu nhấn, tiện ích và plugin. Mọi thứ nằm trong `%APPDATA%\Pilune\config.toml`, sửa tay rồi lưu file cũng áp dụng ngay. Khoá API cất trong Windows Credential Manager, không nằm trong file. GitHub cần lệnh `gh` đã đăng nhập, phần Docker chỉ hiện khi Docker đang chạy.

## Nguồn gốc

Mockup dùng font Hanken Grotesk, icon Fluent và Phosphor, tranh CC0 của Bảo tàng Nghệ thuật Cleveland. Giấy phép nằm ở [docs/mockup/assets/GIAY-PHEP.md](docs/mockup/assets/GIAY-PHEP.md).

Mã nguồn tự viết từ đầu. Có học hỏi cách làm từ [PixelPerch](https://github.com/Rover1218/PixelPerch), [RustyFiles](https://github.com/gelenmedya/rustyfiles), [rusty-windows](https://github.com/shawshanker18/rusty-windows), [frame-rust](https://github.com/aliumutidiz/frame-rust), [Hyperbox](https://github.com/daedlock/hyperbox) và [Mem Reduct](https://github.com/henrypp/memreduct).

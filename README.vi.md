# Pilune

[English](README.md) · [Đóng góp](CONTRIBUTING.md) · [Bảo mật](SECURITY.md)

Pilune là thanh thay taskbar Windows 11 viết bằng Rust, đang trong giai đoạn dùng thử. Bạn có thể mở ứng dụng, xem trước cửa sổ, dùng khay hệ thống và xem giờ, nhạc, hẹn giờ trên pill. Các tiện ích tuỳ chọn hiển thị tình trạng máy, dự án Git và hạn mức công cụ lập trình.

![Thanh với mức âm lượng nhạc và ứng dụng đã ghim](docs/anh/bar.png)

![Tiện ích tiến độ ngày, tháng và năm](docs/anh/progress.png)

Cả hai ảnh đều do bài thử dựng bằng dữ liệu mẫu.

Đổi ngôn ngữ trong Cài đặt → Giao diện hoặc đặt `ngon_ngu` trong `[giao_dien]` thành `"tu_dong"` (theo Windows), `"vi"` hoặc `"en"`.

## Cài và trả lại taskbar

Dùng bản `Pilune-Setup.exe` từ nguồn tin cậy hoặc tự dựng theo hướng dẫn bên dưới. Kiểm tra tuỳ chọn chạy cùng Windows trước khi cài. Bộ cài chép chương trình vào `%LOCALAPPDATA%\Programs\Pilune` của người dùng hiện tại, tạo lối tắt Start rồi mở Pilune. Khi chạy, Pilune ẩn taskbar Windows. Để dừng Pilune và trả lại taskbar, chạy lệnh sau trong PowerShell.

```powershell
& "$env:LOCALAPPDATA\Programs\Pilune\pilune.exe" --restore
```

Nếu chạy trực tiếp bản tự dựng, dùng `.\target\release\pilune.exe --restore` tại thư mục gốc của kho. Để gỡ, vào Cài đặt Windows → Ứng dụng → Ứng dụng đã cài đặt. Bạn có thể chọn xoá cả cấu hình và khoá đã lưu.

## Quyền quản trị

Pilune chạy quyền thường. Khi bật công tắc trợ thủ quyền quản trị, Windows hỏi UAC một lần. `pilune-clean.exe` cài `%ProgramFiles%\Pilune Helper\pilune-helper.exe` và đăng ký tác vụ `Pilune Helper <SID>` cho người dùng hiện tại. Trợ thủ chỉ báo phím tắt Pilune, đưa cửa sổ lên trước, yêu cầu đóng cửa sổ của chính bạn và dọn RAM. Buộc tắt, xoá file cần quyền cao và sửa mục khởi động vẫn xin quyền riêng từng lần. Xem [Bảo mật](SECURITY.md).

## Dữ liệu rời khỏi máy

Kết nối phụ thuộc vào tính năng và tài khoản đang dùng. Máy chủ có thể thấy địa chỉ IP của bạn.

- Thời tiết và chất lượng không khí gửi tên nơi tìm kiếm hoặc toạ độ đến Open-Meteo. Tra IP ngoài dùng ipwho.is, đo độ trễ gửi ping đến 1.1.1.1, tỷ giá lấy từ API tiền tệ trên jsDelivr.
- Tra nhạc gửi tên bài, nghệ sĩ, album hoặc thời lượng đến Apple Music/iTunes và LRCLIB. Hình nền lấy từ Bảo tàng Nghệ thuật Cleveland, Wallhaven và máy chủ ảnh của họ.
- Tin và lịch truy cập URL RSS/Atom và ICS đã chọn. Thư dùng thông tin đăng nhập để kết nối máy chủ IMAP. Theo dõi trang web, tìm kiếm và tải file kết nối tới đích bạn chọn. Công cụ tìm kiếm nhận từ khoá. Hyperdownload trên máy có thể nhận liên kết và torrent.
- GitHub CLI hỏi thông tin PR và kiểm tra CI theo kho. Tính năng hạn mức gọi công cụ trên máy như Claude Code, Codex, Antigravity hoặc T3 Code. Trò chuyện gửi nội dung hội thoại đến CLI hoặc API HTTPS đã chọn. Các công cụ này có thể kết nối dịch vụ của họ.
- Plugin gửi trường cấu hình, khoá API và truy vấn đến dịch vụ tương ứng. Đăng nhập có thể kết nối nhà cung cấp OAuth như Google. Plugin đi kèm hỗ trợ Stripe, Polar, Lemon Squeezy, Gumroad, Paddle, Dodo Payments, Shopify, Linear, Vercel, Sentry, Supabase, Resend, Plausible, DataFast, Dub, Instagram, X, Google Analytics, Search Console, YouTube, npm, crates.io, PyPI/PyPI Stats, LeetCode, DeepSeek, OpenRouter, CoinGecko và Twelve Data. Thẻ trạng thái hỏi GitHub, Claude, OpenAI, Cloudflare, npm, Vercel và Supabase. Xem [cấu hình plugin](crates/platform/plugin) trước khi bật. Plugin tự thêm có thể chạy lệnh hoặc gọi máy chủ MCP.

## Dựng từ mã nguồn

Cần Windows 11, Rust stable (MSVC), Visual Studio Build Tools với Desktop development with C++ và Windows SDK. Mở PowerShell ở thư mục gốc của kho.

```powershell
cargo build --locked --release -p pilune -p pilune-clean
.\tools\dong-goi.ps1
```

Lệnh đầu dựng hai file chạy trong `target\release`. Nếu dùng trực tiếp, đặt trợ thủ cạnh ứng dụng. Script tạo bộ cài `dong-goi\Pilune-Setup.exe`.

## Nguồn cảm hứng và giấy phép

Xem [giấy phép bên thứ ba](GIAY-PHEP.md) và [nguồn hình mẫu](docs/mockup/assets/GIAY-PHEP.md). Mã Pilune dùng [GPL-3.0-or-later](LICENSE). Tên và logo sản phẩm như Windows, GitHub, Claude và ChatGPT thuộc các chủ sở hữu tương ứng, chỉ dùng để nhận diện. Việc sử dụng không hàm ý quan hệ hợp tác hoặc chứng thực.

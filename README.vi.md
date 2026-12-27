<div align="center">

<img src="docs/mockup/assets/pilune.svg" width="96" alt="">

# Pilune

**Thanh thay taskbar cho Windows 11: nhanh, đẹp, làm cho người viết code.**

[![Build](https://github.com/JunnDung/pilune/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/JunnDung/pilune/actions/workflows/ci.yml)
[![License: GPL-3.0-or-later](https://img.shields.io/badge/license-GPL--3.0--or--later-e09a78)](LICENSE)
![Windows 11](https://img.shields.io/badge/Windows-11-2b7de9)
![Rust](https://img.shields.io/badge/Rust-stable-b7410e)
[![Good first issues](https://img.shields.io/github/issues/JunnDung/pilune/good%20first%20issue?label=good%20first%20issues&color=7057ff)](https://github.com/JunnDung/pilune/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22)

[Cài đặt](#cài-đặt) · [Tính năng](#tính-năng) · [Đóng góp](CONTRIBUTING.md) · [Plugin](docs/plugin.md) · [English](README.md)

</div>

<img src="docs/media/demo.webp" width="100%" alt="Pilune mở bảng chính, agent, Start và Control Center">

> [!NOTE]
> Pilune còn mới. Bản này đang chạy trên máy người viết nhưng chưa thử trên nhiều máy khác. Nếu gặp lỗi, bạn [báo giúp](https://github.com/JunnDung/pilune/issues/new/choose) nhé. Một lệnh là taskbar Windows trở lại bất cứ lúc nào.

## Vì sao có Pilune

Taskbar Windows cho biết app nào đang mở. Pilune cho biết thêm bạn đang làm gì: bài hát, hẹn giờ, agent đang chờ duyệt, server ở cổng 5173, hạn mức AI còn bao nhiêu. App viết hoàn toàn bằng Rust, vẽ qua Direct2D và Windows.UI.Composition, không dùng Electron hay web view.

Trên máy phát triển, Pilune dùng **16,5 MB** RAM riêng và **0,055 %** CPU khi đang phát nhạc, có đủ các nhóm tiện ích ([cách đo](docs/do-hieu-nang.md)).

## Tính năng

Trong ô Tập trung, chọn 15, 25, 50 phút hoặc tự nhập. Bấm hình trăng bên cạnh một việc để bắt đầu 25 phút. Vào Cài đặt → Ứng dụng để chọn app và tên miền cần thu nhỏ trong phiên. Danh sách ban đầu trống. Bạn có thể cho dùng lại 5 phút từ pill, xem biểu đồ 7 ngày và bật nghỉ 5 phút, hoặc 15 phút sau mỗi 4 phiên hoàn tất trong ngày.

Bấm Tham gia trong lịch để mở cuộc họp HTTPS. Đổi giờ nhắc trong cài đặt lịch. Mục Riêng tư cho phép sao lưu rồi đặt lại cấu hình và chọn xoá khoá Pilune.

Chọn Đặt tên theo nội dung trong lịch sử ảnh. Tự đặt tên mặc định tắt.

Thu nhỏ hoặc đổi định dạng ảnh từ Kệ, bản xem trước clipboard hay lịch sử ảnh chụp. Bấm pill để mở thư mục.

Thêm ô Nhắc lời vào bảng hoặc mở từ Nút nhanh. Lưu kịch bản, bấm phím cách để tạm dừng, mũi tên trái để đọc lại, lên hoặc xuống để đổi tốc độ.

| | |
|---|---|
| <img src="docs/media/music.jpg" alt="Nhạc, màu theo bìa và lời chạy theo bài"><br>**Nhạc, màu theo bìa và lời chạy theo bài** | <img src="docs/media/agents.jpg" alt="Agent, hạn mức AI, cổng và Git"><br>**Agent, hạn mức AI, cổng và Git** |
| <img src="docs/media/start.jpg" alt="Start tìm ra ngay"><br>**Start tìm ra ngay** | <img src="docs/media/control.jpg" alt="Control Center, âm lượng từng app"><br>**Control Center, âm lượng từng app** |
| <img src="docs/media/plugins.jpg" alt="29 plugin, mỗi plugin một file TOML"><br>**29 plugin, mỗi plugin một file TOML** | <img src="docs/media/switch.jpg" alt="Alt+Tab có ảnh xem trước và lọc"><br>**Alt+Tab có ảnh xem trước và lọc** |
| <img src="docs/media/widgets.jpg" alt="46 tiện ích, từ thời tiết tới thời gian dùng máy"><br>**46 tiện ích, từ thời tiết tới thời gian dùng máy** | <img src="docs/media/themes.jpg" alt="1.276 chủ đề, hoặc màu theo hình nền"><br>**1.276 chủ đề, hoặc màu theo hình nền** |

- **Pill** hiện giờ, nhạc, hẹn giờ và thông báo, rê chuột là bung thành bảng đầy đủ.
- **Khay hệ thống, Start và Control Center riêng**, trên mọi màn hình, ở mép trên hoặc dưới.
- **Thư** hiện người gửi, tiêu đề và ngày của thư chưa đọc. Vào Cài đặt → Lịch và thời tiết → Thư để thêm hòm thư. Gmail, iCloud và Yahoo dùng được mật khẩu ứng dụng. Với hòm thư khác, Pilune tự tìm máy chủ IMAP. Đăng nhập Microsoft và Google qua trình duyệt cần [đăng ký ứng dụng](docs/dang-ky-dang-nhap.md).
- **Gói đăng ký** trong Cài đặt → Lịch và thời tiết. Chọn dịch vụ hoặc nhập tên, ngày gia hạn (ngày/tháng/năm) và số tiền nếu muốn. Pill nhắc lúc 9 giờ địa phương, mặc định trước 3 ngày và đúng hạn. Tổng tháng và năm hiện tại tách riêng từng loại tiền.
- **29 plugin** cho Stripe, Vercel, Sentry, Linear, npm, crates.io và nhiều dịch vụ khác. [Tự viết](docs/plugin.md) chỉ cần một file TOML.
- **Tiếng Anh và tiếng Việt**, đổi trong Cài đặt → Giao diện.

Mọi ảnh ở đây do chính bộ vẽ của Pilune dựng từ dữ liệu mẫu. [Bài thử dựng cảnh](crates/app/tests/canh.rs) bấm nút thật để tới từng cảnh.

## Cài đặt

Pilune cần Windows 11 (x64). Tải `Pilune-Setup.exe` ở [Releases](https://github.com/JunnDung/pilune/releases) hoặc [tự dựng](#dựng-từ-mã-nguồn). Bộ cài chỉ cài cho người dùng hiện tại, không cần quyền quản trị. Bộ cài chưa có chữ ký số nên SmartScreen có thể cảnh báo. Hãy so mã SHA-256 trên trang phát hành trước khi chạy.

**Muốn lấy lại taskbar Windows**, chạy lệnh này trong PowerShell, hoặc gỡ Pilune trong Cài đặt Windows → Ứng dụng:

```powershell
& "$env:LOCALAPPDATA\Programs\Pilune\pilune.exe" --restore
```

Pilune không gửi dữ liệu đo đạc. [PRIVACY.md](PRIVACY.md) liệt kê mọi kết nối của từng tính năng, [SECURITY.md](SECURITY.md) giải thích trợ thủ quyền quản trị tuỳ chọn.

## Dựng từ mã nguồn

Cài Rust stable (MSVC), Visual Studio Build Tools với *Desktop development with C++* và Windows SDK, rồi chạy:

```powershell
git clone https://github.com/JunnDung/pilune
cd pilune
cargo build --locked --release -p pilune -p pilune-clean
.\target\release\pilune.exe            # mở
.\target\release\pilune.exe --restore  # tắt và trả lại taskbar
```

`.\tools\dong-goi.ps1` dựng bộ cài.

## Đóng góp

Lúc này, báo lỗi từ máy khác là giúp nhiều nhất, nhất là máy có màn hình lạ, tỉ lệ phóng khác, laptop hoặc bản Windows khác. Muốn viết mã thì chọn một [việc dễ bắt đầu](https://github.com/JunnDung/pilune/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22), đọc [CONTRIBUTING.md](CONTRIBUTING.md) và [cấu trúc dự án](docs/architecture.md). Viết tiếng Việt hay tiếng Anh đều được.

## Giấy phép và ghi công

Pilune dùng giấy phép [GPL-3.0-or-later](LICENSE). Xem [giấy phép bên thứ ba](GIAY-PHEP.md) và [nguồn hình](docs/mockup/assets/GIAY-PHEP.md). Tranh nền là *View of Schroon Mountain* của Thomas Cole (1838), Bảo tàng Nghệ thuật Cleveland, CC0. Tên và logo sản phẩm thuộc về chủ sở hữu, chỉ dùng để nhận biết, không hàm ý hợp tác hay chứng thực.

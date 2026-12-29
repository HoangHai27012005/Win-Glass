<div align="center">

<img src="docs/mockup/assets/win-glass.svg" width="88" alt="Win Glass">

# Win Glass

**Màn hình chính Liquid Glass & Thanh Shell siêu nhẹ cho Windows 11.**<br>
*Biến Desktop thành không gian kính mờ kiểu HyperOS / iPadOS, chỉ ~71 MB RAM — tối ưu đặc biệt cho những máy cần hiệu năng thực.*

[![Build](https://github.com/HoangHai27012005/Win-Glass/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/HoangHai27012005/Win-Glass/actions/workflows/ci.yml)
[![License: GPL-3.0-or-later](https://img.shields.io/badge/license-GPL--3.0--or--later-e09a78)](LICENSE)
![Windows 11](https://img.shields.io/badge/Windows-11-2b7de9)
![Rust Native](https://img.shields.io/badge/Rust-Direct2D%20%2B%20Composition-b7410e)
![RAM ~71 MB](https://img.shields.io/badge/RAM-~71%20MB%20Private-2ea043)

[**English (`README.en.md`)**](README.en.md) · [**Trang web**](https://hoanghai27012005.github.io/Win-Glass/vi/) · [Điểm nổi bật](#điểm-nổi-bật-của-win-glass) · [Hiệu năng thực tế](#hiệu-năng--mức-tiêu-thụ-tài-nguyên) · [Cài đặt & Sử dụng](#cài-đặt--sử-dụng) · [Khôi phục 1 lệnh](#khôi-phục-windows-gốc-bất-cứ-lúc-nào) · [Build từ mã nguồn](#dựng-từ-mã-nguồn)

</div>

---

<img src="docs/media/win-glass/home-live.png" width="100%" alt="Win Glass chạy thực tế trên Windows 11 với hiệu ứng Liquid Glass HostBackdropBrush, 19 widget hệ thống, đề xuất ứng dụng thông minh và thanh điều hướng 4 chiều">

> [!TIP]
> **Triết lý của Win Glass:** Khác với các bản mod giao diện nặng nề chạy trên nền WebView2 / Electron (ngốn 300–700 MB RAM), **Win Glass** phát triển theo hướng riêng từ nền tảng mã nguồn mở [Pilune](https://github.com/JunnDung/pilune): đưa trọn vẹn **Màn hình chính Desktop (Home Screen), Ngăn ứng dụng liên tục, 19 Widget kính mờ trực tiếp và Thanh điều khiển thông minh** lên Windows 11 bằng **100% Rust native + Direct2D + `Windows.UI.Composition`**, giữ máy luôn mát, nhẹ và phản hồi tức thì.

---

## Điểm nổi bật của Win Glass

### 1. Màn hình chính Liquid Glass thật trên nền Windows 11
- **Hiệu ứng kính mờ GPU (`HostBackdropBrush`):** Mọi thẻ widget, thư mục và viền bo squircle của icon ứng dụng đều lấy độ mờ trực tiếp từ bộ ghép hình DWM của Windows 11 (giữ nguyên nét icon gốc của ứng dụng, chỉ nâng cấp khung kính mờ và góc bo tinh tế).
- **Tự động ẩn icon Desktop truyền thống gọn gàng:** Khi bật Win Glass, các biểu tượng lộn xộn trên Desktop cũ được ẩn an toàn và tự động trả lại nguyên trạng ngay khi bạn tắt hoặc chạy lệnh `--restore`.
- **Không trùng lặp thông tin:** Tự động ẩn cụm đồng hồ/thời tiết đầu trang nếu bạn đã đặt widget tương ứng trên trang, đồng bộ thông minh giữa thanh Bar và Dock để không lặp lại icon đã ghim.

### 2. 19 Tiện ích (Widgets) trực tiếp — Dữ liệu thật từ Windows
Toàn bộ widget hoạt động thật với phần cứng và hệ thống trên máy của bạn, không phải widget trang trí tĩnh:

<img src="docs/media/win-glass/widgets-showcase.png" width="100%" alt="Bộ tiện ích hệ thống trực tiếp trên Win Glass: Đề xuất ứng dụng, Ổ đĩa & Thùng rác, Mạng trực tiếp, Âm lượng, Kho tạm, Chụp màn OCR và Bluetooth">

| Nhóm | Tiện ích tích hợp |
|---|---|
| **Truy cập nhanh (`1×1`)** | **Dọn RAM 1 chạm**, **Khóa máy**, **Wi-Fi**, **Bluetooth**, **Ánh sáng đêm (Night Light)**, **Chụp vùng màn hình & OCR lấy chữ** |
| **Gợi ý & Điều khiển (`4×1`, `2×1`)** | **Đề xuất hay dùng** *(tự học từ tần suất mở app, cửa sổ đang chạy và ghim, tự lọc bỏ bloatware)*, **Thanh Âm lượng** *(hỗ trợ lăn chuột chỉnh nhanh)*, **Hẹn giờ Tập trung (Pomodoro)** |
| **Hệ thống & Công việc (`2×2`, `4×2`)** | **Ổ đĩa & Thùng rác**, **Tốc độ Mạng trực tiếp (biểu đồ ↓/↑)**, **Kho tạm (Clipboard gần đây)**, **Trình phát nhạc**, **Thời tiết & AQI**, **Đồng hồ lớn**, **Lịch & Âm lịch**, **Ghi chú nhanh**, ** Theo dõi CPU/RAM/GPU**, **Hạn mức AI Coding** |

<img src="docs/media/win-glass/widget-picker.png" width="100%" alt="Bảng Thêm tiện ích trực quan trên Win Glass với cơ chế chống trùng lặp trên cùng một trang">

### 3. Ngăn ứng dụng (App Drawer) lưới liên tục & Thư mục thông minh
- **Lưới liên tục kiểu POCO / HyperOS:** Toàn bộ ứng dụng xếp liền mạch không bị đứt dòng theo từng chữ cái, đi kèm thanh cuộn nhanh **A–Z**, bộ lọc danh mục (*Tất cả, Truyền thông, Giải trí, Công việc, Công cụ*), lọc theo màu sắc icon và tìm kiếm tiếng Việt **không cần gõ dấu** (*gõ `coc coc` ra `Cốc Cốc`, `quan ly` ra `Quản lý tác vụ`*).
- **Thư mục `2×2` & `1×1` linh hoạt:** Gom nhiều ứng dụng vào thư mục kính mờ, đổi kích thước nhanh ngay trên màn hình chính, đổi tên hoặc thêm/bớt ứng dụng dễ dàng.

<img src="docs/media/win-glass/app-drawer.png" width="100%" alt="Ngăn ứng dụng lưới liên tục với lớp nền kính mờ độ tương phản cao, đề xuất hay dùng và thanh nhảy chữ A-Z">

### 4. Điều hướng 4 chiều & Menu chuột phải kiểu cảm ứng điện thoại
- **Điều hướng kép (Chuột + Bàn phím):** Cụm nút kính mờ **`‹` `•` `›` `⌃` `⌄`** ngay trên màn hình để chuyển trang trái/phải, cuộn danh sách lên/xuống — kết hợp phím cứng **`←` `→` `↑` `↓` `PageUp` `PageDown` `Esc`** và con lăn chuột.
- **Chuột phải = Nhấn giữ màn hình điện thoại:** Bấm chuột phải vào khoảng trống Desktop, vào từng App, Thư mục hoặc Widget để mở ngay menu ngữ cảnh tại con trỏ (thêm tiện ích, sửa bố cục, đổi cỡ thư mục, chuyển trang, chạy quyền Admin, mở vị trí file, gỡ cài đặt...).

### 5. Thanh Bar, Viên thuốc thông minh (Pill) & Bộ công cụ đầy đủ
Bên cạnh Màn hình chính, Win Glass kế thừa trọn vẹn sức mạnh thanh trạng thái:
- **Thanh Taskbar & Pill trung tâm:** Xem lời bài hát chạy từng chữ (LRCLIB), trả lời thông báo ngay trên pill, xem trước cửa sổ khi rê chuột, hỗ trợ sẵn bộ gõ tiếng Việt (**UniKey, EVKey, OpenKey**).
- **Control Center, Clipboard 30 mục, Chụp màn hình vẽ/làm mờ/OCR, Quản lý tác vụ 30 ngày lịch sử & Dọn rác an toàn.**

---

## Hiệu năng & Mức tiêu thụ tài nguyên

Win Glass được tối ưu đặc biệt cho laptop văn phòng, máy đa nhiệm nhiều tab và cả những máy cấu hình vừa phải muốn giao diện đẹp mà không hy sinh tốc độ:

| Hạng mục | Thông số đo thực tế trên Windows 11 (`1920×1080`, 125% DPI) |
|---|---|
| **Tổng RAM riêng (Private Memory)** | **~71 MB** cho toàn bộ hệ thống *(tiến trình giao diện chính ~66.5 MB + 2 tiến trình canh giữ ~2.2 MB/tiến trình)* |
| **Dung lượng file chạy (`pilune.exe`)** | **~24.6 MB** *(độc lập hoàn toàn, không cần cài `.NET`, `Node.js` hay `WebView2`)* |
| **Bộ nhớ đệm & Cấu hình** | **~14 MB** *(lịch sử hiệu năng tự động giới hạn trần dưới 6 MB trong 30 ngày)* |
| **CPU khi chạy nền (Idle)** | **~0.0% – 0.1%** *(chỉ vẽ lại đúng vùng có thay đổi, không chạy vòng lặp 60 FPS ngầm)* |
| **Chế độ Chơi game / Fullscreen** | **Tự động ngắt hiệu ứng kính mờ nền** và chỉ bật cảm biến cho đúng loại widget đang hiển thị trên trang hiện tại, nhường 100% GPU/CPU cho game hoặc ứng dụng toàn màn hình |
| **Tương thích phần cứng đa dạng** | Tự động thích nghi trên PC để bàn không có Pin / Wi-Fi / Bluetooth; tự động lùi về nền bán trong suốt mượt mà nếu máy tắt hiệu ứng trong suốt của Windows |

---

## Cài đặt & Sử dụng

### Cách 1: Tải bản dựng sẵn (Khuyên dùng)
1. Yêu cầu: **Windows 11 (x64)** (cũng tương thích chế độ fallback trên Windows 10).
2. Vào mục [**Releases**](https://github.com/HoangHai27012005/Win-Glass/releases) để tải bộ cài hoặc file chạy thực thi.
3. Mở ứng dụng — Win Glass sẽ tự quét ứng dụng thật trên máy của bạn để dựng bố cục Màn hình chính và hàng **Đề xuất** ngay trong lần đầu tiên (không cần quyền Quản trị viên).

> [!NOTE]
> **Tương thích cấu hình cũ:** Win Glass giữ nguyên đường dẫn cấu hình `%APPDATA%\Pilune` và tên tiến trình nội bộ `pilune.exe` để người dùng đang sử dụng bản trước đó chuyển sang **không bị mất cài đặt, ghi chú, bố cục trang hay lịch sử sử dụng**.

### Khôi phục Windows gốc bất cứ lúc nào
Nếu bạn muốn tạm tắt Win Glass và trả lại Taskbar + Icon Desktop mặc định của Windows 11 ngay lập tức, chỉ cần chạy 1 dòng lệnh trong PowerShell (hoặc bấm thoát trong menu):

```powershell
# Nếu chạy từ thư mục vừa build hoặc bản portable:
.\pilune.exe --restore

# Nếu cài qua bộ cài mặc định:
& "$env:LOCALAPPDATA\Programs\Pilune\pilune.exe" --restore
```

*(Ngoài ra, Win Glass có tiến trình bảo vệ tự động: nếu ứng dụng bị đóng đột ngột, Taskbar và Icon Desktop gốc của Windows sẽ tự động bật lại ngay).*

---

## Dựng từ mã nguồn

Yêu cầu môi trường:
- **Rust stable** (`x86_64-pc-windows-msvc`)
- **Visual Studio 2022 Build Tools** (chọn workload *Desktop development with C++* kèm **Windows 11 SDK**)

```powershell
git clone https://github.com/HoangHai27012005/Win-Glass.git
cd Win-Glass

# Build bản tối ưu hóa (Release)
cargo build --locked --release -p pilune -p pilune-clean

# Chạy thử nghiệm trực tiếp
.\target\release\pilune.exe

# Dừng và khôi phục màn hình Windows gốc
.\target\release\pilune.exe --restore
```

Muốn đóng gói thành bộ cài độc lập `Setup.exe`, chạy thêm:
```powershell
.\tools\package.ps1
```

---

## Phím tắt nhanh

| Phím tắt | Chức năng |
|---|---|
| **Chuột phải lên Màn hình chính** | Mở menu ngữ cảnh nhanh cho Màn hình / App / Thư mục / Widget |
| **`←` / `→`** *(khi ở Màn hình chính)* | Chuyển trang Màn hình chính trái / phải |
| **`↑` / `↓` / `PageUp` / `PageDown`** | Cuộn Ngăn ứng dụng, Thư mục, Bảng tiện ích hoặc Cài đặt |
| **`Win`** | Mở bảng tìm kiếm nhanh Start |
| **`Win + A`** / **`Win + N`** / **`Win + V`** | Mở Control Center / Thông báo / Kho tạm (Clipboard) |
| **`Alt + Tab`** | Chuyển cửa sổ trực quan kèm lọc nhanh bằng bàn phím |
| **`Ctrl + Shift + Esc`** | Mở Trình quản lý tác vụ tích hợp |
| **`Print Screen`** | Chụp vùng màn hình, vẽ ghi chú, làm mờ & trích xuất chữ OCR |

*(Mọi phím tắt đều có thể bật/tắt hoặc trả lại cho Windows trong phần **Cài đặt → Phím tắt**).*

---

## Quyền riêng tư & Giấy phép

- **100% Offline-first & Không thu thập dữ liệu (Zero Telemetry):** Không yêu cầu tài khoản, không theo dõi người dùng. Chi tiết các kết nối mạng tùy chọn (như dự báo thời tiết, lời bài hát) đều được liệt kê minh bạch trong [PRIVACY.md](PRIVACY.md) và [SECURITY.md](SECURITY.md).
- **Giấy phép & Ghi công:** Phát hành theo giấy phép mã nguồn mở [**GPL-3.0-or-later**](LICENSE). Dự án được phát triển và tùy biến hướng trải nghiệm **Liquid Glass Desktop Home & tối ưu tài nguyên** dựa trên nền tảng gốc tuyệt vời của [Pilune](https://github.com/JunnDung/pilune) cùng các thư viện mã nguồn mở trong [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

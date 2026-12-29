<div align="center">

<img src="docs/mockup/assets/win-glass.svg" width="88" alt="Win Glass">

# Win Glass

**Màn hình chính Liquid Glass & Thanh Shell siêu nhẹ cho Windows 11.**<br>
*Biến Desktop thành không gian kính mờ kiểu HyperOS / iPadOS, chỉ ~71 MB RAM, tối ưu đặc biệt cho những máy cần hiệu năng thực.*

[![Build](https://github.com/HoangHai27012005/Win-Glass/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/HoangHai27012005/Win-Glass/actions/workflows/ci.yml)
[![License: GPL-3.0-or-later](https://img.shields.io/badge/license-GPL--3.0--or--later-e09a78)](LICENSE)
![Windows 11](https://img.shields.io/badge/Windows-11-2b7de9)
![Rust Native](https://img.shields.io/badge/Rust-Direct2D%20%2B%20Composition-b7410e)
![RAM ~71 MB](https://img.shields.io/badge/RAM-~71%20MB%20Private-2ea043)

[**English (`README.en.md`)**](README.en.md) · [**Trang web**](https://hoanghai27012005.github.io/Win-Glass/vi/) · [Hướng dẫn 60s](#hướng-dẫn-nhanh-60-giây) · [Điểm nổi bật](#điểm-nổi-bật-của-win-glass) · [Hiệu năng](#hiệu-năng--mức-tiêu-thụ-tài-nguyên) · [FAQ](#câu-hỏi-thường-gặp--xử-lý-sự-cố) · [Kiến trúc](#kiến-trúc-dự-án)

</div>

---

<img src="docs/media/win-glass/home-live.png" width="100%" alt="Win Glass chạy thực tế trên Windows 11 với hiệu ứng Liquid Glass HostBackdropBrush, 19 widget hệ thống, đề xuất ứng dụng thông minh và thanh điều hướng 4 chiều">

> [!TIP]
> **Triết lý của Win Glass:** Khác với các bản mod giao diện nặng nề chạy trên nền WebView2 / Electron (ngốn 300-700 MB RAM), **Win Glass** phát triển theo hướng riêng từ nền tảng mã nguồn mở [Pilune](https://github.com/JunnDung/pilune): đưa trọn vẹn **Màn hình chính Desktop (Home Screen), Ngăn ứng dụng liên tục, 19 Widget kính mờ trực tiếp và Thanh điều khiển thông minh** lên Windows 11 bằng **100% Rust native + Direct2D + `Windows.UI.Composition`**, giữ máy luôn mát, nhẹ và phản hồi tức thì.

---

## Hướng dẫn nhanh 60 giây

1. **Mở ứng dụng:** Chạy bộ cài `Win-Glass-Setup.exe` (hoặc `Pilune-Setup.exe`, không cần quyền Quản trị viên). Win Glass tự quét ứng dụng đã cài để tạo bố cục Màn hình chính và hàng **Đề xuất** ngay lập tức.
2. **Bật / tắt Màn hình chính bất cứ lúc nào:** Mở **Cài đặt → Tổng quan** và gạt công tắc **Màn hình chính**. Khi tắt hoặc thoát, icon Desktop Windows gốc tự động hiện lại an toàn.
3. **Tùy biến bằng chuột phải:** Nhấn chuột phải vào khoảng trống trên Màn hình chính, biểu tượng ứng dụng, thư mục hoặc tiện ích để thêm widget, vào chế độ chỉnh sửa bố cục, kéo thả qua lại giữa các trang, đổi cỡ thư mục hoặc mở vị trí file.
4. **Tìm nhanh & mở ứng dụng:** Nhấn nút **`⌃`** để mở **Ngăn ứng dụng**, **`⌄`** để mở **Tìm kiếm** trên Home, hoặc phím **`Win`** để mở Start.
5. **Khôi phục Windows gốc trong 1 lệnh:** Chạy `.\pilune.exe --restore` (hoặc `& "$env:LOCALAPPDATA\Programs\Pilune\pilune.exe" --restore`).

---

## Điểm nổi bật của Win Glass

### 1. Màn hình chính Liquid Glass thật trên nền Windows 11
- **Hiệu ứng kính mờ GPU (`HostBackdropBrush`):** Mọi thẻ widget, thư mục và viền bo squircle của icon ứng dụng lấy độ mờ trực tiếp từ bộ ghép hình DWM của Windows 11 (giữ nguyên nét icon gốc, chỉ nâng cấp khung kính mờ và góc bo tinh tế).
- **Công tắc Màn hình chính tức thì:** Bật/tắt **Màn hình chính** ngay trong **Cài đặt → Tổng quan**, tự động đồng bộ ẩn/hiện icon Desktop Windows an toàn khi bật, tắt hoặc chạy `--restore`.
- **Trang trống thân thiện & kéo thả đa trang:** Khi tạo hoặc dọn sạch một trang, màn hình hiển thị gợi ý rõ ràng kèm hai nút *Thêm tiện ích* và *Thêm ứng dụng*. Trong chế độ chỉnh sửa, có thể kéo thả trực tiếp mục lên số trang `1..N`, nút `+` hoặc mép trái/phải màn hình; nếu trang hiện tại đầy, mục mới tự động đặt sang trang còn chỗ (hoặc tạo trang mới).
- **Không trùng lặp thông tin:** Tự động ẩn cụm đồng hồ/thời tiết đầu trang nếu bạn đã đặt widget tương ứng trên trang, đồng bộ thông minh giữa thanh Bar và Dock để không lặp lại icon đã ghim.

### 2. 19 Tiện ích (Widgets) trực tiếp: Dữ liệu thật từ Windows
Toàn bộ 19 widget kết nối dữ liệu thật từ phần cứng/hệ thống và **mọi widget đều bấm mở chi tiết được** (bao gồm Đồng hồ lớn, Hẹn giờ Tập trung, Âm lượng và phân trang tài khoản trực tiếp trên widget **Hạn mức AI**):

<img src="docs/media/win-glass/widgets-showcase.png" width="100%" alt="Bộ tiện ích hệ thống trực tiếp trên Win Glass: Đề xuất ứng dụng, Ổ đĩa & Thùng rác, Mạng trực tiếp, Âm lượng, Kho tạm, Chụp màn OCR và Bluetooth">

| Nhóm | Tiện ích tích hợp |
|---|---|
| **Truy cập nhanh (`1×1`)** | **Dọn RAM 1 chạm**, **Khóa máy**, **Wi-Fi**, **Bluetooth**, **Ánh sáng đêm (Night Light)**, **Chụp vùng màn hình & OCR lấy chữ** |
| **Gợi ý & Điều khiển (`4×1`, `2×1`)** | **Đề xuất hay dùng** *(tự học từ tần suất mở app, cửa sổ đang chạy và ghim, tự lọc bỏ bloatware)*, **Thanh Âm lượng** *(hỗ trợ lăn chuột chỉnh nhanh & bấm mở chi tiết)*, **Hẹn giờ Tập trung (Pomodoro)** |
| **Hệ thống & Công việc (`2×2`, `4×2`)** | **Ổ đĩa & Thùng rác**, **Tốc độ Mạng trực tiếp (biểu đồ ↓/↑)**, **Kho tạm (Clipboard gần đây)**, **Trình phát nhạc**, **Thời tiết & AQI**, **Đồng hồ lớn**, **Lịch & Âm lịch**, **Ghi chú nhanh**, **Theo dõi CPU/RAM/GPU**, **Hạn mức AI Coding** *(phân trang tài khoản trực tiếp trên widget)* |

<img src="docs/media/win-glass/widget-picker.png" width="100%" alt="Bảng Thêm tiện ích trực quan trên Win Glass với tìm kiếm trực tiếp, bộ lọc danh mục và huy hiệu trang khác">

- **Bảng Thêm tiện ích (Widget Picker) nâng cấp:** Tích hợp **ô tìm kiếm trực tiếp**, **bộ lọc danh mục**, **huy hiệu trang khác (`Trang N`)** cho biết tiện ích đang nằm ở trang nào để tránh đặt trùng, và trạng thái rỗng thân thiện kèm nút *Xóa bộ lọc*.

### 3. Ngăn ứng dụng (App Drawer) lưới liên tục & Thư mục thông minh
- **Lưới liên tục kiểu POCO / HyperOS:** Toàn bộ ứng dụng xếp liền mạch không bị đứt dòng theo từng chữ cái, đi kèm thanh cuộn nhanh **A–Z**, bộ lọc danh mục (*Tất cả, Truyền thông, Giải trí, Công việc, Công cụ*), lọc theo màu sắc icon và tìm kiếm tiếng Việt **không cần gõ dấu** (*gõ `coc coc` ra `Cốc Cốc`, `quan ly` ra `Quản lý tác vụ`*).
- **Độ tương phản chuẩn WCAG AA:** Chữ, nhãn và nút bấm đạt chuẩn tương phản rõ ràng trên cả nền tối lẫn nền sáng; khi không có kết quả phù hợp hiển thị trạng thái rỗng kèm nút *Xóa bộ lọc*.
- **Thư mục `2×2` & `1×1` linh hoạt:** Gom nhiều ứng dụng vào thư mục kính mờ, có **biểu tượng gợi ý đổi tên**, nút **Bung ra** khả dụng cho mọi thư mục khác rỗng, đổi kích thước nhanh và thêm/bớt ứng dụng dễ dàng.

<img src="docs/media/win-glass/app-drawer.png" width="100%" alt="Ngăn ứng dụng lưới liên tục với lớp nền kính mờ độ tương phản cao, đề xuất hay dùng và thanh nhảy chữ A-Z">

### 4. Điều hướng 4 chiều & Menu chuột phải đối xứng
- **Điều hướng kép (Chuột + Bàn phím):** Cụm nút kính mờ **`‹` `•` `›` `⌃` `⌄`** ngay trên màn hình (**`‹` / `›`** chuyển trang trái/phải, **`⌃`** mở Ngăn ứng dụng, **`⌄`** mở Tìm kiếm trên Home; kết hợp **`↑` `↓` `PageUp` `PageDown` `Esc`** và con lăn chuột để cuộn trong các bảng phủ).
- **Menu chuột phải kiểu cảm ứng điện thoại:** Bấm chuột phải vào khoảng trống Desktop, từng App, Thư mục hoặc Widget để mở menu ngữ cảnh tại con trỏ với các hành động đối xứng: *Đưa lên trước*, *Đưa ra sau*, *Chuyển sang trang mới*, *Chuyển trang trước / kế*, thêm tiện ích, sửa bố cục, đổi cỡ/bung thư mục, chạy quyền Admin, mở vị trí file hoặc gỡ cài đặt.

### 5. Thanh Bar, Viên thuốc thông minh (Pill) & Bộ công cụ đầy đủ
- **Thanh Taskbar & Pill trung tâm:** Xem lời bài hát chạy từng chữ (LRCLIB), trả lời thông báo ngay trên pill, xem trước cửa sổ khi rê chuột, hỗ trợ sẵn bộ gõ tiếng Việt (**UniKey, EVKey, OpenKey**) và đổi ngôn ngữ bàn phím 1 chạm.
- **Control Center, Clipboard 30 mục, Chụp màn hình vẽ/làm mờ/OCR, Quản lý tác vụ 30 ngày lịch sử & Dọn rác an toàn.**

---

## Hiệu năng & Mức tiêu thụ tài nguyên

| Hạng mục | Thông số đo thực tế trên Windows 11 (`1920×1080`, 125% DPI) |
|---|---|
| **Tổng RAM riêng (Private Memory)** | **~71 MB** cho toàn bộ hệ thống *(tiến trình giao diện chính ~66.5 MB + 2 tiến trình canh giữ ~2.2 MB/tiến trình)* |
| **Dung lượng file chạy (`pilune.exe`)** | **~24.6 MB** *(độc lập hoàn toàn, không cần cài `.NET`, `Node.js` hay `WebView2`)* |
| **Bộ nhớ đệm & Cấu hình** | **~14 MB** *(lịch sử hiệu năng tự động giới hạn trần dưới 6 MB trong 30 ngày)* |
| **CPU khi chạy nền (Idle)** | **~0.0% – 0.1%** *(chỉ vẽ lại đúng vùng có thay đổi, không chạy vòng lặp 60 FPS ngầm)* |
| **Chế độ Chơi game / Fullscreen** | **Tự động ngắt hiệu ứng kính mờ nền** và chỉ bật cảm biến cho đúng loại widget đang hiển thị trên trang hiện tại |
| **Tương thích phần cứng đa dạng** | Tự động thích nghi trên PC để bàn không có Pin / Wi-Fi / Bluetooth; tự động lùi về nền bán trong suốt mượt mà nếu máy tắt hiệu ứng trong suốt của Windows |

---

## Cài đặt & Sử dụng

### Cách 1: Tải bản dựng sẵn (Khuyên dùng)
1. Yêu cầu: **Windows 11 (x64)** (tương thích chế độ nền bán trong suốt trên Windows 10).
2. Vào mục [**Releases**](https://github.com/HoangHai27012005/Win-Glass/releases) để tải **`Win-Glass-Setup.exe`** hoặc **`Pilune-Setup.exe`** (hai file cài đặt tương đương do `tools/package.ps1` xuất đồng thời).
3. Mở ứng dụng: không cần quyền Quản trị viên, Win Glass tự quét ứng dụng thật trên máy để dựng Màn hình chính và hàng **Đề xuất**.

> [!NOTE]
> **Tương thích cấu hình cũ:** Win Glass giữ nguyên đường dẫn cấu hình `%APPDATA%\Pilune` và tên tiến trình nội bộ `pilune.exe` để người dùng đang sử dụng bản trước đó chuyển sang **không bị mất cài đặt, ghi chú, bố cục trang hay lịch sử sử dụng**.

### Khôi phục Windows gốc bất cứ lúc nào
```powershell
.\pilune.exe --restore

& "$env:LOCALAPPDATA\Programs\Pilune\pilune.exe" --restore
```
*(Ngoài ra, tiến trình bảo vệ tự động sẽ bật lại Taskbar và Icon Desktop Windows gốc nếu ứng dụng bị đóng đột ngột).*

---

## Phím tắt nhanh

| Phím tắt | Chức năng |
|---|---|
| **Chuột phải lên Màn hình chính** | Mở menu ngữ cảnh nhanh cho Màn hình / App / Thư mục / Widget |
| **`←` / `→`** *(khi ở Màn hình chính)* | Chuyển trang Màn hình chính trái / phải |
| **`⌃` / `⌄`** *(cụm điều hướng trên Home)* | `⌃` mở Ngăn ứng dụng · `⌄` mở Tìm kiếm trên Home |
| **`↑` / `↓` / `PageUp` / `PageDown`** | Cuộn bên trong các bảng phủ (Ngăn ứng dụng, Thư mục, Widget Picker, Cài đặt) |
| **`Win`** | Mở bảng tìm kiếm nhanh Start |
| **`Win + A`** / **`Win + N`** / **`Win + V`** | Mở Control Center / Thông báo / Kho tạm (Clipboard) |
| **`Alt + Tab`** | Chuyển cửa sổ trực quan kèm lọc nhanh bằng bàn phím |
| **`Ctrl + Shift + Esc`** | Mở Trình quản lý tác vụ tích hợp |
| **`Print Screen`** | Chụp vùng màn hình, vẽ ghi chú, làm mờ & trích xuất chữ OCR |

*(Mọi phím tắt đều có thể bật/tắt hoặc trả lại cho Windows trong **Cài đặt → Start (mục Phím tắt)**).*

---

## Câu hỏi thường gặp & Xử lý sự cố

- **Hiệu ứng kính mờ không hiện hoặc trông đặc hơn bình thường?**
  Win Glass dùng `HostBackdropBrush` của Windows 11 DWM. Nếu máy đang tắt *Hiệu ứng trong suốt (Transparency effects)* trong Windows Settings, chạy trên phiên Remote Desktop, bật chế độ tiết kiệm pin hoặc đang chạy ứng dụng toàn màn hình, giao diện sẽ tự động lùi về nền bán trong suốt để giữ mượt và dễ đọc.
- **Tại sao một số ứng dụng tôi ghim lên thanh Bar lại không xuất hiện trong Dock trên Home?**
  Để tránh lặp icon gây rối mắt, các ứng dụng đã ghim trên thanh Bar được tự động đồng bộ ẩn khỏi Dock ở Màn hình chính. Bạn vẫn có thể mở chúng từ thanh Bar, Ngăn ứng dụng hoặc đặt thủ công lên trang.
- **Widget Hạn mức AI báo không có nguồn dữ liệu?**
  Widget này chỉ đọc thông tin từ các nguồn CLI AI cục bộ đã đăng nhập sẵn trên máy (không yêu cầu nhập khóa API vào Win Glass và không gửi dữ liệu ra bên ngoài). Nếu có nhiều tài khoản, dùng nút phân trang trực tiếp ngay trên thẻ widget.
- **Cách quay lại giao diện Windows 11 mặc định hoàn toàn?**
  Chạy `.\pilune.exe --restore` (hoặc `& "$env:LOCALAPPDATA\Programs\Pilune\pilune.exe" --restore`). Lệnh này khôi phục Taskbar, vùng làm việc và toàn bộ icon Desktop gốc ngay lập tức.

---

## Kiến trúc dự án

Mã nguồn được giữ gọn gàng, tách lớp rõ ràng theo mô hình một chiều để dễ đọc và bảo trì:

**Luồng dữ liệu:** `Action → Msg → App::on → Effect → Event`

1. Giao diện phát sinh **`Action`** (chưa chứa logic hệ thống).
2. **`Msg`** chuẩn hóa hành động và sự kiện đầu vào.
3. **`pilune-core`** xử lý thuần túy trong **`App::on`**, trả về trạng thái mới cùng danh sách **`Effect`**.
4. **`pilune-platform`** thực thi **`Effect`** (Win32, DWM, COM, Registry, mạng, file) trên luồng phù hợp rồi gửi ngược **`Event`** về ứng dụng.
5. **`pilune-ui`** & **`pilune`** kết xuất cây nút Direct2D + `Windows.UI.Composition` theo vùng thay đổi.

| Crate | Thư mục | Vai trò |
|---|---|---|
| `pilune-core` | `crates/core` | Trạng thái ứng dụng, `Action`/`Msg`/`Effect`/`Event`, cấu hình TOML, bố cục Home, đa ngôn ngữ Việt/Anh |
| `pilune-platform` | `crates/platform` | Tích hợp Windows 11 native (Win32, WinRT, DWM, COM, âm thanh, Wi-Fi, Bluetooth, OCR, Task Manager, khay hệ thống) |
| `pilune-ui` | `crates/ui` | Bộ dựng giao diện Direct2D, Composition `HostBackdropBrush`, bố cục lưới, đo chữ, icon vector và hiệu ứng lò xo |
| `pilune` | `crates/app` | Tiến trình chính (`pilune.exe`), vòng lặp cửa sổ và toàn bộ view (Home, Drawer, Widget Picker, Bar, Pill, Settings...) |
| `pilune-clean` | `crates/clean` | Tiến trình dọn dẹp hệ thống an toàn và hỗ trợ thao tác tác vụ nền |
| `pilune-setup` | `crates/setup` | Bộ cài đặt độc lập nhúng binary release, không yêu cầu quyền Quản trị viên |

---

## Dựng từ mã nguồn

Yêu cầu môi trường:
- **Rust stable** (`x86_64-pc-windows-msvc`)
- **Visual Studio 2022 Build Tools** (workload *Desktop development with C++* kèm **Windows 11 SDK**)

```powershell
git clone https://github.com/HoangHai27012005/Win-Glass.git
cd Win-Glass

cargo build --locked --release -p pilune -p pilune-clean

cargo clippy --workspace --all-targets -- -D warnings

cargo test --workspace

.\target\release\pilune.exe

.\target\release\pilune.exe --restore
```

Đóng gói đồng thời **`dist\Win-Glass-Setup.exe`** và **`dist\Pilune-Setup.exe`**:
```powershell
.\tools\package.ps1
```

---

## Quyền riêng tư & Giấy phép

- **100% Offline-first & Không thu thập dữ liệu (Zero Telemetry):** Không yêu cầu tài khoản, không theo dõi người dùng. Chi tiết các kết nối mạng tùy chọn (dự báo thời tiết, lời bài hát) được liệt kê minh bạch trong [PRIVACY.md](PRIVACY.md) và [SECURITY.md](SECURITY.md).
- **Giấy phép & Ghi công:** Phát hành theo giấy phép mã nguồn mở [**GPL-3.0-or-later**](LICENSE). Dự án được phát triển và tùy biến hướng trải nghiệm **Liquid Glass Desktop Home & tối ưu tài nguyên** dựa trên nền tảng gốc của [Pilune](https://github.com/JunnDung/pilune) cùng các thư viện mã nguồn mở trong [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

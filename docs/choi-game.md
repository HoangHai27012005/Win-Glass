# Game nháy đen khi bấm Alt+Tab hoặc phím Windows

Chọn **Không viền** vẫn có thể gặp hiện tượng này. Khi một cửa sổ che lên game, Windows có thể đổi cách ghép hình. Game cũng có thể tự dừng vẽ khi mất tiêu điểm. Để phân biệt, thử giữ Alt+Tab rồi bấm Esc, sau đó thử thả Alt để chuyển hẳn sang ứng dụng khác. So sánh với cùng hai thao tác khi đã thoát Pilune.

## Nên thử gì trước?

Ghi lại lựa chọn cũ. Mỗi lần chỉ đổi một mục, mở lại game rồi thử cả lúc rời và quay về. Nếu không đỡ hoặc hình giật, trả lại lựa chọn cũ.

1. **Màn hình có G-SYNC**. Nếu đang dùng cho cả cửa sổ, vào **NVIDIA Control Panel → Display → Set up G-SYNC**, chọn **Full screen mode** rồi **Apply**. [NVIDIA khuyên thử cách này](https://www.nvidia.com/content/Control-Panel-Help/vLatest/en-us/mergedProjects/nvdsp/To_use_variable_refresh_rates.htm) khi ứng dụng dạng cửa sổ gặp vấn đề. Lựa chọn này ảnh hưởng cả ứng dụng khác.
2. **Game OpenGL hoặc Vulkan trên NVIDIA**. Vào **Manage 3D settings → Program Settings**, chọn đúng chương trình chạy game. Nếu có **Vulkan/OpenGL present method**, thử **Prefer layered on DXGI Swapchain** rồi **Apply**. Đây là cách thử riêng cho game được [người chơi chia sẻ](https://steamcommunity.com/app/2379780/discussions/0/4346607305578365689). Có báo cáo về [lỗi hiển thị trên diễn đàn NVIDIA](https://forums.developer.nvidia.com/t/windows-window-gutter-artifact-vk-present-mode-vs-layered-on-dxgi-swapchain/342975).
3. **Game DirectX 10 hoặc 11 không viền**. Trong **Settings → System → Display → Graphics**, thử bật **Optimizations for windowed games** nếu đang tắt. Nếu đã bật, có thể tắt riêng cho game trong **Options** để so sánh. [Hướng dẫn của Microsoft](https://support.microsoft.com/en-au/windows/hardware/display-graphics/optimizations-for-windowed-games-in-windows-11) giải thích cách này thay đổi cơ chế đưa hình ra màn hình.

Nếu game chạy **Fullscreen** độc quyền, thử **Borderless** hoặc bỏ chọn **Disable fullscreen optimizations** trong **Properties → Compatibility** của file chạy game. [Fullscreen Optimizations](https://devblogs.microsoft.com/directx/demystifying-full-screen-optimizations/) có thể cho game chạy như cửa sổ không viền, giúp chuyển ứng dụng nhanh hơn.

## Pilune làm gì?

Khi có game toàn màn hình, bấm nhanh dưới 100 ms sẽ chuyển thẳng. Giữ Alt mới hiện bảng chọn. Bảng giữ tiêu điểm ở game trừ khi hệ thống báo đầu ra đang bị chiếm độc quyền. Start và Win+V cần tiêu điểm để bạn gõ tìm kiếm.

Windows có thể dùng [MPO để ghép các lớp hình bằng phần cứng](https://learn.microsoft.com/en-us/windows/win32/direct3ddxgi/for-best-performance--use-dxgi-flip-model). Pilune không đổi MPO, G-SYNC, registry hay tần số quét. Nếu game phải nhường chế độ hiển thị, cả Alt+Tab của Windows cũng có thể nháy.

# Game nháy đen khi Alt+Tab

Màn hình đen một nhịp khi rời game hoặc quay lại là lúc Windows đổi cách đưa hình ra màn hình, vì game đang chiếm hẳn màn hình. Việc này xảy ra cả khi trong game đã chọn "không viền", do trình điều khiển card đồ hoạ tự nâng game lên chế độ chiếm màn hình.

## Game OpenGL hoặc Vulkan trên card NVIDIA

Ví dụ Stardew Valley, Balatro.

1. Tắt game.
2. Mở **NVIDIA Control Panel**, chọn **Manage 3D settings**, rồi **Program Settings**.
3. Chọn game. Game mở bằng chương trình khác thì chọn đúng chương trình đó, ví dụ `StardewModdingAPI.exe`.
4. Đổi **Vulkan/OpenGL present method** thành **Prefer layered on DXGI Swapchain**, bấm **Apply**.
5. Mở lại game.

Cách này do người chơi chia sẻ ([Balatro trên Steam](https://steamcommunity.com/app/2379780/discussions/0/4346607305578365689)). Một số người báo game trễ phím hơn hoặc lỗi hình, khi đó đổi lại **Auto**.

## Game DirectX

Windows có Fullscreen Optimizations: game vẫn tưởng mình chiếm màn hình, nhưng Windows chạy nó như cửa sổ không viền ([Microsoft](https://devblogs.microsoft.com/directx/demystifying-full-screen-optimizations)). Nhiều bài "tối ưu game" tắt tính năng này.

- Tắt riêng cho một game: chuột phải vào file chạy, **Properties**, **Compatibility**, bỏ chọn **Disable fullscreen optimizations**.
- Tắt cho cả máy: các giá trị `GameDVR_FSEBehaviorMode`, `GameDVR_FSEBehavior`, `GameDVR_HonorUserFSEBehaviorMode`, `GameDVR_DXGIHonorFSEWindowsCompatible` trong `HKCU\System\GameConfigStore` khác 0. Microsoft không có tài liệu chính thức cho các giá trị này. Xuất khoá ra file `.reg` trước khi đổi về 0.

## Pilune làm gì

- Game không chiếm màn hình: bảng Alt+Tab hiện bên trên, không lấy tiêu điểm của game.
- Game chiếm màn hình: bảng phải lấy tiêu điểm thì mới hiện được, nên vẫn có một lần đổi.
- Bấm nhanh Alt+Tab thì chuyển thẳng, không hiện bảng.

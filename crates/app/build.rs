//! Bản canh chừng dùng chung file chạy với thanh nhưng không vẽ gì. Nạp trễ các DLL đồ hoạ để nó chỉ tốn
//! vài MB RAM: DLL nào chưa gọi tới thì chưa nằm trong bộ nhớ.

const LAZY: [&str; 12] = [
    "d2d1", "d3d11", "dwrite", "dxgi", "dcomp", "dwmapi", "imm32", "winmm", "mmdevapi", "wlanapi", "iphlpapi", "secur32",
];

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=pilune.res");
    println!("cargo:rerun-if-changed=pilune.manifest");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return;
    }
    // Icon và tên hiện trong Alt+Tab, Task Manager. Tạo bằng `node tools/mau.mjs --logo`.
    println!("cargo:rustc-link-arg-bins={}/pilune.res", env!("CARGO_MANIFEST_DIR"));
    println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
    println!("cargo:rustc-link-arg-bins=/MANIFESTINPUT:{}/pilune.manifest", env!("CARGO_MANIFEST_DIR"));
    // Phép đo RAM phải dùng cùng SegmentHeap với thanh.
    println!("cargo:rustc-link-arg-examples=/MANIFEST:EMBED");
    println!("cargo:rustc-link-arg-examples=/MANIFESTINPUT:{}/pilune.manifest", env!("CARGO_MANIFEST_DIR"));
    println!("cargo:rustc-link-lib=delayimp");
    for dll in LAZY {
        println!("cargo:rustc-link-arg-bins=/DELAYLOAD:{dll}.dll");
    }
    // Không báo khi một DLL trong danh sách không được dùng tới.
    println!("cargo:rustc-link-arg-bins=/IGNORE:4199");
}

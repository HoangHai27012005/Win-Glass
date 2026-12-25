fn main() {
    println!("cargo:rerun-if-changed=pilune-clean.res");
    // Giới hạn DLL phụ thuộc ngay khi Windows nạp ảnh PE, trước cả main.
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bin=pilune-clean=/DEPENDENTLOADFLAG:0x800");
        println!("cargo:rustc-link-arg-bin=pilune-clean={}/pilune-clean.res", env!("CARGO_MANIFEST_DIR"));
    }
}

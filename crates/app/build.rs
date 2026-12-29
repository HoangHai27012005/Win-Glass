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
    println!("cargo:rustc-link-arg-bins={}/pilune.res", env!("CARGO_MANIFEST_DIR"));
    println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
    println!("cargo:rustc-link-arg-bins=/MANIFESTINPUT:{}/pilune.manifest", env!("CARGO_MANIFEST_DIR"));
    println!("cargo:rustc-link-lib=delayimp");
    for dll in LAZY {
        println!("cargo:rustc-link-arg-bins=/DELAYLOAD:{dll}.dll");
    }
    println!("cargo:rustc-link-arg-bins=/IGNORE:4199");
}

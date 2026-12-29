fn main() {
    println!("cargo:rerun-if-changed=pilune-clean.res");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bin=pilune-clean=/DEPENDENTLOADFLAG:0x800");
        let dir = env!("CARGO_MANIFEST_DIR");
        println!("cargo:rustc-link-arg-bin=pilune-clean={dir}/pilune-clean.res");
        println!("cargo:rustc-link-arg-bin=pilune-clean=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg-bin=pilune-clean=/MANIFESTINPUT:{dir}/../setup/setup.manifest");
    }
}

// Compiles the small ObjC helper used by the macOS frame pacer on macOS builds.
fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default() == "macos" {
        let manifest = std::env::var("CARGO_MANIFEST_DIR").unwrap();
        let out = std::env::var("OUT_DIR").unwrap();
        let src = format!("{manifest}/src/macos_activity.m");
        let obj = format!("{out}/macos_activity.o");
        let status = std::process::Command::new("clang")
            .arg("-c")
            .arg(&src)
            .arg("-o")
            .arg(&obj)
            .status()
            .expect("clang failed to run");
        assert!(status.success(), "clang failed: {status}");
        println!("cargo:rustc-link-arg={obj}");
        println!("cargo:rerun-if-changed=src/macos_activity.m");
    }
}

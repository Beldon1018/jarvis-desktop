use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        return;
    }
    let manifest = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let source = manifest.join("native/jarvis-media-helper.swift");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("jarvis-media-helper");
    println!("cargo:rerun-if-changed={}", source.display());
    let swift_target = match env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
        Ok("aarch64") => "arm64-apple-macosx13.0",
        _ => "x86_64-apple-macosx13.0",
    };
    let status = Command::new("xcrun")
        .args(["swiftc", "-O", "-target", swift_target, "-o"])
        .arg(&out)
        .arg(&source)
        .status()
        .expect("无法运行 xcrun swiftc 编译 macOS 媒体适配器");
    assert!(status.success(), "macOS 媒体适配器编译失败");
}

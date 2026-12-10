//! 把栖屿图标作为 RT_GROUP_ICON #1 编进 exe，供 LoadImageW(hInst, 1, ...) 取用。
//! 不引入额外依赖：直接调用 Windows SDK 的 rc.exe，把 .res 交给链接器。

use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn find_rc() -> Option<PathBuf> {
    let roots = [
        r"C:\Program Files (x86)\Windows Kits\10\bin",
        r"C:\Program Files\Windows Kits\10\bin",
    ];
    let mut found: Vec<PathBuf> = Vec::new();
    for root in roots {
        let Ok(entries) = fs::read_dir(root) else {
            continue;
        };
        for entry in entries.flatten() {
            let dir = entry.path();
            if !dir.is_dir() {
                continue;
            }
            let rc = dir.join("x64").join("rc.exe");
            if rc.exists() {
                found.push(rc);
            }
        }
    }
    found.sort();
    found.pop()
}

fn main() {
    println!("cargo:rerun-if-changed=app.rc");
    println!("cargo:rerun-if-changed=assets/qiyu.ico");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=QIYU_BUNDLED_HALO");
    println!("cargo:rustc-check-cfg=cfg(qiyu_bundled_halo)");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out_dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    if let Some(path) = env::var_os("QIYU_BUNDLED_HALO") {
        let path = PathBuf::from(path);
        println!("cargo:rerun-if-changed={}", path.display());
        fs::copy(path, out_dir.join("qiyu-halo.exe")).expect("无法内置电量组件");
        println!("cargo:rustc-cfg=qiyu_bundled_halo");
    }
    let Some(rc) = find_rc() else {
        println!("cargo:warning=rc.exe 未找到，跳过图标资源");
        return;
    };
    for (bin, define) in [
        ("qiyu-icon", "QIYU_ICON_ONLY"),
        ("qiyu", "QIYU_DESKTOP"),
        ("qiyu-codex-adapter", "QIYU_ADAPTER"),
        ("qiyu-record", "QIYU_RECORD"),
    ] {
        let out = out_dir.join(format!("{bin}.res"));
        let status = Command::new(&rc)
            .args(["/nologo", "/d", define, "/fo"])
            .arg(&out)
            .arg("app.rc")
            .status();
        assert!(status.is_ok_and(|s| s.success()), "rc.exe failed for {bin}");
        if define == "QIYU_ICON_ONLY" {
            // The library test harness also exercises the real tray resource (#1).
            println!("cargo:rustc-link-arg={}", out.display());
        } else {
            println!("cargo:rustc-link-arg-bin={bin}={}", out.display());
        }
    }
}

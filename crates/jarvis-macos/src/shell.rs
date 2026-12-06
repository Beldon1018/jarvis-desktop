//! macOS 系统 shell 集成。

use std::path::Path;
use std::process::Command;

pub fn open_path(path: &Path) -> Result<(), String> {
    let status = Command::new("/usr/bin/open")
        .arg(path)
        .status()
        .map_err(|error| format!("无法打开：{error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err("系统拒绝打开该地址".into())
    }
}

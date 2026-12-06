//! macOS 单实例锁。

use std::fs::{File, OpenOptions};
use std::os::unix::io::AsRawFd;
use std::path::Path;
use std::sync::OnceLock;

/// 每个用户会话只允许一个贾维斯实例。锁文件由进程生命周期持有。
pub fn acquire(path: &Path) -> bool {
    static LOCK: OnceLock<Option<File>> = OnceLock::new();
    LOCK.get_or_init(|| {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let file = OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .open(path)
            .ok()?;
        // LOCK_EX | LOCK_NB
        (unsafe { flock(file.as_raw_fd(), 2 | 4) } == 0).then_some(file)
    })
    .is_some()
}

unsafe extern "C" {
    fn flock(fd: i32, operation: i32) -> i32;
}

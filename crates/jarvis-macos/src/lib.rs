//! 贾维斯 macOS 平台适配器。
//!
//! 根 crate 只保留兼容窗口代码；新的平台能力先从这里迁出，再由组合根注入。

#[cfg(target_os = "macos")]
pub mod display;
#[cfg(target_os = "macos")]
pub mod input;
#[cfg(target_os = "macos")]
pub mod instance;
#[cfg(target_os = "macos")]
pub mod media;
#[cfg(target_os = "macos")]
pub mod notification;
#[cfg(target_os = "macos")]
pub mod power;
#[cfg(target_os = "macos")]
pub mod shell;
#[cfg(target_os = "macos")]
pub mod window;
#[cfg(target_os = "macos")]
pub mod wireless;

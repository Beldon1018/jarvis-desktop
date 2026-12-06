//! 贾维斯 Windows 平台适配器。

#[cfg(windows)]
pub mod backdrop;
#[cfg(windows)]
pub mod composition;
#[cfg(windows)]
pub mod crop_front_buffer;
pub mod display;
#[cfg(windows)]
pub mod hit_map;
pub mod input;
#[cfg(windows)]
pub mod layered;
#[cfg(windows)]
pub mod pointer;
pub mod power;
pub mod shell;
pub mod window_bounds;
#[cfg(windows)]
pub mod window_region;
#[cfg(windows)]
pub mod window_shell;

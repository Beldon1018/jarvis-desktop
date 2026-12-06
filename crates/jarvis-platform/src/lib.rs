//! 贾维斯平台能力协议。
//!
//! 本 crate 只描述“系统能提供什么”和“应用要求系统做什么”，不包含 Windows
//! 或 macOS 的具体 API。具体实现放在平台适配器 crate 中，组合根负责注入。

pub mod display;
pub mod media;
pub mod notification;
pub mod power;
pub mod weather;
pub mod wireless;

/// 平台适配器返回的通用错误。具体错误文本由适配器记录，UI 只处理稳定分类。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlatformError {
    Unavailable,
    PermissionDenied,
    Busy,
    Timeout,
    Unsupported,
    Internal,
}

//! 系统通知读取协议。

use crate::PlatformError;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotificationEvent {
    pub app_id: String,
    pub app_name: String,
    pub title: String,
    pub body: String,
    pub received_at_ms: u64,
}

pub trait NotificationProvider: Send + Sync {
    fn drain(&self) -> Result<Vec<NotificationEvent>, PlatformError>;
}

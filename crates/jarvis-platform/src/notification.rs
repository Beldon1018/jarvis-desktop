//! 平台无关的消息提醒事件。
//!
//! Windows 通知中心、macOS 聊天窗口检测和后续 HTTP/WebSocket 接入都先归一成
//! 这组事件，再由 UI 层统一执行过滤、去重、正文保护和通知队列。
//! 投递方默认只能提示“有新消息”，除非事件明确携带了已获授权的标题和正文。

use crate::PlatformError;

/// 应用身份使用稳定命名空间；UI 再映射到统一图标、名称和点击动作。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum NotificationKind {
    System,
    App,
    Mail,
    Calendar,
    Chat,
    Custom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum NotificationBadge {
    Unread,
    Mention,
    Meeting,
    Alert,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct NotificationEvent {
    pub source_id: String,
    pub app_id: String,
    pub app_name: String,
    pub kind: NotificationKind,
    pub title: String,
    pub body: String,
    pub received_at_ms: u64,
    /// 检测到的来源进程；不用于跨平台打开应用。
    pub process_id: Option<u32>,
    /// 平台桥接器为点击动作保留的不透明目标，例如聊天客户端 PID 或系统通知 ID。
    pub target: Option<String>,
    pub badge: Option<NotificationBadge>,
    /// 同一来源重复投递时用于合并；空表示不合并。
    pub dedupe_key: Option<String>,
    /// 点击时仅打开应用，或尝试打开具体会话。后者不能保证所有客户端都支持。
    pub open_app_on_click: bool,
    pub open_conversation_on_click: bool,
    /// 探测到的新消息不一定携带正文。只有明确为 true 才能展示。
    pub preview_available: bool,
}

impl Default for NotificationEvent {
    fn default() -> Self {
        Self::new("", "", "")
    }
}

impl NotificationEvent {
    pub fn new(source_id: impl Into<String>, app_id: impl Into<String>, app_name: impl Into<String>) -> Self {
        Self {
            source_id: source_id.into(),
            app_id: app_id.into(),
            app_name: app_name.into(),
            kind: NotificationKind::App,
            title: String::new(),
            body: String::new(),
            received_at_ms: 0,
            process_id: None,
            target: None,
            badge: None,
            dedupe_key: None,
            open_app_on_click: true,
            open_conversation_on_click: false,
            preview_available: false,
        }
    }

    pub fn chat(source_id: impl Into<String>, app_id: impl Into<String>, app_name: impl Into<String>) -> Self {
        let mut event = Self::new(source_id, app_id, app_name);
        event.kind = NotificationKind::Chat;
        event
    }

    pub fn with_identity(mut self, identity: impl Into<String>) -> Self {
        self.dedupe_key = Some(identity.into());
        self
    }

    pub fn with_preview(mut self, title: impl Into<String>, body: impl Into<String>, received_at_ms: u64) -> Self {
        self.title = title.into();
        self.body = body.into();
        self.received_at_ms = received_at_ms;
        self.preview_available = true;
        self
    }

    pub fn without_preview(mut self, received_at_ms: u64) -> Self {
        self.received_at_ms = received_at_ms;
        self.preview_available = false;
        self
    }

    pub fn with_target(mut self, process_id: u32, target: impl Into<String>) -> Self {
        self.process_id = Some(process_id);
        self.target = Some(target.into());
        self
    }

    pub fn with_badge(mut self, badge: NotificationBadge) -> Self {
        self.badge = Some(badge);
        self
    }
}

pub trait NotificationProvider: Send + Sync {
    fn drain(&self) -> Result<Vec<NotificationEvent>, PlatformError>;
}

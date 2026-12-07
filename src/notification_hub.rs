//! 跨平台消息提醒的统一入口与安全边界。
//!
//! 平台适配器、聊天应用桥接器和本地 HTTP 接入都投递 `NotificationEvent`，
//! 这里统一做设置过滤、去重、正文保护和点击动作解析。UI 不再关心消息来自
//! Windows 通知中心、macOS Accessibility 还是第三方聊天适配器。

use jarvis_platform::notification::{NotificationEvent, NotificationKind};
use std::collections::{HashMap, VecDeque};

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct AcceptedNotification {
    pub app_id: String,
    #[allow(dead_code)]
    pub app_name: String,
    #[allow(dead_code)]
    pub _kind: NotificationKind,
    pub title: String,
    pub body: String,
    pub open_app_on_click: bool,
    pub open_conversation_on_click: bool,
    #[allow(dead_code)]
    pub target: Option<String>,
    #[allow(dead_code)]
    pub process_id: Option<u32>,
    /// 只有进入统一 Hub 的记录才允许触发平台点击副作用。
    pub accepted: bool,
    pub alert_at: f64,
}


#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PreviewPolicy {
    pub enabled: bool,
    pub app_enabled: bool,
}

#[derive(Default)]
pub(crate) struct NotificationHub {
    seen: HashMap<String, u64>,
    order: VecDeque<String>,
    accepted: VecDeque<AcceptedNotification>,
}

impl NotificationHub {
    pub(crate) fn remember(&mut self, accepted: AcceptedNotification) {
        self.accepted.push_back(accepted);
        while self.accepted.len() > 64 { self.accepted.pop_front(); }
    }

    /// 已进入岛上队列的通知仍保留原始点击目标。为避免把 HTTP 的任意目标
    /// 当成系统命令，UI 只读取已校验过的 app_id 和 bundle: 目标。
    pub(crate) fn clicked(&self, alert: &crate::extras::Alert) -> Option<&AcceptedNotification> {
        let id=match &alert.source {
            crate::extras::AlertSource::External(id)=>id,
            crate::extras::AlertSource::Messenger(client)=>client.adapter().notification_id,
            _=>return None,
        };
        self.accepted.iter().find(|item| item.alert_at == alert.at && item.app_id == id)
    }

    pub(crate) fn accept(&mut self, event: NotificationEvent, preview: PreviewPolicy) -> Option<AcceptedNotification> {
        let app_id = sanitize(&event.app_id, 96);
        let source_id = sanitize(&event.source_id, 96);
        if app_id.is_empty() || source_id.is_empty() || !preview.app_enabled { return None; }
        let now = event.received_at_ms.max(1);
        let dedupe_key = event.dedupe_key.as_deref().and_then(|key| {
            let key = format!("{source_id}:{app_id}:{}", sanitize(key, 160));
            (!key.ends_with(':')).then_some(key)
        });
        if let Some(key) = dedupe_key.as_deref() {
            if self.seen.get(key).is_some_and(|at| now.checked_sub(*at).is_some_and(|age| age < 6_000)) { return None; }
            self.seen.insert(key.to_string(), now);
            self.order.push_back(key.to_string());
            while self.order.len() > 256 {
                if let Some(old) = self.order.pop_front() { self.seen.remove(&old); }
            }
        }
        // 来源事件可以只有“有新消息”的状态，也可以携带已获授权的预览。
        let app_name = sanitize(&event.app_name, 80);
        let title = sanitize(&event.title, 120);
        let body = sanitize(&event.body, 480);
        let preview_available = event.preview_available && !body.is_empty();
        let display_title = if title.is_empty() { app_name.clone() } else { title };
        let display_body = if preview.enabled && preview_available { body } else {
            crate::tr!("收到新通知 · 内容已隐藏", "New notification · Preview hidden").into()
        };
        Some(AcceptedNotification {
            app_id,
            app_name,
            _kind: event.kind,
            title: display_title,
            body: display_body,
            open_app_on_click: event.open_app_on_click,
            open_conversation_on_click: event.open_conversation_on_click && event.target.is_some(),
            target: event.target.map(|value| sanitize(&value, 512)),
            process_id: event.process_id,
            accepted: true,
            alert_at: 0.0,
        })
    }

}

fn sanitize(value: &str, max_chars: usize) -> String {
    value.chars().filter(|c| !c.is_control()).take(max_chars).collect::<String>().trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event() -> NotificationEvent {
        NotificationEvent::chat("macos.ax-chat", "WeChat", "微信").without_preview(1000)
    }

    #[test]
    fn preview_is_hidden_unless_both_settings_allow_it() {
        let mut hub = NotificationHub::default();
        let mut e = event().with_preview("张三", "下午三点开会", 1000);
        let accepted = hub.accept(e.clone(), PreviewPolicy { enabled: false, app_enabled: true }).unwrap();
        assert_eq!(accepted.title, "张三");
        assert_eq!(accepted.body, "收到新通知 · 内容已隐藏");
        e.dedupe_key = Some("second".into());
        assert!(hub.accept(e, PreviewPolicy { enabled: true, app_enabled: false }).is_none());
    }

    #[test]
    fn probe_event_without_preview_is_still_a_valid_notification() {
        let mut hub = NotificationHub::default();
        let accepted = hub.accept(event(), PreviewPolicy { enabled: true, app_enabled: true }).unwrap();
        assert_eq!(accepted.title, "微信");
        assert_eq!(accepted.body, "收到新通知 · 内容已隐藏");
    }

    #[test]
    fn duplicate_events_are_merged_by_identity() {
        let mut hub = NotificationHub::default();
        let e = event().with_identity("WeChat:42");
        assert!(hub.accept(e.clone(), PreviewPolicy { enabled: true, app_enabled: true }).is_some());
        assert!(hub.accept(e.clone(), PreviewPolicy { enabled: true, app_enabled: true }).is_none());
        let mut next = e;
        next.received_at_ms = 10_000;
        assert!(hub.accept(next, PreviewPolicy { enabled: true, app_enabled: true }).is_some());
    }

    #[test]
    fn click_flags_are_normalized_for_the_shared_ui() {
        let mut hub = NotificationHub::default();
        let mut e = event();
        e.open_conversation_on_click = true;
        let accepted = hub.accept(e, PreviewPolicy { enabled: true, app_enabled: true }).unwrap();
        assert!(accepted.open_app_on_click);
        assert!(!accepted.open_conversation_on_click);
        let mut e = event();
        e.dedupe_key = Some("with-target".into());
        e.target = Some("会话 1".into());
        e.open_conversation_on_click = true;
        let accepted = hub.accept(e, PreviewPolicy { enabled: true, app_enabled: true }).unwrap();
        assert!(accepted.open_conversation_on_click);
    }

    #[test]
    fn control_characters_and_oversized_fields_are_bounded() {
        let mut hub = NotificationHub::default();
        let mut e = event();
        e.title = format!("A\n{}", "x".repeat(160));
        e.body = format!("\0{}", "y".repeat(500));
        e.preview_available = true;
        let accepted = hub.accept(e, PreviewPolicy { enabled: true, app_enabled: true }).unwrap();
        assert!(!accepted.title.contains('\n'));
        assert!(accepted.title.chars().count() <= 120);
        assert!(accepted.body.chars().count() <= 480);
    }
}

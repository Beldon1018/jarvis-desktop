//! macOS 系统通知中心里的聊天消息读取与点击打开。
//!
//! 通过 `usernoted` 的本机只读数据库读取真实通知对象，而不是扫描聊天窗口
//! 或猜测控件。只接受 WeChat / QQ / 企业微信的系统通知；通知的标题、正文、
//! 会话标识都来自通知对象本身。数据库先复制再打开，不锁住系统通知中心。

use jarvis_platform::notification::{NotificationBadge, NotificationEvent, NotificationProvider};
use jarvis_platform::PlatformError;
use objc2_app_kit::{NSApplicationActivationOptions, NSRunningApplication, NSWorkspace};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

const DETECT_INTERVAL_MS: u64 = 2_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ChatApp {
    pub bundle: &'static str,
    pub app_id: &'static str,
    pub display_name: &'static str,
}

pub(crate) const CHAT_APPS: &[ChatApp] = &[
    ChatApp { bundle: "com.tencent.xinWeChat", app_id: "WeChat", display_name: "微信" },
    ChatApp { bundle: "com.tencent.qq", app_id: "QQ", display_name: "QQ" },
    ChatApp { bundle: "com.tencent.wecom", app_id: "WXWork", display_name: "企业微信" },
    ChatApp { bundle: "com.electron.lark", app_id: "Feishu", display_name: "飞书" },
    ChatApp { bundle: "com.alibaba.DingTalkMac", app_id: "DingTalk", display_name: "钉钉" },
];

fn running_app(bundle: &str) -> Option<objc2::rc::Retained<NSRunningApplication>> {
    NSRunningApplication::runningApplicationsWithBundleIdentifier(
        &objc2_foundation::NSString::from_str(bundle),
    )
    .iter()
    .next()
}

#[derive(Default)]
pub struct MacChatProvider {
    pending: Mutex<Option<std::sync::mpsc::Receiver<(Vec<NotificationEvent>, u64)>>>,
    refreshing: Mutex<bool>,
    last_refresh_ms: Mutex<u64>,
    last_seen_ms: Mutex<u64>,
    baseline_ready: Mutex<bool>,
}

impl MacChatProvider {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn open_app(&self, app_id: &str) -> Result<(), String> {
        let app = CHAT_APPS
            .iter()
            .find(|a| a.app_id == app_id)
            .ok_or_else(|| "未知聊天应用".to_string())?;
        self.open_bundle(app.bundle, app.display_name)
    }

    /// 当前位于前台的本机聊天应用。用户直接在微信里点完消息时，
    /// 外壳据此清掉岛上已没有意义的未读入口。
    pub fn frontmost_chat_app(&self) -> Option<&'static str> {
        let frontmost = NSWorkspace::sharedWorkspace().frontmostApplication()?;
        let bundle = frontmost.bundleIdentifier()?.to_string();
        CHAT_APPS.iter().find(|app| app.bundle == bundle).map(|app| app.app_id)
    }

    pub fn open_bundle(&self, bundle: &str, name: &str) -> Result<(), String> {
        let running = running_app(bundle).ok_or_else(|| format!("{} 未运行", name))?;
        if running.activateWithOptions(NSApplicationActivationOptions::ActivateAllWindows) {
            return Ok(());
        }
        let workspace = NSWorkspace::sharedWorkspace();
        let configuration = objc2_app_kit::NSWorkspaceOpenConfiguration::configuration();
        configuration.setActivates(true);
        workspace.openApplicationAtURL_configuration_completionHandler(
            running.bundleURL().as_deref().ok_or("应用路径不可用")?,
            &configuration,
            None,
        );
        Ok(())
    }

    fn start_refresh(&self) {
        let mut refreshing = self.refreshing.lock().unwrap_or_else(|e| e.into_inner());
        if *refreshing {
            return;
        }
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .ok()
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        let mut last = self.last_refresh_ms.lock().unwrap_or_else(|e| e.into_inner());
        if now_ms.saturating_sub(*last) < DETECT_INTERVAL_MS {
            return;
        }
        *last = now_ms;
        *refreshing = true;
        let last_seen = *self.last_seen_ms.lock().unwrap_or_else(|e| e.into_inner());
        let (tx, rx) = std::sync::mpsc::channel();
        *self.pending.lock().unwrap_or_else(|e| e.into_inner()) = Some(rx);
        std::thread::Builder::new()
            .name("jarvis-mac-notify".into())
            .spawn(move || {
                let (events, newest) = read_center_notifications(last_seen);
                let _ = tx.send((events, newest));
            })
            .ok();
    }
}

impl NotificationProvider for MacChatProvider {
    fn drain(&self) -> Result<Vec<NotificationEvent>, PlatformError> {
        // 系统通知读取不依赖 Accessibility；不在这里把系统通知权限误报成辅助功能授权。
        let mut pending = self.pending.lock().unwrap_or_else(|e| e.into_inner());
        let received = pending.as_ref().and_then(|rx| rx.try_recv().ok());
        if let Some((events, newest)) = received {
            *pending = None;
            *self.refreshing.lock().unwrap_or_else(|e| e.into_inner()) = false;
            if newest > 0 {
                *self.last_seen_ms.lock().unwrap_or_else(|e| e.into_inner()) = newest;
            }
            if !*self.baseline_ready.lock().unwrap_or_else(|e| e.into_inner()) {
                // First completed read establishes the center watermark; it must
                // not emit historical notifications.
                *self.baseline_ready.lock().unwrap_or_else(|e| e.into_inner()) = true;
                return Ok(Vec::new());
            }
            return Ok(events);
        }
        drop(pending);
        self.start_refresh();
        Ok(Vec::new())
    }
}

/// macOS `usernoted` 的本机通知中心只读快照。WeChat 的通知 data 是
/// bplist；`req.titl` / `req.body` / `req.iden` 是消息展示与点击所需的真实字段。
/// 数据库被系统进程持有，所以先复制主库和 WAL/SHM 再打开，绝不锁住邮件或通知中心。
fn parse_center_records(records: &[(String, i64, Vec<u8>, f64)], after_ms: u64) -> (Vec<NotificationEvent>, u64) {
    let mut events = Vec::new();
    let mut newest = 0u64;
    for (bundle, rec_id, data, delivered) in records {
        let Some(app) = CHAT_APPS.iter().find(|a| a.bundle.eq_ignore_ascii_case(bundle)) else { continue; };
        let Ok(value) = plist::Value::from_reader(std::io::Cursor::new(data)) else { continue; };
        let Some(dict) = value.as_dictionary() else { continue; };
        let Some(req) = dict.get("req").and_then(plist::Value::as_dictionary) else { continue; };
        let title = dict_text(req.get("titl"));
        let body = dict_text(req.get("body"));
        let ident = dict_text(req.get("iden"));
        if title.is_empty() && body.is_empty() { continue; }
        let at = if *delivered > 0.0 {
            ((*delivered + 978_307_200.0) * 1000.0) as u64
        } else {
            SystemTime::now().duration_since(UNIX_EPOCH).ok().map(|d| d.as_millis() as u64).unwrap_or(0)
        };
        if at <= after_ms { continue; }
        newest = newest.max(at);
        let mut event = NotificationEvent::chat("macos.usernoted", app.app_id, app.display_name)
            .with_identity(format!("{}:{}:{}", app.app_id, ident, rec_id))
            .with_preview(title, body, at)
            .with_badge(NotificationBadge::Unread)
            .with_target(*rec_id as u32, format!("bundle:{}", app.bundle));
        event.open_conversation_on_click = false;
        events.push(event);
    }
    (events, newest)
}

fn notification_center_db() -> Option<std::path::PathBuf> {
    let root = dirs_home()?;
    let source = root.join("Library/Group Containers/group.com.apple.usernoted/db2/db");
    source.exists().then_some(source)
}

fn dirs_home() -> Option<std::path::PathBuf> {
    std::env::var_os("HOME").map(std::path::PathBuf::from)
}

fn read_center_notifications(after_ms: u64) -> (Vec<NotificationEvent>, u64) {
    let Some(source) = notification_center_db() else {
        return (Vec::new(), 0);
    };
    let dir = std::env::temp_dir().join(format!("jarvis-usernoted-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let copy = dir.join(format!("db-{}", std::time::SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    if std::fs::copy(&source, &copy).is_err() {
        return (Vec::new(), 0);
    }
    for suffix in ["-wal", "-shm"] {
        let from = std::path::PathBuf::from(format!("{}{}", source.display(), suffix));
        if from.exists() {
            let _ = std::fs::copy(&from, std::path::PathBuf::from(format!("{}{}", copy.display(), suffix)));
        }
    }
    let Ok(conn) = rusqlite::Connection::open_with_flags(&copy, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY) else {
        let _ = std::fs::remove_file(&copy);
        return (Vec::new(), 0);
    };
    let Ok(mut query) = conn.prepare("SELECT r.rec_id, a.identifier, r.data, r.delivered_date FROM record r JOIN app a ON a.app_id=r.app_id WHERE a.identifier IN ('com.tencent.xinwechat','com.tencent.qq','com.tencent.wecom') ORDER BY r.rec_id DESC LIMIT 48") else {
        let _ = std::fs::remove_file(&copy);
        return (Vec::new(), 0);
    };
    let mut rows = match query.query([]) {
        Ok(rows) => rows,
        Err(_) => {
            let _ = std::fs::remove_file(&copy);
            return (Vec::new(), 0);
        }
    };
    let mut records = Vec::new();
    while let Ok(Some(row)) = rows.next() {
        records.push((
            row.get::<_, String>(1).unwrap_or_default(),
            row.get::<_, i64>(0).unwrap_or(0),
            row.get::<_, Vec<u8>>(2).unwrap_or_default(),
            row.get::<_, f64>(3).unwrap_or(0.0),
        ));
    }
    let (events, newest) = parse_center_records(&records, after_ms);
    let _ = std::fs::remove_file(&copy);
    (events, newest)
}

fn dict_text(value: Option<&plist::Value>) -> String {
    value.and_then(plist::Value::as_string).unwrap_or("").chars().filter(|c| !c.is_control()).take(480).collect()
}

#[cfg(test)]
mod notification_center_tests {
    use super::*;

    fn center_record(title: &str, body: &str, ident: &str) -> Vec<u8> {
        let req = plist::Dictionary::from_iter([
            ("titl".to_string(), plist::Value::String(title.into())),
            ("body".to_string(), plist::Value::String(body.into())),
            ("iden".to_string(), plist::Value::String(ident.into())),
        ]);
        let root = plist::Dictionary::from_iter([
            ("app".to_string(), plist::Value::String("com.tencent.xinWeChat".into())),
            ("req".to_string(), plist::Value::Dictionary(req)),
        ]);
        let mut bytes = Vec::new();
        plist::Value::Dictionary(root).to_writer_binary(&mut bytes).unwrap();
        bytes
    }

    #[test]
    fn parses_wechat_notification_object_without_using_window_guessing() {
        let bytes = center_record("雾里云java5群", "雾里龙: [聊天记录]", "45153543493@chatroom_1796654786_158");
        let (events, _) = parse_center_records(&[("com.tencent.xinwechat".into(), 403, bytes, 818347589.842884)], 0);
        assert_eq!(events.len(), 1);
        let e = &events[0];
        assert_eq!(e.app_id, "WeChat");
        assert_eq!(e.title, "雾里云java5群");
        assert_eq!(e.body, "雾里龙: [聊天记录]");
        assert_eq!(e.source_id, "macos.usernoted");
        assert!(e.preview_available);
    }

    #[test]
    fn notification_preview_preserves_unicode_and_never_becomes_bluetooth() {
        let bytes = center_record("雾里云java5群", "墨竹笙箫: 500", "45153543493@chatroom_1796661240_173");
        let (events, _) = parse_center_records(&[("com.tencent.xinwechat".into(), 419, bytes, 818354042.196126)], 0);
        let e = &events[0];
        assert_eq!(e.title, "雾里云java5群");
        assert_eq!(e.body, "墨竹笙箫: 500");
        assert_ne!(e.body, "蓝牙设备");
    }

    #[test]
    fn insertion_order_matches_evaluated_serde_defaults_for_borrowed_fields() {
        let req = plist::Dictionary::from_iter([
            ("titl".to_string(), plist::Value::String("张三".into())),
            ("body".to_string(), plist::Value::String("你好".into())),
            ("iden".to_string(), plist::Value::String("chat-1".into())),
        ]);
        let root = plist::Dictionary::from_iter([
            ("app".to_string(), plist::Value::String("com.tencent.xinWeChat".into())),
            ("req".to_string(), plist::Value::Dictionary(req)),
        ]);
        let mut bytes = Vec::new();
        plist::Value::Dictionary(root).to_writer_binary(&mut bytes).unwrap();
        let (events, _) = parse_center_records(&[("com.tencent.xinwechat".into(), 42, bytes, 818347589.842884)], 0);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].title, "张三");
        assert_eq!(events[0].body, "你好");
    }

#[test]
    fn ignores_notifications_without_real_content() {
        let req = plist::Dictionary::from_iter([
            ("titl".to_string(), plist::Value::String("".into())),
            ("body".to_string(), plist::Value::String("".into())),
        ]);
        let root = plist::Dictionary::from_iter([("req".to_string(), plist::Value::Dictionary(req))]);
        let mut bytes = Vec::new();
        plist::Value::Dictionary(root).to_writer_binary(&mut bytes).unwrap();
        let (events, _) = parse_center_records(&[("com.tencent.xinwechat".into(), 1, bytes, 0.0)], 0);
        assert!(events.is_empty());
    }
}

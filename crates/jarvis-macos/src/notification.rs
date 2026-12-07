//! macOS 聊天应用提醒探测与点击打开。
//!
//! macOS 没有公开的个人聊天消息读取 API。这里只读取应用自己的
//! Accessibility 未读状态来确认“出现了新消息”，不扫描聊天正文；
//! 结构化正文由各应用官方接口或本地桥接器投递。
//!
//! 重要：AX 属性读取不能在 UI 主线程做。WeChat/Electron 的 AX 节点可能在
//! 查询期间失效并触发系统层 SIGSEGV（`AXUIElementValidate`），所以探测和
//! 结果收取分成独立 worker + UI 轮询两步。UI 线程只处理已经安全复制的数据。

use jarvis_platform::notification::{NotificationBadge, NotificationEvent, NotificationProvider};
use jarvis_platform::PlatformError;
use objc2_app_kit::{NSApplicationActivationOptions, NSRunningApplication, NSWorkspace};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

type AXUIElementRef = *const std::ffi::c_void;
type CFArrayRef = *const std::ffi::c_void;
type CFTypeRef = *const std::ffi::c_void;

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrusted() -> bool;
    fn AXUIElementCreateApplication(pid: i32) -> AXUIElementRef;
    fn AXUIElementCopyAttributeValue(
        element: AXUIElementRef,
        attribute: *const std::ffi::c_void,
        value: *mut CFTypeRef,
    ) -> i32;
}
#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFGetTypeID(value: CFTypeRef) -> usize;
    fn CFArrayGetTypeID() -> usize;
    fn CFArrayGetCount(array: CFArrayRef) -> isize;
    fn CFArrayGetValueAtIndex(array: CFArrayRef, index: isize) -> *const std::ffi::c_void;
    fn CFStringGetTypeID() -> usize;
    fn CFStringGetLength(string: CFTypeRef) -> isize;
    fn CFStringGetMaximumSizeForEncoding(length: isize, encoding: u32) -> isize;
    fn CFStringGetCString(
        string: CFTypeRef,
        buffer: *mut std::ffi::c_char,
        capacity: isize,
        encoding: u32,
    ) -> bool;
    fn CFRelease(value: CFTypeRef);
}

const UTF8: u32 = 0x0800_0100;
const DETECT_INTERVAL_MS: u64 = 4_000;

fn cf_text(value: CFTypeRef) -> Option<String> {
    if value.is_null() || unsafe { CFGetTypeID(value) } != unsafe { CFStringGetTypeID() } {
        return None;
    }
    let length = unsafe { CFStringGetLength(value) };
    let capacity = unsafe { CFStringGetMaximumSizeForEncoding(length, UTF8) } + 1;
    if capacity <= 1 {
        return None;
    }
    let mut bytes = vec![0i8; capacity as usize];
    if unsafe { CFStringGetCString(value, bytes.as_mut_ptr(), capacity, UTF8) } {
        unsafe { std::ffi::CStr::from_ptr(bytes.as_ptr()) }
            .to_str()
            .ok()
            .map(str::to_owned)
    } else {
        None
    }
}

/// 只读取当前节点的固定 UI 属性；不把子节点 AXUIElement 指针跨调用保存。
fn ax_attribute_text(element: AXUIElementRef, name: &str) -> Option<String> {
    if element.is_null() || !unsafe { AXIsProcessTrusted() } {
        return None;
    }
    let key = objc2_foundation::NSString::from_str(name);
    let mut value: CFTypeRef = std::ptr::null();
    let result = unsafe {
        AXUIElementCopyAttributeValue(
            element,
            (&*key as *const objc2_foundation::NSString).cast(),
            &mut value,
        )
    };
    if result != 0 || value.is_null() {
        return None;
    }
    let text = cf_text(value);
    unsafe { CFRelease(value) };
    text
}

/// 只在 worker 内临时读取一次子节点数组，目录扫描深度很小。
fn ax_child_titles(element: AXUIElementRef) -> Vec<String> {
    if element.is_null() || !unsafe { AXIsProcessTrusted() } {
        return Vec::new();
    }
    let key = objc2_foundation::NSString::from_str("AXChildren");
    let mut value: CFTypeRef = std::ptr::null();
    let result = unsafe {
        AXUIElementCopyAttributeValue(
            element,
            (&*key as *const objc2_foundation::NSString).cast(),
            &mut value,
        )
    };
    if result != 0 || value.is_null() {
        return Vec::new();
    }
    let mut titles = Vec::new();
    if unsafe { CFGetTypeID(value) } == unsafe { CFArrayGetTypeID() } {
        let array = value as CFArrayRef;
        for i in 0..unsafe { CFArrayGetCount(array) }.max(0) {
            let child = unsafe { CFArrayGetValueAtIndex(array, i) } as AXUIElementRef;
            if let Some(title) = ax_attribute_text(child, "AXTitle") {
                titles.push(title);
            }
        }
    }
    unsafe { CFRelease(value) };
    titles
}

fn ax_has_unread(root: AXUIElementRef) -> bool {
    // WeChat main title 在未读时会带数字；只读固定数目的顶层节点。
    // 不做递归遍历，避免失效子节点在系统 AXUIElementValidate 阶段崩溃。
    let mut titles = ax_attribute_text(root, "AXTitle").into_iter().collect::<Vec<_>>();
    titles.extend(ax_child_titles(root).into_iter().take(64));
    titles.iter().any(|title| contains_unread_label(title))
}

fn contains_unread_label(text: &str) -> bool {
    let lower = text.trim().to_ascii_lowercase();
    let count_only = |text: &str| {
        text.chars()
            .all(|c| c.is_ascii_digit() || c.is_whitespace() || "条封个".contains(c))
    };
    if matches!(
        lower.as_str(),
        "unread" | "new message" | "new messages" | "未读" | "新消息" | "新邮件"
    ) {
        return true;
    }
    if let Some(number) = lower.split_once(" unread").map(|(number, _)| number) {
        if count_only(number) {
            return true;
        }
    }
    for suffix in [" 条新消息", " 条未读"] {
        if let Some(prefix) = lower.strip_suffix(suffix) {
            let number = prefix.rsplit('·').next().unwrap_or(prefix).trim();
            if count_only(number) {
                return true;
            }
        }
    }
    false
}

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

fn unread_now(bundle: &str) -> Option<bool> {
    let app = running_app(bundle)?;
    let pid = app.processIdentifier();
    if pid <= 0 || !unsafe { AXIsProcessTrusted() } {
        return None;
    }
    let root = unsafe { AXUIElementCreateApplication(pid) };
    if root.is_null() {
        return None;
    }
    let result = ax_has_unread(root);
    unsafe { CFRelease(root) };
    Some(result)
}

#[derive(Default)]
pub struct MacChatProvider {
    seen: Mutex<HashMap<&'static str, bool>>,
    permission: Mutex<bool>,
    pending: Mutex<Option<std::sync::mpsc::Receiver<Vec<NotificationEvent>>>>,
    refreshing: Mutex<bool>,
    last_refresh_ms: Mutex<u64>,
}

impl MacChatProvider {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn accessibility_trusted(&self) -> bool {
        let trusted = unsafe { AXIsProcessTrusted() };
        *self.permission.lock().unwrap_or_else(|e| e.into_inner()) = trusted;
        trusted
    }

    pub fn request_accessibility(&self) {
        if !self.accessibility_trusted() {
            crate::media::prompt_accessibility();
        }
    }

    pub fn open_app(&self, app_id: &str) -> Result<(), String> {
        let app = CHAT_APPS
            .iter()
            .find(|a| a.app_id == app_id)
            .ok_or_else(|| "未知聊天应用".to_string())?;
        self.open_bundle(app.bundle, app.display_name)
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
        let mut last = self
            .last_refresh_ms
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if now_ms.saturating_sub(*last) < DETECT_INTERVAL_MS {
            return;
        }
        *last = now_ms;
        *refreshing = true;
        let (tx, rx) = std::sync::mpsc::channel();
        *self
            .pending
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = Some(rx);
        std::thread::Builder::new()
            .name("jarvis-mac-notify".into())
            .spawn(move || {
                let mut events = Vec::new();
                let now = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .ok()
                    .map(|d| d.as_millis() as u64)
                    .unwrap_or(0);
                for app in CHAT_APPS {
                    if unread_now(app.bundle) == Some(true) {
                        let mut event =
                            NotificationEvent::chat("macos.ax-chat", app.app_id, app.display_name)
                                .with_identity(format!("{}:{}", app.app_id, now / DETECT_INTERVAL_MS))
                                .without_preview(now)
                                .with_badge(NotificationBadge::Unread);
                        event.title = app.display_name.into();
                        event.body = format!("{} 有新消息", app.display_name);
                        events.push(event);
                    }
                }
                let _ = tx.send(events);
            })
            .ok();
    }
}

impl NotificationProvider for MacChatProvider {
    fn drain(&self) -> Result<Vec<NotificationEvent>, PlatformError> {
        if !self.accessibility_trusted() {
            return Err(PlatformError::PermissionDenied);
        }
        let mut pending = self
            .pending
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let received = pending.as_ref().and_then(|rx| rx.try_recv().ok());
        if let Some(events) = received {
            *pending = None;
            *self
                .refreshing
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = false;
            let mut seen = self.seen.lock().unwrap_or_else(|e| e.into_inner());
            let mut fresh = Vec::new();
            for event in events {
                let Some(app) = CHAT_APPS.iter().find(|a| a.app_id == event.app_id) else {
                    continue;
                };
                let was_unread = seen.insert(app.bundle, true).unwrap_or(false);
                if !was_unread {
                    fresh.push(event);
                }
            }
            for app in CHAT_APPS {
                if !fresh.iter().any(|event| event.app_id == app.app_id) {
                    seen.insert(app.bundle, false);
                }
            }
            return Ok(fresh);
        }
        drop(pending);
        self.start_refresh();
        Ok(Vec::new())
    }
}

/// 用户是否已允许贾维斯读取聊天窗口状态。
pub fn accessibility_trusted() -> bool {
    unsafe { AXIsProcessTrusted() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chat_app_ids_match_the_shared_messenger_identifiers() {
        assert_eq!(CHAT_APPS.len(), 5);
        assert!(CHAT_APPS.iter().any(|app| app.app_id == "WeChat"));
        assert!(CHAT_APPS.iter().any(|app| app.app_id == "Feishu"));
        assert!(CHAT_APPS.iter().all(|app| !app.bundle.is_empty()));
    }

    #[test]
    fn unread_labels_are_narrow_and_do_not_treat_ordinary_messages_as_unread() {
        assert!(contains_unread_label("2 unread messages"));
        assert!(contains_unread_label("微信 · 3 条新消息"));
        assert!(!contains_unread_label("消息记录"));
        assert!(!contains_unread_label("chat history"));
        assert!(!contains_unread_label("今天有新消息吗？"));
    }
}

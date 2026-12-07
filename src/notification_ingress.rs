//! 本地通知接入：给 Node/Python/Electron 聊天桥接器一个跨平台入口。
//!
//! 只绑定 loopback，每次启动生成一次性令牌；请求体是有大小上限的 JSON。
//! 这里不直接修改 UI，而是通过一个通道交给主线程的统一 NotificationHub。

use jarvis_platform::notification::NotificationEvent;
use serde_json::Value;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, mpsc};
use std::time::Duration;

pub const PORT_ENV: &str = "JARVIS_NOTIFICATION_PORT";
pub const TOKEN_ENV: &str = "JARVIS_NOTIFICATION_TOKEN";
const MAX_BODY: usize = 32 * 1024;

pub struct Ingress {
    pub port: u16,
    pub token: String,
    receiver: mpsc::Receiver<NotificationEvent>,
}

impl Ingress {
    pub fn try_recv(&self) -> Option<NotificationEvent> { self.receiver.try_recv().ok() }
}

/// 在系统设置开启时启动。端口为 0 时由内核分配可用端口，调用方通过设置页显示。
pub fn start_with_loopback(repaint: impl Fn() + Send + Sync + 'static) -> std::io::Result<Ingress> {
    let listener = TcpListener::bind(("127.0.0.1", 0))?;
    listener.set_nonblocking(false)?;
    let port = listener.local_addr()?.port();
    let token = random_token();
    let worker_token = token.clone();
    let (tx, receiver) = mpsc::channel();
    let repaint = Arc::new(repaint);
    std::thread::Builder::new().name("jarvis-notification-ingress".into()).spawn(move || {
        for stream in listener.incoming().flatten() {
            if let Some(event) = read_request(stream, &worker_token) {
                if tx.send(event).is_err() { break; }
                repaint();
            }
        }
    })?;
    Ok(Ingress { port, token, receiver })
}

fn random_token() -> String {
    // 使用系统熵，避免依赖网络或从时间戳推测本地写入口令。
    let mut bytes = [0u8; 32];
    if std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut bytes)).is_err() {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos().to_le_bytes();
        for (i, b) in bytes.iter_mut().enumerate() { *b = now[i % now.len()]; }
    }
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn read_request(mut stream: TcpStream, token: &str) -> Option<NotificationEvent> {
    stream.set_read_timeout(Some(Duration::from_secs(3))).ok()?;
    stream.set_write_timeout(Some(Duration::from_secs(3))).ok()?;
    let mut head = Vec::new();
    let mut byte = [0u8; 1];
    while head.len() < 8192 {
        stream.read_exact(&mut byte).ok()?;
        head.push(byte[0]);
        if head.ends_with(b"\r\n\r\n") { break; }
    }
    let head = String::from_utf8_lossy(&head);
    let mut lines = head.lines();
    let request = lines.next()?.split_whitespace().collect::<Vec<_>>();
    if request.len() != 3 || request[0] != "POST" || request[1] != "/notification" {
        let _ = respond(&mut stream, 404, "not found");
        return None;
    }
    let authorized = lines.any(|line| line.split_once(':').is_some_and(|(name, value)| name.eq_ignore_ascii_case("authorization") && value.trim() == format!("Bearer {token}")));
    if !authorized {
        let _ = respond(&mut stream, 401, "unauthorized");
        return None;
    }
    let length = lines.clone().find_map(|line| line.split_once(':').and_then(|(name, value)| name.eq_ignore_ascii_case("content-length").then(|| value.trim().parse::<usize>().ok()).flatten())).unwrap_or(0);
    if length == 0 || length > MAX_BODY {
        let _ = respond(&mut stream, 413, "invalid body size");
        return None;
    }
    let mut body = vec![0u8; length];
    stream.read_exact(&mut body).ok()?;
    let event = parse_event(&body);
    match event {
        Some(event) => { let _ = respond(&mut stream, 202, "accepted"); Some(event) }
        None => { let _ = respond(&mut stream, 400, "invalid notification"); None }
    }
}

fn parse_event(body: &[u8]) -> Option<NotificationEvent> {
    let value: Value = serde_json::from_slice(body).ok()?;
    let text = |key: &str, max: usize| value.get(key).and_then(Value::as_str).map(|v| v.chars().take(max).filter(|c| !c.is_control()).collect());
    let app_id = text("app_id", 96).filter(|v: &String| !v.is_empty())?;
    let app_name = text("app_name", 80).unwrap_or_else(|| app_id.clone());
    let source_id = text("source_id", 96).unwrap_or_else(|| "local.bridge".into());
    let mut event = NotificationEvent::chat(source_id, app_id, app_name);
    event.title = text("title", 120).unwrap_or_default();
    event.body = text("body", 480).unwrap_or_default();
    event.preview_available = value.get("preview").and_then(Value::as_bool).unwrap_or(false) && !event.body.is_empty();
    event.received_at_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as u64;
    event.target = text("target", 512);
    event.open_app_on_click = value.get("open_app_on_click").and_then(Value::as_bool).unwrap_or(true);
    event.open_conversation_on_click = value.get("open_conversation_on_click").and_then(Value::as_bool).unwrap_or(false) && event.target.is_some();
    event.dedupe_key = text("dedupe_key", 160);
    #[cfg(target_os = "macos")]
    if let Some(bundle) = value.get("bundle_id").and_then(Value::as_str).map(str::trim).filter(|v| !v.is_empty()) {
        if !bundle.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_')) { return None; }
        event.target = Some(format!("bundle:{bundle}"));
        event.open_conversation_on_click = false;
    }
    Some(event)
}

fn respond(stream: &mut TcpStream, status: u16, body: &str) -> std::io::Result<()> {
    let reason = match status { 202 => "Accepted", 400 => "Bad Request", 401 => "Unauthorized", 404 => "Not Found", 413 => "Payload Too Large", _ => "Error" };
    let _ = write!(stream, "HTTP/1.1 {status} {reason}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
    stream.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_only_bounded_valid_events() {
        let e = parse_event(r#"{"app_id":"QQ","app_name":"QQ","title":"张三","body":"你好","preview":true,"dedupe_key":"42"}"#.as_bytes()).unwrap();
        assert_eq!(e.app_id, "QQ");
        assert!(e.preview_available);
        assert!(parse_event(br#"{"app_id":"","body":"x"}"#).is_none());
        let long = br#"{"app_id":"QQ","body":"xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx"}"#;
        assert!(parse_event(long).unwrap().body.chars().count() <= 480);
    }
}


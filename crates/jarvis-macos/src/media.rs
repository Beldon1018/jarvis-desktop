//! macOS 媒体适配器：MediaRemote、Accessibility、CoreAudio 与系统音量。
//!
//! 本模块只返回平台快照和控制结果；egui 纹理、播放器页面和业务合并规则留在上层。

use jarvis_core::{MediaKind, Transport};
use serde::Deserialize;
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::PathBuf,
    process::Command,
    sync::Mutex,
    time::{Duration, Instant},
};

const HELPER: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/jarvis-media-helper"));

/// 平台适配器返回的媒体快照。封面以文件路径交接，纹理仍由 UI 层创建。
#[derive(Clone, Debug, PartialEq)]
pub struct MacMediaSnapshot {
    pub source: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub kind: MediaKind,
    pub playing: bool,
    pub position: f64,
    pub duration: f64,
    pub sampled_at: Instant,
    pub artwork_token: String,
    pub artwork_path: Option<PathBuf>,
    pub volume: Option<(u32, bool)>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Snapshot {
    active: bool,
    source: String,
    title: String,
    artist: String,
    album: String,
    playing: bool,
    position: f64,
    duration: f64,
    artwork_token: String,
    audio_active: bool,
    fallback: bool,
    permission_denied: bool,
}

static ACCESSIBILITY_DENIED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

#[derive(Clone, Debug)]
struct AxReading {
    source: String,
    title: String,
    artist: String,
    album: String,
    position: f64,
    duration: f64,
}

#[derive(Default, Clone)]
struct AxNode {
    role: String,
    value: String,
    description: String,
}

type CFTypeRef = *const std::ffi::c_void;
type CFStringRef = *const std::ffi::c_void;
type CFArrayRef = *const std::ffi::c_void;
type AXUIElementRef = *const std::ffi::c_void;

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrusted() -> bool;
    fn AXUIElementCreateApplication(pid: i32) -> AXUIElementRef;
    fn AXUIElementCopyAttributeValue(
        element: AXUIElementRef,
        attribute: CFStringRef,
        value: *mut CFTypeRef,
    ) -> i32;
    fn CFRelease(value: CFTypeRef);
    fn CFGetTypeID(value: CFTypeRef) -> usize;
    fn CFStringGetTypeID() -> usize;
    fn CFArrayGetTypeID() -> usize;
    fn CFStringGetCString(value: CFStringRef, buffer: *mut i8, size: isize, encoding: u32) -> bool;
    fn CFArrayGetCount(array: CFArrayRef) -> isize;
    fn CFArrayGetValueAtIndex(array: CFArrayRef, index: isize) -> *const std::ffi::c_void;
}

const UTF8_ENCODING: u32 = 0x0800_0100;

unsafe fn ax_attribute(element: AXUIElementRef, attribute: &'static str) -> Option<CFTypeRef> {
    use core_foundation::base::TCFType;
    let attribute = core_foundation::string::CFString::from_static_string(attribute);
    let mut value: CFTypeRef = std::ptr::null();
    (unsafe {
        AXUIElementCopyAttributeValue(
            element,
            attribute.as_concrete_TypeRef() as CFStringRef,
            &mut value,
        )
    } == 0
        && !value.is_null())
    .then_some(value)
}

unsafe fn cf_string(value: CFTypeRef) -> Option<String> {
    if value.is_null() || unsafe { CFGetTypeID(value) } != unsafe { CFStringGetTypeID() } {
        return None;
    }
    let mut buffer = vec![0_i8; 8192];
    unsafe {
        CFStringGetCString(
            value,
            buffer.as_mut_ptr(),
            buffer.len() as isize,
            UTF8_ENCODING,
        )
    }
    .then(|| {
        String::from_utf8_lossy(unsafe { std::ffi::CStr::from_ptr(buffer.as_ptr()) }.to_bytes())
            .into_owned()
    })
}

unsafe fn ax_text(element: AXUIElementRef, attribute: &'static str) -> String {
    let Some(value) = (unsafe { ax_attribute(element, attribute) }) else {
        return String::new();
    };
    let text = unsafe { cf_string(value) }.unwrap_or_default();
    unsafe { CFRelease(value) };
    text
}

unsafe fn collect_ax(element: AXUIElementRef, depth: usize, nodes: &mut Vec<AxNode>) {
    if depth > 32 || nodes.len() >= 1600 {
        return;
    }
    let role = unsafe { ax_text(element, "AXRole") };
    let (value, description) = match role.as_str() {
        "AXStaticText" => (unsafe { ax_text(element, "AXValue") }, String::new()),
        "AXLink" => (String::new(), unsafe { ax_text(element, "AXDescription") }),
        "AXImage" => (String::new(), unsafe { ax_text(element, "AXDescription") }),
        _ => (String::new(), String::new()),
    };
    nodes.push(AxNode {
        role,
        value,
        description,
    });
    let Some(children) = (unsafe { ax_attribute(element, "AXChildren") }) else {
        return;
    };
    if unsafe { CFGetTypeID(children) } == unsafe { CFArrayGetTypeID() } {
        let array = children as CFArrayRef;
        let count = unsafe { CFArrayGetCount(array) }.max(0);
        for index in 0..count {
            let child = unsafe { CFArrayGetValueAtIndex(array, index) } as AXUIElementRef;
            if !child.is_null() {
                unsafe { collect_ax(child, depth + 1, nodes) };
            }
        }
    }
    unsafe { CFRelease(children) };
}

fn fallback_pid(source: &str) -> Option<i32> {
    use std::sync::Mutex;
    static CACHE: Mutex<Option<(Instant, String, i32)>> = Mutex::new(None);
    let mut cache = CACHE.lock().unwrap_or_else(|error| error.into_inner());
    if let Some((at, name, pid)) = cache.as_ref() {
        if name == source && at.elapsed() < Duration::from_secs(3) {
            return Some(*pid);
        }
    }
    let aliases: &[&str] = match source {
        "汽水音乐" => &["汽水音乐"],
        "QQ音乐" => &["QQ音乐", "QQMusic", "QQMusicMac"],
        "网易云音乐" => &["网易云音乐", "NeteaseMusic"],
        "酷狗音乐" => &["酷狗音乐", "KugouMusic"],
        "酷我音乐" => &["酷我音乐", "KuwoMusic"],
        _ => &[],
    };
    let pid = aliases.iter().find_map(|name| {
        let output = Command::new("/usr/bin/pgrep")
            .args(["-x", name])
            .output()
            .ok()?;
        output
            .status
            .success()
            .then(|| {
                String::from_utf8_lossy(&output.stdout)
                    .lines()
                    .next()?
                    .parse::<i32>()
                    .ok()
            })
            .flatten()
    });
    if let Some(pid) = pid {
        *cache = Some((Instant::now(), source.to_string(), pid));
    } else {
        *cache = None;
    }
    pid
}

static AX_READING: std::sync::Mutex<Option<AxReading>> = std::sync::Mutex::new(None);
static AX_REFRESH: std::sync::OnceLock<std::sync::mpsc::SyncSender<()>> =
    std::sync::OnceLock::new();

fn cached_ax_reading() -> Option<AxReading> {
    AX_READING
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .clone()
}

/// Read Electron/WebKit accessibility trees from the host UI thread.
/// WebArea children are lazily built and are incomplete when queried from
/// the media polling thread.
pub fn refresh_ax() {
    let trusted = unsafe { AXIsProcessTrusted() };
    ACCESSIBILITY_DENIED.store(!trusted, std::sync::atomic::Ordering::Relaxed);
    if !trusted {
        *AX_READING.lock().unwrap_or_else(|error| error.into_inner()) = None;
        return;
    }
    for source in ["汽水音乐", "QQ音乐", "网易云音乐", "酷狗音乐", "酷我音乐"] {
        if fallback_pid(source).is_none() {
            continue;
        }
        if let Some(reading) = ax_reading(source) {
            *AX_READING.lock().unwrap_or_else(|error| error.into_inner()) = Some(reading);
            return;
        }
    }
    *AX_READING.lock().unwrap_or_else(|error| error.into_inner()) = None;
}

/// AX 读取 Electron 的完整 WebArea 可能需要几十毫秒。放到主机进程内的
/// 单线程队列执行，避免每个采样周期阻塞 egui 动画帧；缓存仍由互斥锁共享。
pub fn refresh_ax_async() {
    let tx = AX_REFRESH.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        let _ = std::thread::Builder::new()
            .name("jarvis-accessibility".into())
            .spawn(move || {
                while rx.recv().is_ok() {
                    refresh_ax();
                }
            });
        tx
    });
    let _ = tx.try_send(());
}

fn ax_nodes(source: &str) -> Option<(i32, Vec<AxNode>)> {
    if !unsafe { AXIsProcessTrusted() } {
        return None;
    }
    let pid = fallback_pid(source)?;
    let root = unsafe { AXUIElementCreateApplication(pid) };
    if root.is_null() {
        return None;
    }
    let mut nodes = Vec::new();
    let windows = unsafe { ax_attribute(root, "AXWindows") };
    if let Some(windows) = windows {
        if unsafe { CFGetTypeID(windows) } == unsafe { CFArrayGetTypeID() } {
            let array = windows as CFArrayRef;
            for index in 0..unsafe { CFArrayGetCount(array) }.max(0) {
                let window = unsafe { CFArrayGetValueAtIndex(array, index) } as AXUIElementRef;
                if !window.is_null() {
                    unsafe { collect_ax(window, 0, &mut nodes) };
                }
            }
        }
        unsafe { CFRelease(windows) };
    }
    unsafe { CFRelease(root as CFTypeRef) };
    Some((pid, nodes))
}

fn ax_reading(source: &str) -> Option<AxReading> {
    let (_, nodes) = ax_nodes(source)?;
    if std::env::var_os("JARVIS_AX_DEBUG").is_some() {
        eprintln!("AX nodes={}", nodes.len());
        for (index, node) in nodes.iter().take(80).enumerate() {
            eprintln!(
                "{index}: role={:?} value={:?} desc={:?}",
                node.role, node.value, node.description
            );
        }
    }

    let fixed = [
        "推荐",
        "听歌模式",
        "我的音乐",
        "我喜欢的音乐",
        "抖音收藏的音乐",
        "历史播放",
        "创建的歌单",
        "关注",
        "VIP",
        "全景声",
    ];
    let time_pattern = regex::Regex::new(r#"^\s*\d{1,2}:\d{2}\s*(/|$)"#).ok()?;
    let number_pattern = regex::Regex::new(r#"^\d+[wW万+]*$"#).ok()?;
    let is_metadata = |value: &str| {
        let text = value.trim();
        !text.is_empty()
            && !fixed.contains(&text)
            && !time_pattern.is_match(text)
            && text.chars().count() <= 120
            && !number_pattern.is_match(text)
    };
    let artwork = nodes.iter().position(|node| {
        node.role == "AXImage"
            && (node.description.contains(".jpg")
                || node.description.contains(".png")
                || node.description.contains(".webp"))
    })?;
    let title_index = nodes[artwork + 1..]
        .iter()
        .position(|node| node.role == "AXStaticText" && is_metadata(&node.value))?
        + artwork
        + 1;
    let title = nodes[title_index].value.trim().to_string();
    if title.is_empty() {
        return None;
    }
    let mut artist = String::new();
    if let Some(link_index) = nodes[title_index + 1..]
        .iter()
        .position(|node| node.role == "AXLink")
        .map(|index| index + title_index + 1)
    {
        artist = nodes[link_index].description.trim().to_string();
        if artist.is_empty() {
            artist = nodes[link_index + 1..]
                .iter()
                .find(|node| node.role == "AXStaticText" && is_metadata(&node.value))
                .map(|node| node.value.trim().to_string())
                .unwrap_or_default();
        }
    }
    let progress_pattern =
        regex::Regex::new(r"^\s*(\d{1,2}):(\d{2})\s*/\s*(\d{1,2}):(\d{2})\s*$").ok()?;
    let mut position = 0.0;
    let mut duration = 0.0;
    for node in nodes.iter().filter(|node| node.role == "AXStaticText") {
        let Some(caps) = progress_pattern.captures(&node.value) else {
            continue;
        };
        let minute = caps[1].parse::<f64>().ok()?;
        let second = caps[2].parse::<f64>().ok()?;
        let total_minute = caps[3].parse::<f64>().ok()?;
        let total_second = caps[4].parse::<f64>().ok()?;
        position = minute * 60.0 + second;
        duration = total_minute * 60.0 + total_second;
    }
    Some(AxReading {
        source: source.to_string(),
        title,
        artist,
        album: String::new(),
        position,
        duration,
    })
}

#[derive(Default)]
struct FallbackClock {
    key: String,
    position: f64,
    changed_at: Option<Instant>,
    playing: bool,
    advances: u8,
}

fn fallback_playing(snapshot: &Snapshot, now: Instant) -> bool {
    static CLOCK: Mutex<FallbackClock> = Mutex::new(FallbackClock {
        key: String::new(),
        position: 0.0,
        changed_at: None,
        playing: false,
        advances: 0,
    });
    let mut clock = CLOCK.lock().unwrap_or_else(|error| error.into_inner());
    let key = format!("{}|{}|{}", snapshot.source, snapshot.title, snapshot.artist);
    if clock.key != key {
        clock.key = key;
        clock.position = snapshot.position;
        clock.changed_at = Some(now);
        clock.playing = snapshot.audio_active && snapshot.position > 0.0;
        clock.advances = 0;
    } else if snapshot.position > clock.position + 0.05 {
        clock.position = snapshot.position;
        clock.changed_at = Some(now);
        clock.advances = clock.advances.saturating_add(1);
        // 单次滞后的 AX 数字更新不足以证明仍在播放；连续两次推进才切换为播放。
        if clock.advances >= 2 || snapshot.audio_active {
            clock.playing = true;
        }
    } else if (snapshot.position - clock.position).abs() < 0.05
        && clock
            .changed_at
            .is_none_or(|at| now.duration_since(at) >= Duration::from_millis(1200))
    {
        clock.playing = false;
        clock.advances = 0;
    } else if snapshot.position < clock.position - 0.05 {
        // 用户拖动进度会向后跳，不把这次变化当成暂停。
        clock.position = snapshot.position;
        clock.changed_at = Some(now);
        clock.advances = 0;
    }
    clock.playing
}

fn cache_root() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("HOME")?).join("Library/Caches/Jarvis"))
}

fn helper_path() -> Option<PathBuf> {
    let root = cache_root()?.join("bin");
    fs::create_dir_all(&root).ok()?;
    let _ = fs::set_permissions(&root, fs::Permissions::from_mode(0o700));
    let path = root.join("jarvis-media-helper");
    if fs::read(&path).ok().as_deref() != Some(HELPER) {
        fs::write(&path, HELPER).ok()?;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).ok()?;
    }
    Some(path)
}

fn media_root() -> Option<PathBuf> {
    let root = cache_root()?.join("media");
    fs::create_dir_all(&root).ok()?;
    Some(root)
}

fn snapshot() -> Option<Snapshot> {
    let output = Command::new(helper_path()?)
        .arg("snapshot")
        .env("JARVIS_MEDIA_CACHE", media_root()?)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    serde_json::from_slice::<Snapshot>(&output.stdout).ok()
}

fn app_bundle(source: &str) -> Option<&'static str> {
    match source {
        "汽水音乐" => Some("com.soda.music"),
        "Spotify" => Some("com.spotify.client"),
        "Apple Music" => Some("com.apple.Music"),
        "QQ音乐" => Some("com.tencent.QQMusicMac"),
        "网易云音乐" => Some("com.netease.163music"),
        "酷狗音乐" => Some("com.kugou.music"),
        "酷我音乐" => Some("com.kuwo.music"),
        _ => None,
    }
}

fn action(action: &str, value: Option<f64>, source: &str) -> bool {
    let Some(helper) = helper_path() else {
        return false;
    };
    let mut command = Command::new(helper);
    command.arg(action);
    if let Some(value) = value {
        command.arg(value.max(0.0).to_string());
    }
    if let Some(bundle) = app_bundle(source) {
        command.arg("--bundle").arg(bundle);
    }
    let ok = command.output().is_ok_and(|output| output.status.success());
    if ok {
        volume_cache().lock().ok().map(|mut cache| cache.0 = None);
    }
    ok
}

fn volume_cache() -> &'static Mutex<(Option<Instant>, Option<(u32, bool)>)> {
    static CACHE: Mutex<(Option<Instant>, Option<(u32, bool)>)> = Mutex::new((None, None));
    &CACHE
}

pub fn system_volume() -> Option<(u32, bool)> {
    let mut cache = volume_cache()
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    if cache
        .0
        .is_some_and(|at| at.elapsed() < Duration::from_secs(1))
    {
        return cache.1;
    }
    let output=Command::new("/usr/bin/osascript")
        .args(["-e","set v to get volume settings\nreturn (output volume of v as text) & \"|\" & (output muted of v as text)"])
        .output().ok();
    let value = output.filter(|out| out.status.success()).and_then(|out| {
        let text = String::from_utf8_lossy(&out.stdout);
        let (volume, muted) = text.trim().split_once('|')?;
        Some((
            volume.trim().parse::<u32>().ok()?.min(100),
            muted.trim().eq_ignore_ascii_case("true"),
        ))
    });
    cache.0 = Some(Instant::now());
    cache.1 = value;
    value
}

pub fn set_volume(percent: u32) -> bool {
    let script = format!(
        "set volume output volume {}; set volume output muted false",
        percent.min(100)
    );
    let ok = Command::new("/usr/bin/osascript")
        .args(["-e", &script])
        .output()
        .is_ok_and(|output| output.status.success());
    if ok {
        if let Ok(mut cache) = volume_cache().lock() {
            cache.0 = None;
        }
    }
    ok
}

pub fn set_mute(muted: bool) -> bool {
    let script = format!("set volume output muted {muted}");
    let ok = Command::new("/usr/bin/osascript")
        .args(["-e", &script])
        .output()
        .is_ok_and(|output| output.status.success());
    if ok {
        if let Ok(mut cache) = volume_cache().lock() {
            cache.0 = None;
        }
    }
    ok
}

pub fn query() -> Option<MacMediaSnapshot> {
    let mut snapshot = snapshot()?;
    if !snapshot.active || snapshot.title.trim().is_empty() {
        if let Some(reading) = cached_ax_reading()
            .filter(|reading| snapshot.source == "系统媒体" || snapshot.source == reading.source)
        {
            snapshot.active = true;
            snapshot.fallback = true;
            snapshot.permission_denied = false;
            snapshot.title = reading.title;
            snapshot.artist = reading.artist;
            snapshot.album = reading.album;
            snapshot.position = reading.position;
            snapshot.duration = reading.duration;
            snapshot.source = reading.source;
        }
    }
    if !snapshot.active || snapshot.title.trim().is_empty() {
        return None;
    }
    let now = Instant::now();
    let source = if snapshot.source.trim().is_empty() {
        "系统媒体".to_string()
    } else {
        snapshot.source.clone()
    };
    let music_source = matches!(
        source.as_str(),
        "汽水音乐" | "Spotify" | "Apple Music" | "QQ音乐" | "网易云音乐" | "酷狗音乐" | "酷我音乐"
    );
    let playing = if snapshot.fallback {
        fallback_playing(&snapshot, now)
    } else {
        snapshot.playing
    };
    let artwork_path = if snapshot.artwork_token.is_empty() {
        None
    } else {
        Some(media_root()?.join(&snapshot.artwork_token))
    };
    Some(MacMediaSnapshot {
        title: snapshot.title,
        artist: snapshot.artist,
        album: snapshot.album,
        source,
        kind: if music_source {
            MediaKind::Music
        } else {
            MediaKind::Unknown
        },
        playing,
        position: snapshot.position,
        duration: snapshot.duration,
        sampled_at: now,
        artwork_token: snapshot.artwork_token,
        artwork_path,
        volume: system_volume(),
    })
}

pub fn accessibility_denied() -> bool {
    ACCESSIBILITY_DENIED.load(std::sync::atomic::Ordering::Relaxed)
}

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrustedWithOptions(options: core_foundation::dictionary::CFDictionaryRef)
        -> bool;
    static kAXTrustedCheckOptionPrompt: core_foundation::string::CFStringRef;
}

/// Ask TCC from the long-lived host process. Never call this from the
/// short-lived media helper, or macOS will emit a new prompt on every poll.
pub fn prompt_accessibility() {
    use core_foundation::{
        base::TCFType, boolean::CFBoolean, dictionary::CFDictionary, string::CFString,
    };
    let key = unsafe { CFString::wrap_under_get_rule(kAXTrustedCheckOptionPrompt) };
    let options =
        CFDictionary::from_CFType_pairs(&[(key.as_CFType(), CFBoolean::true_value().as_CFType())]);
    unsafe {
        let _ = AXIsProcessTrustedWithOptions(options.as_concrete_TypeRef());
    }
}

#[cfg(test)]
#[test]
#[ignore = "读取本机汽水音乐窗口，需要辅助功能权限"]
fn live_soda_ax_reading() {
    let trusted = unsafe { AXIsProcessTrusted() };
    let pid = fallback_pid("汽水音乐");
    let reading = ax_reading("汽水音乐");
    panic!("trusted={trusted} pid={pid:?} reading={reading:#?}");
}

#[test]
#[ignore = "读取本机汽水音乐，验证 AX 后台线程"]
fn background_ax_reader_keeps_metadata_available() {
    let reading = std::thread::spawn(|| {
        refresh_ax();
        cached_ax_reading()
    })
    .join()
    .unwrap();
    assert!(
        reading
            .as_ref()
            .is_some_and(|reading| !reading.title.trim().is_empty()),
        "后台线程应读到当前歌曲：{reading:#?}"
    );
}

#[test]
fn fallback_clock_requires_progress_and_settles_paused() {
    let start = Instant::now();
    let mut snapshot = Snapshot {
        source: "fallback-test".into(),
        title: "unique-track".into(),
        artist: "test".into(),
        position: 10.0,
        ..Default::default()
    };
    assert!(!fallback_playing(&snapshot, start));
    snapshot.position = 11.0;
    assert!(
        !fallback_playing(&snapshot, start + Duration::from_secs(1)),
        "单次滞后位置不能立刻判为播放"
    );
    snapshot.position = 12.0;
    assert!(
        fallback_playing(&snapshot, start + Duration::from_secs(2)),
        "连续推进后应为播放"
    );
    assert!(
        !fallback_playing(&snapshot, start + Duration::from_millis(3500)),
        "位置停住后应收敛为暂停"
    );
}

#[test]
fn music_sources_map_to_their_exact_bundle_identifiers() {
    assert_eq!(app_bundle("汽水音乐"), Some("com.soda.music"));
    assert_eq!(app_bundle("Spotify"), Some("com.spotify.client"));
    assert_eq!(app_bundle("Apple Music"), Some("com.apple.Music"));
    assert_eq!(app_bundle("未知播放器"), None);
}

pub fn control(cmd: Transport, source: &str) -> bool {
    match cmd {
        Transport::Toggle => action("toggle", None, source),
        Transport::Next => action("next", None, source),
        Transport::Prev => action("previous", None, source),
        Transport::Seek(seconds) => action("seek", Some(seconds), source),
        Transport::SetVolume(percent) => set_volume(percent),
        Transport::SetMute(muted) => set_mute(muted),
    }
}

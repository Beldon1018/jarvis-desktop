//! 媒体读取与控制协议。

use jarvis_core::{MediaKind, Transport};
use std::sync::mpsc::Receiver;
use std::time::Instant;

/// UI 可消费的媒体快照，不包含纹理、系统会话句柄或平台对象。
#[derive(Clone, Debug, PartialEq)]
pub struct MediaSnapshot {
    pub source: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub kind: MediaKind,
    pub playing: bool,
    pub position: f64,
    pub duration: f64,
    pub sampled_at: Option<Instant>,
    pub volume: Option<(u32, bool)>,
}

impl Default for MediaSnapshot {
    fn default() -> Self {
        Self {
            source: String::new(),
            title: String::new(),
            artist: String::new(),
            album: String::new(),
            kind: MediaKind::Unknown,
            playing: false,
            position: 0.0,
            duration: 0.0,
            sampled_at: None,
            volume: None,
        }
    }
}

impl MediaSnapshot {
    pub fn has_track(&self) -> bool {
        !self.title.trim().is_empty()
    }
}

/// 媒体控制失败分类。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaControlError {
    Unavailable,
    Busy,
    Rejected,
}

/// 读取当前媒体会话。返回值必须是最近一次真实系统快照，不得伪造歌曲或进度。
pub trait MediaProvider: Send + Sync {
    fn snapshot(&self) -> Option<MediaSnapshot>;
}

/// 向指定播放器发送标准控制命令。
pub trait MediaController: Send + Sync {
    /// 带返回通道的命令（跳转、音量）由后台线程完成后回报。
    fn send(
        &self,
        source: &str,
        command: Transport,
    ) -> Result<Option<Receiver<bool>>, MediaControlError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_snapshot_has_no_track() {
        let snapshot = MediaSnapshot::default();
        assert!(!snapshot.has_track());
        assert_eq!(snapshot.kind, MediaKind::Unknown);
    }

    #[test]
    fn title_is_the_track_identity() {
        let snapshot = MediaSnapshot {
            title: "  ".into(),
            source: "com.soda.music".into(),
            ..Default::default()
        };
        assert!(!snapshot.has_track());
        let snapshot = MediaSnapshot {
            title: "纹身".into(),
            ..snapshot
        };
        assert!(snapshot.has_track());
    }
}

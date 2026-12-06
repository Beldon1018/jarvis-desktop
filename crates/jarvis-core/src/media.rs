//! 平台无关的媒体会话契约。
//!
//! 播放器适配器只负责把系统能力映射到这里；UI 与业务逻辑不得直接依赖 Windows
//! SMTC、macOS MediaRemote 或某个音乐客户端的原始类型。

/// 媒体类型。浏览器和部分播放器经常把视频误报为音乐，需要由适配层判定。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MediaKind {
    Music,
    Video,
    #[default]
    Unknown,
}

/// 对当前媒体会话发出的标准控制命令。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Transport {
    Toggle,
    Next,
    Prev,
    /// 跳到第几秒。
    Seek(f64),
    SetVolume(u32),
    SetMute(bool),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn media_kind_defaults_to_unknown() {
        assert_eq!(MediaKind::default(), MediaKind::Unknown);
    }

    #[test]
    fn transport_preserves_command_payloads() {
        assert_eq!(Transport::Seek(42.5), Transport::Seek(42.5));
        assert_ne!(Transport::SetVolume(20), Transport::SetVolume(80));
        assert_ne!(Transport::SetMute(true), Transport::SetMute(false));
    }
}

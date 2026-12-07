//! 设置页使用的平台能力与系统文案。
//!
//! 这里只描述当前构建实际支持的能力，不把未实现的 Windows 功能伪装成
//! macOS 功能。设置页按能力显示或隐藏控件，文案也统一从本模块获取。

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Platform {
    Windows,
    MacOs,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Capabilities {
    pub autostart: bool,
    pub fullscreen_detection: bool,
    pub input_language_hud: bool,
    pub background_blur: bool,
    pub oled_shift: bool,
    pub capture_exclusion: bool,
    pub render_compat: bool,
    pub system_notifications: bool,
    pub notification_reader: bool,
    /// 当前平台已实现且经过实机验证的聊天应用提醒检测。
    pub chat_reminders: bool,
    /// 通过平台原生通知服务发送贾维斯的系统提醒。
    pub notification_delivery: bool,
    pub chat_adapters: bool,
    pub app_avoidance: bool,
    pub system_proxy: bool,
    pub diagnostics: bool,
}

impl Platform {
    pub(crate) fn current() -> Self {
        #[cfg(windows)]
        {
            Self::Windows
        }
        #[cfg(target_os = "macos")]
        {
            Self::MacOs
        }
        #[cfg(not(any(windows, target_os = "macos")))]
        {
            Self::Other
        }
    }

    pub(crate) fn capabilities(self) -> Capabilities {
        match self {
            Self::Windows => Capabilities {
                autostart: true,
                fullscreen_detection: true,
                input_language_hud: true,
                background_blur: true,
                oled_shift: true,
                capture_exclusion: true,
                render_compat: true,
                system_notifications: true,
                notification_reader: true,
                chat_reminders: true,
                notification_delivery: true,
                chat_adapters: true,
                app_avoidance: true,
                system_proxy: true,
                diagnostics: true,
            },
            // macOS 已有真实音乐、蓝牙、天气、邮件和日历能力；系统通知读取、
            // 托盘聊天软件监听、截图排除、Direct3D 兼容渲染仍是 Windows 专属。
            Self::MacOs => Capabilities {
                autostart: false,
                fullscreen_detection: false,
                input_language_hud: false,
                background_blur: false,
                oled_shift: false,
                capture_exclusion: false,
                render_compat: false,
                system_notifications: false,
                notification_reader: false,
                chat_reminders: true,
                notification_delivery: false,
                chat_adapters: false,
                app_avoidance: false,
                system_proxy: false,
                diagnostics: false,
            },
            Self::Other => Capabilities {
                autostart: false,
                fullscreen_detection: false,
                input_language_hud: false,
                background_blur: false,
                oled_shift: false,
                capture_exclusion: false,
                render_compat: false,
                system_notifications: false,
                notification_reader: false,
                chat_reminders: false,
                notification_delivery: false,
                chat_adapters: false,
                app_avoidance: false,
                system_proxy: false,
                diagnostics: false,
            },
        }
    }

    pub(crate) fn credential_store(self) -> &'static str {
        match self {
            Self::Windows => crate::tr!("Windows 凭据管理器", "Windows Credential Manager"),
            Self::MacOs => crate::tr!("macOS 钥匙串", "macOS Keychain"),
            Self::Other => crate::tr!("系统凭据库", "system credential store"),
        }
    }

    pub(crate) fn startup_label(self) -> &'static str {
        match self {
            Self::Windows => crate::tr!("开机启动", "Start with Windows"),
            Self::MacOs => crate::tr!("登录时启动", "Open at Login"),
            Self::Other => crate::tr!("登录时启动", "Open at Login"),
        }
    }

    pub(crate) fn startup_disabled_hint(self) -> &'static str {
        match self {
            Self::Windows => crate::tr!(
                "Windows 已禁用此启动项。点击开关前往系统设置。",
                "Windows has disabled this startup entry. Use the switch to open Windows Settings."
            ),
            Self::MacOs => crate::tr!(
                "系统已禁用此登录项。点击开关前往系统设置。",
                "The system has disabled this login item. Use the switch to open System Settings."
            ),
            Self::Other => crate::tr!(
                "系统已禁用此启动项。点击开关前往系统设置。",
                "The system has disabled this startup entry. Use the switch to open system settings."
            ),
        }
    }

    pub(crate) fn capture_unsupported_hint(self) -> &'static str {
        match self {
            Self::Windows => crate::tr!(
                "当前 Windows 版本不支持在截图和录屏中隐藏贾维斯。",
                "This version of Windows cannot hide Jarvis from screen capture."
            ),
            _ => crate::tr!(
                "当前平台不支持在截图和录屏中隐藏贾维斯。",
                "This platform cannot hide Jarvis from screen capture."
            ),
        }
    }

    pub(crate) fn system_proxy_label(self) -> &'static str {
        match self {
            Self::Windows => crate::tr!("使用 Windows 手动代理", "Use Windows manual proxy"),
            Self::MacOs => crate::tr!("使用 macOS 系统代理", "Use macOS system proxy"),
            Self::Other => crate::tr!("使用系统代理", "Use system proxy"),
        }
    }

    pub(crate) fn app_menu(self) -> &'static str {
        match self {
            Self::Windows => crate::tr!("开始菜单", "Start menu"),
            Self::MacOs => crate::tr!("应用程序菜单", "Applications menu"),
            Self::Other => crate::tr!("应用菜单", "application menu"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn macos_profile_hides_windows_only_settings() {
        let caps = Platform::MacOs.capabilities();
        assert!(!caps.autostart);
        assert!(!caps.fullscreen_detection);
        assert!(!caps.input_language_hud);
        assert!(!caps.background_blur);
        assert!(!caps.oled_shift);
        assert!(!caps.capture_exclusion);
        assert!(!caps.render_compat);
        assert!(!caps.system_notifications);
        assert!(!caps.notification_reader);
        assert!(caps.chat_reminders);
        assert!(!caps.notification_delivery);
        assert!(!caps.chat_adapters);
        assert!(!caps.app_avoidance);
        assert!(!caps.system_proxy);
        assert!(!caps.diagnostics);
    }

    #[test]
    fn windows_profile_keeps_only_implemented_windows_capabilities() {
        let caps = Platform::Windows.capabilities();
        assert!(caps.autostart);
        assert!(caps.fullscreen_detection);
        assert!(caps.input_language_hud);
        assert!(caps.background_blur);
        assert!(caps.oled_shift);
        assert!(caps.capture_exclusion);
        assert!(caps.render_compat);
        assert!(caps.system_notifications);
        assert!(caps.notification_reader);
        assert!(caps.chat_reminders);
        assert!(caps.chat_adapters);
        assert!(caps.app_avoidance);
        assert!(caps.system_proxy);
        assert!(caps.diagnostics);
    }

    #[test]
    fn platform_copy_names_the_real_credential_store() {
        let previous = crate::locale::is_english();
        crate::locale::set(crate::locale::Language::Chinese);
        assert_eq!(Platform::Windows.credential_store(), "Windows 凭据管理器");
        assert_eq!(Platform::MacOs.credential_store(), "macOS 钥匙串");
        assert_eq!(Platform::MacOs.startup_label(), "登录时启动");
        crate::locale::set(crate::locale::Language::English);
        assert_eq!(Platform::Windows.credential_store(), "Windows Credential Manager");
        assert_eq!(Platform::MacOs.credential_store(), "macOS Keychain");
        assert_eq!(Platform::MacOs.startup_label(), "Open at Login");
        crate::locale::set(if previous {
            crate::locale::Language::English
        } else {
            crate::locale::Language::Chinese
        });
    }
}

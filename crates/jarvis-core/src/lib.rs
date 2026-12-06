//! 贾维斯平台无关核心。
//!
//! 本 crate 禁止依赖 egui、窗口、系统媒体或任何平台 API。窗口外壳只能把输入
//! 转成这里的事件，再把决策映射为动画与绘制。先迁移交互状态机，后续领域模型和
//! 平台能力协议也进入这一层。

mod interaction;
pub mod media;
pub mod navigation;
pub mod time;

pub use interaction::{HoverDecision, HoverLatch, HoverTuning, IntentFeedback};
pub use media::{MediaKind, Transport};
pub use navigation::{Dock, Page, PAGE_COUNT, PAGE_NAMES, PAGE_NAMES_ENGLISH, PAGE_SHORTCUT_KEYS};
pub use time::PollClock;

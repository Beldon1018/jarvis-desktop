//! 栖屿 UI 基础层。
//!
//! 当前先迁移与平台、文件系统和系统 API 无关的动画与几何逻辑；egui 绘制、
//! 主题和页面组件随后迁入，根 crate 只通过 re-export 保持调用兼容。

pub mod anim;
pub mod mascot;
pub mod glass;
pub mod glass_shape;
pub mod oled_shift;
pub mod rtl_text;
pub mod shape;
pub mod theme;

# 栖屿 Qiyu

[![GitHub](https://img.shields.io/badge/GitHub-Beldon1018%2Fjarvis--desktop-181717?logo=github)](https://github.com/Beldon1018/jarvis-desktop)
[![Desktop CI](https://github.com/Beldon1018/jarvis-desktop/actions/workflows/ci.yml/badge.svg)](https://github.com/Beldon1018/jarvis-desktop/actions/workflows/ci.yml)
[![Release](https://github.com/Beldon1018/jarvis-desktop/actions/workflows/release.yml/badge.svg)](https://github.com/Beldon1018/jarvis-desktop/actions/workflows/release.yml)

**栖屿**（英文 **Qiyu**，原名「贾维斯」）。从 v0.1.2 起，程序与安装包使用新名称，原仓库地址继续有效。

一个面向 Windows / macOS 的开源桌面灵动岛与信息中枢。当前发布的是 v1 稳定基线；完全独立的 v2 重建方案见 [QIYU-V2-REBUILD-PLAN.md](QIYU-V2-REBUILD-PLAN.md)。

> 当前主线是 **Rust + eframe/egui**。旧 Tauri 与插件实验代码已从工作树移除，仅保留源码归档用于审计。

![栖屿 macOS 展开状态](docs/images/qiyu-macos-focus.png)

## 从旧版升级

Windows 用户运行新版安装器后，可继续使用自己原来选的安装目录；主程序改为 `qiyu.exe`。如果旧版仍在运行，请先从托盘选择「退出」，再打开桌面或开始菜单里的「栖屿」。无需卸载旧版，也不用手动搬动配置。

首次启动时，栖屿会识别并复制旧版配置，保留形象、布局、待办等记录。不会覆盖已有的新配置，也不会删除旧目录。原有账号仍使用系统凭据库，不导出密码。[完整的升级与兼容说明](docs/BRAND-MIGRATION.md)。

## 现在能做什么

- 默认是贴近屏幕顶边的收起小岛，不自动展开完整面板
- 鼠标悬停/点击展开，移开后收起；展开保持大岛形态
- 多显示器：枚举每块屏幕的完整区域与工作区，支持在主屏/副屏之间切换和重新定位
- 屏幕尺寸、DPI、菜单栏和 Dock 变化后自动重新计算位置
- 刘海/胶囊形态、顶部/底部/左侧/右侧停靠
- 黑色、奶油、毛玻璃浅色、毛玻璃深色、悬浮云等内置皮肤与主题设置
- 「设置 → 外观 → 内置形象」可在探头猫（默认）、单眼光核、像素邮差之间切换，选择立即生效并在重启后保留
- 真实的系统音乐信息：歌名、歌手、专辑、封面、播放状态、进度、歌词
- Apple Music / Spotify 走 AppleScript
- 汽水音乐、QQ 音乐、网易云音乐、酷狗音乐、酷我音乐走 macOS Accessibility + CoreAudio 适配器
- 上一首、播放/暂停、下一首、系统音量与静音
- 天气、日历、邮件、待办、番茄专注、喝水/久坐、剪贴板置物架、通知、系统性能、蓝牙设备等日常信息模块
- macOS AirPods：读取连接状态、左/右耳与充电盒独立电量，并可作为岛上常驻设备显示
- 支持主题/皮肤/页面管理；不包含 AI Agent 对话页或额度页

## 平台状态

| 平台 | 状态 |
| --- | --- |
| macOS | 已接通窗口形态、悬停展开、多屏定位、系统字体、音乐检测与控制；产物为 Intel + Apple Silicon Universal |
| Windows | 正在迁入独立平台适配层；安装器、便携包与系统入口统一使用栖屿品牌 |
| Linux | 仅作为开发/录制兼容目标，不作为正式交付平台 |

## 运行

```bash
cargo check
cargo run --bin qiyu
```

首次使用汽水音乐等播放器时，栖屿只会在岛上提示一次：前往「系统设置 → 隐私与安全性 → 辅助功能」手动添加并允许栖屿，然后重启。不会从媒体子进程反复触发系统弹窗。栖屿不会把音乐信息上传到服务器。

## 发布

GitHub Actions 会在版本标签 `v*` 推送后自动构建 macOS DMG、Windows 安装器和便携 ZIP，并上传到对应 Release。详细流程见 [docs/GITHUB-RELEASE.md](docs/GITHUB-RELEASE.md)。

## 架构

当前正在从单 crate 迁移到 `qiyu-core`、平台协议、平台适配器、UI 和功能模块分层。目标依赖方向和迁移规则见 [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)，逐项进度见 [QIYU-ZERO-BASE-REFACTOR.md](QIYU-ZERO-BASE-REFACTOR.md)。

## 目录

- `crates/qiyu-core/`：无 UI、无平台依赖的核心状态机与领域契约
- `crates/qiyu-platform/`：媒体、显示、无线设备、通知、电源与天气的平台能力协议
- `crates/qiyu-ui/`：动画、文字排版、主题、玻璃材质与岛体轮廓
- `crates/qiyu-features/`：剪贴板、专注、健康、置物架与待办领域模块
- `crates/qiyu-windows/`：Windows 显示器、电源、光标与 shell 适配器
- `src/`：迁移中的 Rust 组合根
- `crates/qiyu-macos/native/qiyu-media-helper.swift`：独立编译并按架构嵌入的 macOS Now Playing / Accessibility / CoreAudio 辅助程序
- `assets/`：图标、皮肤资源、字体回退和内置素材
- `archive/`：本地迁移归档，不参与构建且不提交到 Git
- `docs/`：工程设计与平台兼容记录
- `QIYU-ZERO-BASE-REFACTOR.md`：底层彻底重构的分阶段清单
- `QIYU-REWRITE-CHECKLIST.md`：功能迁移与回归清单
- `QIYU-V2-REBUILD-PLAN.md`：完全重写的 Qiyu Deck v2 方案

## 许可与来源

项目早期功能和部分 MIT 代码来源于 [岛仔 / xiaotang-daozai](https://github.com/Renly1994/xiaotang-daozai)，因此保留其 `LICENSE` 和 `THIRD_PARTY_NOTICES.txt`。当前工程正在迁移为独立分层架构，代码来源和许可证不会因品牌或目录调整而消失。

`fly-island` 为 GPL-3.0 项目，本项目只参考其交互思路，不复制其代码。

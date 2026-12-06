# 贾维斯项目协作约束

## 基座与归属

- 当前主工程是 Rust + eframe/egui，正在迁移到 `jarvis-core`、平台协议、平台适配器、UI 与功能模块分层。
- 目标架构和依赖方向以 `docs/ARCHITECTURE.md` 为准；底层迁移清单以 `JARVIS-ZERO-BASE-REFACTOR.md` 为准。
- 旧 Tauri、插件实验目录和旧插件文档已经从工作树移除；历史归档不参与构建。
- 保留 `LICENSE` 与 `THIRD_PARTY_NOTICES.txt`；不要删除上游第三方许可证。
- fly-island 是 GPL-3.0，只参考交互和功能思路，不复制其代码。

## 架构约束

- `jarvis-core` 不得依赖 egui、eframe、窗口系统或平台 API。
- 新领域规则先进入核心或 feature crate，不再继续堆进根 `app.rs` / `pages.rs`。
- UI 只消费快照和平台无关命令，不直接持有 Win32 / Objective-C 句柄。
- 旧模块迁移完成后删除，不长期保留双实现。

## 构建与验证

- macOS：`cargo check`、`cargo test`、`cargo run --bin jarvis`
- 修改窗口、字体、多屏或媒体适配器后，必须实际启动应用并检查窗口形态。
- 修改 Windows 相关代码后，至少做 `cargo check`，涉及安装器时再验证 PowerShell 打包。
- 不要声称 macOS 已支持 Windows 专属功能；平台能力必须按实际验证结果描述。

## 产品方向

- 默认是真实收起的小岛，悬停或点击后展开为大岛。
- 多显示器逻辑迁移前以现有 `display_layout` 行为为回归基线；迁移后由平台无关几何核心统一提供。
- 音乐信息必须来自真实系统/播放器接口，不能伪造歌曲、进度或播放状态。
- 不做 AI Agent 对话页、AI 额度页或插件市场；日常信息模块独立演进。
- v1 只作为稳定基线和兼容参考；v2 必须按 `JARVIS-V2-REBUILD-PLAN.md` 建立独立代码基线。
- 每个阶段性实现同步更新 `JARVIS-ZERO-BASE-REFACTOR.md` 和 `JARVIS-REWRITE-CHECKLIST.md`。

## 更新与发布

- 当前开源仓库：`https://github.com/Beldon1018/jarvis-desktop`。
- 当前没有独立自动更新通道，禁止查询或下载上游岛仔更新包。
- 发布前必须确认品牌、数据目录、可执行文件名和安装器不会覆盖其他项目。

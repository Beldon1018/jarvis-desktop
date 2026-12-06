# 参与开发

欢迎提交兼容性问题、Bug 修复、文档改进和平台适配。较大的功能请先开 Issue，说明使用场景、预期行为和平台范围。

当前仓库发布的是 v1 稳定基线。完全重写的 v2 方案见 [JARVIS-V2-REBUILD-PLAN.md](JARVIS-V2-REBUILD-PLAN.md)；v2 实现将以独立代码基线推进，不在 v1 的旧 UI 主文件上继续扩展。

## 本地开发

安装 Rust stable，以及目标平台所需的原生构建工具：

- macOS：Xcode Command Line Tools
- Windows：Visual Studio C++ Build Tools 与 Windows SDK

```bash
cargo build --locked --bin jarvis
cargo test --locked --lib
```

为开发实例指定独立数据目录，避免覆盖日常使用数据：

```powershell
$env:JARVIS_DATA_DIR = Join-Path $env:TEMP 'jarvis-development'
cargo run --locked --bin jarvis
```

常规测试使用合成数据。标注 `#[ignore]` 的真实账号、真实播放器或截图导出测试须按需显式运行；不要在公共 CI 中连接私人账号。

## 代码导航

| 目录／文件 | 内容 |
| --- | --- |
| `src/main.rs` | 组合根、生命周期和平台服务衔接 |
| `src/app.rs`、`src/pages.rs` | v1 主状态与界面 |
| `crates/jarvis-core/` | 平台无关核心 |
| `crates/jarvis-platform/` | 平台能力协议 |
| `crates/jarvis-ui/` | 动画、主题、文字和几何 |
| `crates/jarvis-features/` | 专注、健康、置物架、待办和剪贴板 |
| `crates/jarvis-macos/` | macOS 适配器 |
| `crates/jarvis-windows/` | Windows 适配器 |
| `vendor/` | 必要的上游补丁 |
| `installer/`、`scripts/` | 安装、卸载与打包 |

## 提交要求

- Bug 修复应附可复现测试
- 界面变更附不含私人信息的截图
- 不提交个人配置、授权码、Cookie、编译产物或真实账号数据
- 源码贡献按仓库 MIT 许可提交
- 第三方素材须同时提交来源与许可声明
- 不要修改或移除 vendored 依赖的原始版权声明

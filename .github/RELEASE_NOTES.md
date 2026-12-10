## 本次更新

- 版本推进到 **v0.1.3**，保留栖屿（Qiyu）品牌、三款内置吉祥物和 Windows 安装器品牌迁移逻辑。
- 继续保留 macOS Notification Center 微信、QQ、企业微信通知读取；未读图标会保持到点击消息或切换到对应应用。
- 保留 macOS 岛体 120% 高分辨率缩放、透明区域点击穿透修复，以及本地 HTTP 应用桥接清理。
- 本次为维护性版本发布，重点验证 GitHub Actions 的 macOS Universal DMG 与 Windows x64 安装包链路。

## 下载与升级

| 平台 | 文件 |
| --- | --- |
| Windows 10 / 11 x64 | `Qiyu-Setup-v0.1.3-x64.exe`（安装或升级） |
| Windows x64 便携版 | `Qiyu-v0.1.3-windows-x64.zip` |
| macOS · Intel / Apple Silicon | `Qiyu.dmg`（Universal） |

Windows 用户不用先卸载：如果原版正在运行，请从托盘退出它，再打开「栖屿」。macOS 更换应用包后，可能需要重新授权辅助功能或自动化。

附件 `SHA256SUMS.txt` 包含三个安装产物的 SHA-256。Windows 程序未做代码签名；macOS 应用为 ad-hoc 签名，未做 Apple 公证。

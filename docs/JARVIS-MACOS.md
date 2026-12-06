# 贾维斯 macOS 说明

## 运行形态

- 原生窗口固定为完整透明画布，避免悬停时调整 NSWindow 尺寸造成合成卡顿。
- 默认只绘制收起小岛；鼠标进入命中区后展开大岛。
- 透明留白根据全局光标动态开启点击穿透，不遮挡桌面操作。
- 多屏坐标来自 `NSScreen.screens`：第一块屏幕作为系统主屏，每块屏幕同时保存完整区域与 `visibleFrame` 工作区。
- 展开和换屏后，窗口重新定位到目标屏幕中心，避免透明画布与可见岛体错位。

## 音乐适配

| 播放器 | 获取方式 | 控制 |
| --- | --- | --- |
| Apple Music | MediaRemote / AppleScript | 系统媒体命令或 AppleScript |
| Spotify | MediaRemote / AppleScript | 系统媒体命令或 AppleScript |
| 汽水音乐 | MediaRemote，失败时 Accessibility + CoreAudio | 系统媒体键 |
| QQ 音乐 | MediaRemote，失败时 Accessibility + CoreAudio | 系统媒体键 |
| 网易云音乐 | MediaRemote，失败时 Accessibility + CoreAudio | 系统媒体键 |
| 酷狗音乐 | MediaRemote，失败时 Accessibility + CoreAudio | 系统媒体键 |
| 酷我音乐 | MediaRemote，失败时 Accessibility + CoreAudio | 系统媒体键 |

`crates/jarvis-macos/native/jarvis-media-helper.swift` 是独立编译并按架构嵌入的辅助程序。它不会上传歌曲或播放器信息。

## 系统性能

- CPU 总占用、逐逻辑处理器占用和当前频率。
- 物理内存已用/总量、空闲和可用内存。
- 网络实时下载/上传速率及累计收发量。
- 磁盘实时读写速率和本地分区容量。
- 展开性能页时统计 CPU、内存和磁盘读写排行。
- 数据来自 `sysinfo` 的本机系统接口，不上传。
- GPU 型号和总显存来自 `system_profiler SPDisplaysDataType`；GPU 占用、已用显存、温度和功耗优先读取 IORegistry `IOAccelerator.PerformanceStatistics`。
- 不同 Apple Silicon、Intel/AMD 机型暴露的 IORegistry 字段不同；没有对应字段时保持空白，不伪造数值。

## Bluetooth / AirPods

- 读取 `/usr/sbin/system_profiler SPBluetoothDataType -json`。
- 支持 AirPods 左耳、右耳和充电盒独立电量；系统未上报的部件显示为未知。
- AirPods 连接后可作为无线设备常驻显示，并可在无线设备详情中切换常驻。
- 默认每 10 秒刷新一次，使用独立后台线程，不阻塞界面。

## 权限

- 读取汽水音乐等播放器界面需要「辅助功能」权限。贾维斯只在岛上提示一次，不会从每 250ms 重启一次的媒体子进程触发系统弹窗；请手动前往「系统设置 → 隐私与安全性 → 辅助功能」添加贾维斯。
- 控制 Apple Music / Spotify 的 AppleScript 可能触发「自动化」权限。
- 权限被拒绝时，系统媒体可用的播放器仍可工作；Accessibility 回退会停止。

## 打包

```bash
./scripts/package-macos.sh
```

产物：

- `dist/Jarvis.app`
- `dist/Jarvis.dmg`
- `dist/SHA256SUMS-macos.txt`

脚本同时构建 x86_64 与 arm64，并用 `lipo` 合成 Universal 可执行文件。当前使用本地 ad-hoc 签名；正式分发前需要 Developer ID 签名和公证。

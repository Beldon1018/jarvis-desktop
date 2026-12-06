# 贾维斯目标架构

## 原则

贾维斯不再以单个巨型 crate 继续堆功能。目标是把“领域决策、平台能力、界面绘制、功能模块、启动组装”拆成明确边界，使 Windows、macOS 和录制器共享同一套业务规则，但不共享平台实现。

依赖方向固定为：

```text
features ───────┐
ui ─────────────┼──> core
platform ───────┘

adapters(macos/windows) ──> platform + core
app(composition root)  ──> features + ui + adapters
```

反向依赖禁止：

- `jarvis-core` 不得依赖 egui、eframe、窗口系统、网络、文件系统或平台 API。
- `jarvis-platform` 只定义能力协议和平台无关数据类型，不包含 macOS / Windows 实现。
- `jarvis-ui` 不得直接启动线程、调用媒体 App、读取注册表或调用 Objective-C / Win32。
- `features` 只能通过 `platform` 协议访问系统能力。
- 启动组装层负责创建适配器、注入上下文、转发命令，不承载领域规则。

## 目标 crate

| crate | 职责 | 当前状态 |
| --- | --- | --- |
| `jarvis-core` | 交互状态机、领域模型、媒体控制契约、导航与页面规则 | 已建立，正在迁移 |
| `jarvis-platform` | 媒体、显示、蓝牙、通知、电源、天气等能力 trait | 已建立；媒体控制已接入，显示/无线快照映射已实现 |
| `jarvis-ui` | egui 绘制、输入转换、动画、主题与文字排版 | 已建立；动画、RTL、主题字体、玻璃材质、轮廓和 OLED 位移已迁移 |
| `jarvis-features` | 剪贴板、专注、健康、置物架、待办等领域模块 | 已建立并接入首批模块 |
| `jarvis-macos` | NSWindow、Metal、MediaRemote、AX、系统蓝牙 | 已建立；显示器、媒体、原生窗口、电源、光标、单实例与 AirPods 电量已迁移 |
| `jarvis-windows` | Win32、DWM、SMTC、通知、蓝牙 | 已建立；显示器、电源、光标、shell、窗口裁剪、分层透明、合成模糊、轮廓、命中与指针唤醒已迁移 |
| `jarvis-desktop` | 组合根、命令行入口、打包 | 保留 |

## 迁移规则

1. 新业务逻辑先进入 `jarvis-core` 或对应 feature crate，不能再写进根 crate 的 `app.rs` / `pages.rs`。
2. 每次迁移必须先补纯逻辑测试，再接入 UI 与平台适配器。
3. 平台能力以 trait 暴露；UI 只接收快照，不持有 Win32 / Objective-C 句柄。
4. 旧模块迁移完成后立即移除，不保留两套并行实现。
5. 依赖许可证按实际来源保留；架构独立不等于删除上游版权和第三方声明。

## 当前里程碑

- 已将悬停展开/收起意图迁移到 `jarvis-core::interaction`，根 UI 只负责把决策映射到弹簧和绘制。
- 已将播放控制命令与媒体类型迁移到 `jarvis-core::media`，平台适配器共用同一契约。
- 已建立 `jarvis-platform`，定义媒体、显示、无线设备、通知、电源与天气协议；播放/暂停等控制已通过 `MediaController` 接入组合根。
- 已实现现有显示器与 AirPods 动态部件到平台快照的映射，下一步由 UI/feature 层改为只消费快照。
- macOS 媒体模块已迁入 `jarvis-macos::media`，根 `smtc.rs` 只保留跨来源合并、封面缓存与快照转换。
- NSWindow 透明配置和点击穿透已迁入 `jarvis-macos::window`；电源、光标、shell 与单实例锁也移入适配器。根 `main.rs` 不再直接依赖 objc2 或 core-graphics。
- `jarvis-windows` 已接管 Win32 显示器枚举、精确刷新率、电源、全局光标、打开文件和窗口裁剪/外框收敛算法；该 crate 已通过 Windows target 编译。
- `jarvis-ui` 已建立并接管弹簧/缓动、帧率无关插值、RTL 连写与换行、主题字体、玻璃材质、岛体轮廓和 OLED 位移；`PollClock` 已迁入 `jarvis-core::time`。
- 已切断库 crate、辅助二进制和内部配置构建中的 `daozai` 工程身份；旧数据目录环境变量仅作为一次性迁移兼容入口保留。
- `jarvis-features` 已接管剪贴板、专注、饮水、置物架和待办；所有数据目录由组合根显式注入。
- `jarvis-windows` 已接管窗口轮廓、合成模糊、分层显示、指针唤醒、命中表与 Win32 窗口样式兜底。
- `jarvis-macos::wireless` 已接管 `system_profiler` AirPods 解析；根蓝牙模块只做兼容类型和本地化转换。
- 产品导航与设置已移除 AI Agent / 额度入口；旧插件与 Tauri 实验目录已删除并归档。

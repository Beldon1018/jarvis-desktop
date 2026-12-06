# Jarvis Deck v2 完全重写方案

状态：方案冻结，作为 v2 独立代码基线
目标平台：macOS 13+、Windows 11
技术路线：Rust + `winit` + `wgpu` + `cosmic-text`
产品代号：**Jarvis Deck**

## 1. 为什么重写

v1 已经具备真实系统媒体、天气、日历、邮件、性能监控、AirPods、多屏定位和 Universal macOS 打包能力，但代码来源和界面骨架仍与上游岛仔高度同源。

实测结果：

- `src/` 中 186 个文件与上游同名
- 共同源文件加权行相似度约 96%
- 整体 Rust 代码语料相似度约 90%
- `paint.rs`、`bar_layout.rs`、`fluid.rs`、`skin_paint.rs` 基本仍为上游结构
- 新分层 crate 只覆盖约 5% 的总代码量

因此继续在 v1 上增加功能，只会得到“岛仔的深度分支”，无法形成独立产品。

v2 的目标不是换皮，而是重新定义：

- 产品形态
- 信息架构
- 视觉语言
- 交互模型
- 渲染层
- 状态与平台边界
- 数据存储和测试体系

## 2. 产品定义

> Jarvis Deck 是一个位于桌面边缘的快捷命令轨和可展开信息仪表舱。

收起态称为 **Jarvis Rail**，展开态称为 **Jarvis Deck**。

默认模块：

- 音乐
- 专注
- 今日任务
- 日历
- 系统遥测
- 无线设备
- 天气

明确不做：

- AI Agent 对话页面
- AI 额度页面
- 插件市场
- 远程主题脚本
- 旧插件运行时
- 旧页面导航体系
- 旧 Tauri 兼容层
- 为了“科技感”而展示的假数据、假波形和假雷达

## 3. 视觉规范

### 3.1 齐肩几何

所有水平停靠状态必须使用对称齐肩轮廓。

```text
     ╭────────────────────────╮
     │  ◆ JARVIS  音乐  09:41 │
     ╰────────────────────────╯
```

硬性约束：

- 左肩和右肩处于同一水平基线
- 左右圆角半径一致
- 左右肩角曲率一致
- 不允许左右外翻翼片
- 不允许单侧下沉
- 不允许因屏幕边缘定位产生不对称
- 顶部、底部、左侧、右侧停靠都保持镜像对称
- 任意 DPI 下左右轮廓误差不超过 `0.5` 物理像素

几何不变量：

```text
left_top_y == right_top_y
left_radius == right_radius
left_flare == right_flare
abs(left_inset - right_inset) <= 0.5 physical px
```

这部分必须由几何单元测试和截图回归共同锁定，不能只靠目测。

### 3.2 收起态

Jarvis Rail 建议尺寸：

```text
340 × 36 logical px
```

内容分区：

```text
[品牌/状态] [当前音乐或提醒] [时间] [电源/网络]
```

要求：

- 默认只显示收起轨
- 不自动展示完整面板
- 不缩成不可点击的小点
- 保持稳定的命中区域
- 透明留白不拦截桌面点击

### 3.3 展开态

Jarvis Deck 建议尺寸：

```text
720 × 440 logical px
```

结构：

```text
┌──────────────────────────────────────────────┐
│ 顶栏：时间 · 当前音乐 · 电源 · 网络          │
├──────┬────────────────────────┬──────────────┤
│ 模块 │ 当前模块主界面          │ 实时遥测      │
│ 导航 │ 音乐 / 专注 / 任务...   │ CPU GPU 内存  │
│      │                        │ 网络 无线设备 │
├──────┴────────────────────────┴──────────────┤
│ 快捷命令：Space 播放  Tab 切换  Esc 收起     │
└──────────────────────────────────────────────┘
```

关键差异：

- 不再整页替换
- 模块只切换中央内容
- 顶部状态栏保持一致
- 右侧遥测栏持续可见
- 交互更接近桌面控制台，而不是手机页面

### 3.4 视觉语言

基础方向：

- 石墨玻璃
- 奶油磨砂
- 仪器面板
- 清晰层级
- 少量真实数据图形
- 8pt 间距网格
- 不依赖科幻字体
- 无数据时不伪造动画

内置主题：

1. Graphite HUD
2. Paper Instrument
3. Nord Ice
4. Solar Amber

主题 Token：

```text
surface
surface_raised
rim
text_primary
text_secondary
accent
success
warning
danger
blur
shadow
motion
```

自定义主题只能修改 Token、字体和内置材质，不执行脚本。

## 4. 交互规范

### 4.1 展开与收起

- 指针进入收起轨 `180ms` 后展开
- 点击命令按钮立即展开
- 指针离开 `240ms` 后收起
- 编辑文本、拖动滑块、打开菜单时禁止自动收起
- `Esc` 强制收起
- 多显示器切换时保持当前模块和展开状态

### 4.2 模块切换

- `Tab` / `Shift+Tab` 循环模块
- 数字快捷键直接打开模块
- 滚轮只在模块导航区域切换模块
- 中央内容使用交叉淡入和轻微横向位移
- 右侧遥测不参与模块切换动画

### 4.3 快捷操作

默认快捷键：

| 快捷键 | 行为 |
| --- | --- |
| `Space` | 音乐模块中播放/暂停 |
| `←` / `→` | 音乐上一首/下一首 |
| `Tab` | 下一模块 |
| `Shift+Tab` | 上一模块 |
| `Esc` | 收起 Deck |
| `1..7` | 直接打开模块 |

快捷键必须可关闭，避免与输入法冲突。

## 5. 动画与性能

统一动画参数：

- 展开约 `220ms`
- 收起约 `180ms`
- 模块切换约 `160ms`
- 使用弹簧或单调缓动
- 动画完成立即停止重绘
- 静止状态 CPU 接近 0
- macOS 支持 ProMotion
- Windows 按显示器刷新率调度

验收：

- 悬停不出现首帧卡顿
- 展开不触发整窗 resize 闪烁
- 音乐播放时动画连续
- 静止状态不全速重绘
- 多屏切换不跳位
- 点击面板外部能正确穿透

## 6. 技术架构

### 6.1 技术栈

```text
Rust
winit
wgpu
cosmic-text
objc2
windows-rs
rusqlite
```

v2 不继续使用 `eframe App`、页面数组和巨型共享状态作为主架构。

### 6.2 Workspace

```text
jarvis-app          启动、生命周期、依赖组装
jarvis-core         纯状态、事件、命令和领域规则
jarvis-render       wgpu 场景、矩形、路径、文字、材质
jarvis-ui           布局、组件、动画和主题
jarvis-features     音乐、专注、任务、日历、天气、遥测、无线
jarvis-services     平台能力协议和快照
jarvis-macos        macOS 窗口、媒体、蓝牙、电源
jarvis-windows      Windows DWM、SMTC、蓝牙、托盘
jarvis-store        SQLite、设置、迁移
jarvis-testkit      几何、视觉、帧序列和平台模拟
```

### 6.3 依赖方向

```text
services  → Snapshot
features  → 消费 Snapshot，产生 Command
ui        → 只生成 ViewModel 和 Layout
render    → 只消费 DrawScene
app       → 注入具体平台服务
```

禁止：

- UI 直接调用 Win32 或 Objective-C
- Feature 直接读取全局设置
- 播放器模块直接绘制界面
- 平台适配器理解页面编号
- 单个代码文件长期超过约 `800` 行
- 通过一个全局 `App` 对象共享所有模块状态

## 7. 渲染层

v2 使用直接 GPU 渲染，不依赖页面级 WebView。

渲染模块负责：

- 透明窗口表面
- 圆角矩形和齐肩路径
- 描边、阴影、模糊底
- 文本布局与字形缓存
- 图标和图片纹理
- 裁剪和层级
- 动画帧提交
- DPI 和显示器刷新率适配

渲染层不负责：

- 读取音乐
- 读取设置
- 请求网络
- 判断模块开关
- 保存任务

## 8. 状态模型

统一事件：

```text
AppEvent
ServiceSnapshot
FeatureCommand
UiIntent
PlatformEffect
```

每个模块拥有独立状态：

```text
MusicState
FocusState
TaskState
CalendarState
WeatherState
TelemetryState
WirelessState
```

模块之间通过明确事件通信，不直接修改彼此字段。

## 9. 数据层

不再维护几十个零散文本文件。

- 设置：`settings.json`
- 缓存：`cache.db`
- 任务、日程、专注、剪贴板：SQLite
- 凭据：系统钥匙串
- 数据库结构带版本号和迁移
- 旧数据只允许显式导入一次

建议表：

```text
settings
tasks
task_occurrences
calendar_cache
focus_sessions
clipboard_items
weather_cache
wireless_history
```

## 10. 平台边界

### macOS

- `NSWindow` 非激活透明窗口
- 点击穿透
- `NSScreen` 多屏和工作区
- MediaRemote
- Accessibility 播放器适配
- CoreAudio 播放状态
- `system_profiler` 蓝牙与 AirPods
- IORegistry 性能数据
- 签名与 DMG 打包

### Windows

- `WS_EX_NOACTIVATE` / `WS_EX_TOOLWINDOW`
- DWM 透明合成
- Windows.UI.Composition 毛玻璃
- 分层窗口兼容路径
- 精确刷新率
- SMTC
- 蓝牙与 2.4G 接收器
- 托盘与安装器

平台适配器只输出快照和接收命令，不参与 UI 布局。

## 11. 测试体系

### 几何测试

- 左右肩角对称
- 四种停靠方向
- `1.0 / 1.25 / 1.5 / 2.0` DPI
- 多屏负坐标
- 收起和展开关键帧

### 视觉测试

- 四套主题截图
- 七个模块截图
- 空数据、正常数据、异常数据
- 浅色和深色设置页
- 动画首帧、中帧、末帧

### 交互测试

- 悬停展开与离开收起
- 点击穿透
- 键盘快捷键
- 模块切换
- 文本编辑不自动收起
- 多屏拖动

### 平台测试

- macOS Intel
- macOS Apple Silicon
- Windows 11 原生
- 多显示器
- 安装、卸载、升级
- 开机启动

## 12. 实施阶段

### M0：独立基线

- 创建 `jarvis-v2/` 或独立仓库
- 新建 Cargo Workspace
- 不复制 v1 的 UI 主文件
- 保留 MIT 与第三方声明
- 建立新品牌和数据目录

### M1：齐肩几何和视觉原型

- Jarvis Rail
- Jarvis Deck
- 四方向停靠
- 四套主题
- 多 DPI 对称测试
- 第一张视觉验收图

### M2：窗口和交互内核

- 透明窗口
- 点击穿透
- 悬停意图
- 动画调度
- 多显示器定位
- 键盘快捷键

### M3：基础 UI

- 顶栏
- 模块导航
- 中央内容区
- 右侧遥测栏
- 底部快捷命令
- 统一组件库

### M4：功能模块

- 音乐
- 专注
- 任务
- 日历
- 系统遥测
- 无线设备
- 天气

### M5：平台适配

- macOS 窗口、媒体、蓝牙、电源
- Windows DWM、SMTC、托盘、蓝牙
- 热插拔
- 安装和自动启动

### M6：发布

- 几何快照
- 视觉快照
- 帧率测试
- 多屏测试
- Universal macOS 包
- Windows release 和安装器
- 签名、公证和发布说明

## 13. 验收标准

v2 完成时必须满足：

- 不复用 v1 的旧 UI 主文件
- 不再存在 `app.rs + pages.rs + extras.rs` 单体结构
- 所有主题由语义 Token 驱动
- 所有 DPI 和停靠方向下左右肩角严格对称
- 默认显示 Jarvis Rail
- 展开为大尺寸 Jarvis Deck
- 动画连续且静止时停止重绘
- 音乐控制对接真实播放器
- 无线设备部件按系统数据动态显示
- macOS 和 Windows 共享领域模型
- 不包含 AI Agent、AI 额度页和插件市场
- 仓库和发布包中不存在上游更新源、进程名和图标
- macOS Universal 包通过签名和 DMG 校验
- Windows release、安装器和多屏在原生环境验证

## 14. 首个可验收里程碑

第一轮不接音乐、天气或系统监控。

第一轮只交付：

> 一个能运行、能展开、能收起、左右肩角完全齐平、带四套主题和三栏仪表舱的 Jarvis Deck UI 原型。

只有这个原型通过几何和视觉验收后，才开始接真实平台数据。

# 栖屿底层彻底重构清单

目标：把现有单 crate、上游模块混杂的结构迁移为可独立演进的桌面应用架构。每完成一项必须通过 `cargo check`、对应测试和必要的真实窗口验证。

## Phase 0：基线与安全

- [x] 重构前完整源码备份到临时归档
- [x] 记录重构前 `cargo check --bin qiyu` 基线
- [x] 明确 `core → platform → adapters → ui → composition root` 依赖方向
- [x] 新增 `docs/ARCHITECTURE.md`
- [ ] 建立重构前后行为对照用例集

## Phase 1：工程身份与构建边界

- [x] library crate 从 `daozai` 改为 `qiyu`
- [x] 包描述改为独立架构，不再自称“以岛仔为基座”
- [x] Codex 适配器二进制改为 `qiyu-codex-adapter`
- [x] 录制器二进制改为 `qiyu-record`
- [x] 内部构建环境变量与 cfg 从 `DAOZAI_*` 改为 `QIYU_*`
- [x] 数据目录保留旧环境变量作为一次性迁移兼容入口
- [x] 源码与测试中的库引用全部切换到 `qiyu::`
- [x] Windows 安装器和更新测试中的旧可执行文件名全部清理
- [x] 清理剩余面向开发者的上游旧命令、旧调试变量和历史文档链接

## Phase 2：纯核心层

- [x] 建立无 egui / 无平台的 `qiyu-core`
- [x] 迁移悬停意图、展开、离开延迟状态机并补单元测试
- [x] 迁移媒体类型与播放控制命令契约
- [x] 迁移内置页面 ID、顺序和快捷标识到核心
- [x] 迁移插件页面排序与导航策略（`qiyu-core::navigation::ordered_pages`）
- [ ] 迁移设置 schema、迁移规则和默认值
- [ ] 迁移岛体几何、停靠与命中区域计算
- [ ] 迁移音乐元数据、播放状态和来源身份模型

## Phase 3：平台协议层

- [x] 建立 `qiyu-platform`
- [x] 定义 `MediaProvider` / `MediaController` 协议
- [x] 媒体控制命令通过 `MediaController` 接入外壳
- [x] 定义 `DisplayProvider` 协议
- [x] 现有显示器快照可映射为 `DisplayInfo`
- [x] 定义 `BluetoothProvider` 协议
- [x] AirPods / 蓝牙设备动态部件可映射为无线设备快照
- [x] 定义 `NotificationProvider` 协议
- [x] 通知事件扩展为跨平台应用身份、正文授权、去重与点击目标
- [x] 根应用接入统一 `NotificationHub` 与 loopback 本地桥接
- [x] macOS 接入 Accessibility 未读探测并保留 Windows 通知中心/任务栏路径
- [x] 定义 `PowerProvider` / `WeatherProvider` 协议
- [ ] UI 改为只消费快照与平台无关命令（协议已就绪，正在迁移）

## Phase 4：平台适配器

- [x] 建立 `qiyu-macos`
- [x] 迁移 macOS `NSScreen` 多显示器枚举到平台适配器
- [x] 迁移 NSWindow 透明配置与动态点击穿透
- [x] 迁移 macOS 电源、全局光标、打开文件和单实例锁
- [x] 迁移 macOS MediaRemote、Accessibility、CoreAudio 音乐链路
- [x] 接入 macOS CPU、逐核、内存、网络、磁盘和程序排行采样
- [x] 接入 macOS GPU 型号、占用、显存、温度和功耗（IORegistry best-effort）
- [x] 将 Swift 媒体辅助程序移入 `qiyu-macos` 并按其构建脚本嵌入
- [x] 迁移 macOS AirPods / `system_profiler` 电量链路到 `qiyu-macos::wireless`
- [x] 建立 `qiyu-windows`
- [x] 迁移 Windows 显示器枚举与精确刷新率
- [x] 迁移 Windows 电源、全局光标和打开文件
- [x] 迁移窗口裁剪与外框收敛算法到 `qiyu-windows::window_bounds`
- [ ] 迁移 Win32 窗口、DWM、托盘和通知
- [ ] 迁移 Windows SMTC、播放器适配器和音量控制
- [ ] 在原生 Windows 上运行 release、安装器和真实多屏回归
- [ ] 删除根 crate 中按 `cfg(windows)` / `cfg(macos)` 混杂的平台实现

## Phase 5：UI 与功能模块

- [x] 建立 `qiyu-ui`
- [x] 迁移动画、缓动与帧率无关插值
- [x] `qiyu-ui::mascot::Avatar` 提供稳定配置键、插画注册点与眼位，常驻岛和外观选择器共用原生绘制；时钟布局与测量统一使用实际时钟字体
- [x] `qiyu-ui::mascot` 统一吉祥物槽宽、静止眼位、驻足探头、带方向滞回的歪头时序与视线；宿主用同一变换绘制、反算光标，猫与封面共用歌词排版坐标，完整横幅的猫槽对准当帧绘制边缘，不额外驱帧
- [x] 迁移 RTL 连写、镜像和换行
- [x] 迁移主题、字体、品牌图标和玻璃材质计算
- [x] 迁移岛体轮廓、圆角肩部、羽化与停靠几何
- [x] 迁移 OLED 像素位移策略
- [x] 将 `PollClock` 迁入 `qiyu-core::time`
- [ ] 迁移剩余绘制与岛体外壳（主题、字体、玻璃材质和轮廓已完成）
- [x] 建立 `qiyu-features`
- [ ] 按功能拆分音乐、专注、健康、置物架、待办、邮箱、日程、天气、性能、无线设备
- [x] 从产品导航与设置中移除 AI Agent / 额度页面，并删除旧插件文档入口
- [x] 设置页建立平台能力层，按实际支持情况隐藏 Windows 专属捕获、通知读取、聊天适配、Direct3D、自动避让和诊断入口
- [x] 邮件、日历与天气凭据统一接入 Windows Credential Manager / macOS Keychain
- [x] macOS 设置窗口改用 NSScreen 工作区与逻辑点坐标恢复
- [x] 删除 `legacy-tauri/`（源码归档到 `archive/legacy-tauri-source-20261206.tgz`）
- [x] 删除 `spike/` 与 `docs/plugins/`（源码归档到 `archive/spike-source-20261206.tgz`）

## Phase 6：交付

- [x] macOS Universal `.app` / `.dmg` 重新打包并实机回归
- [ ] Windows release、安装器和更新通道重新验证
- [x] 清理旧 crate 名称、旧进程名和上游自动更新地址；`DAOZAI_DATA_DIR` 仅保留为一次性迁移兼容
- [x] 保留 MIT 许可证、上游归属和第三方声明
- [x] 完成架构文档、开发者文档和用户迁移说明

- [ ] 删除仍由 `sdk-js` / `sdk-wasm` 条件编译保留的旧插件和 AI 额度源码
- [ ] 迁移 Windows SMTC、托盘、通知与播放器适配器
- [ ] 在原生 Windows 上运行 release、安装器和真实多屏回归

## 验证记录

- 2026-12-06：`cargo check --bin qiyu` 通过
- 2026-12-06：`cargo test --lib --no-run` 通过
- 2026-12-06：`cargo test --lib`，1224 passed，83 ignored（其余测试已迁入 qiyu-core / qiyu-ui / qiyu-windows / qiyu-macos）
- 2026-12-06：`cargo test --tests --no-run` 通过
- 2026-12-06：`cargo test -p qiyu-core`，11 passed
- 2026-12-06：隔离数据目录启动开发版，实测收起小岛→悬停展开→移开收起
- 2026-12-06：页面可见性、设置分页映射和导航回绕定向回归通过
- 2026-12-06：`qiyu-platform` 3 passed
- 2026-12-06：平台媒体桥接 1 passed
- 2026-12-06：媒体、显示器和动态 AirPods 平台快照定向测试 4 passed
- 2026-12-06：`qiyu-macos` 5 passed，2 ignored
- 2026-12-06：显示布局 21 passed
- 2026-12-06：隔离数据目录启动开发版，确认新 `qiyu-macos` 显示器适配器可完成窗口定位与悬停展开
- 2026-12-06：实机读取汽水音乐歌名、歌手、封面、歌词和进度；岛内播放/暂停控制生效，helper 状态与界面图标一致
- 2026-12-06：macOS 性能页实测显示 CPU 22%、GPU 0%、GPU 温度 54°C、显存 1.0/8.0 GB、内存 60%、逐核点阵、磁盘和网络速率，以及 CPU/内存程序排行
- 2026-12-06：新 `qiyu-macos::window` 完成透明无阴影窗口、固定画布和动态点击穿透实机验证
- 2026-12-06：同一数据目录启动第二实例会立即退出，第一实例继续运行，macOS 单实例锁验证通过
- 2026-12-06：`qiyu-ui` 36 passed
- 2026-12-06：`qiyu-core` 15 passed
- 2026-12-06：`qiyu-core` 15 passed
- 2026-12-06：`qiyu-windows` 7 passed
- 2026-12-06：`qiyu-windows --target x86_64-pc-windows-msvc` 编译通过
- 2026-12-06：完整根应用 Windows 交叉检查受 macOS 主机缺少 MSVC C 头文件阻塞，需在原生 Windows 环境完成
- 2026-12-06：Universal 产物包含 `x86_64 arm64`，`codesign --verify --deep --strict` 通过
- 2026-12-06：`hdiutil verify` 通过；DMG SHA-256 `ce0f5460ae44b52e3d74fcfb06c6fbc8a72723474c541aff321718179a37ce76`
- 2026-12-06：`qiyu-windows::window_region` 接管轮廓键/区域，`composition` 迁入适配器 crate
- 2026-12-06：`qiyu-windows::pointer`、`hit_map`、`window_shell` 接管指针唤醒、命中和 Win32 样式兜底
- 2026-12-06：`qiyu-features::focus/health/shelf/tasks` 迁入并接入根应用
- 2026-12-06：`qiyu-macos::wireless` 接管 AirPods 左右耳/充电盒电量解析
- 2026-12-06：旧 Tauri、插件实验目录与旧插件文档已移除并归档；README/隐私/使用说明同步到栖屿
- 2026-12-06：根库 `1196 passed, 0 failed, 83 ignored`；`qiyu-core` 16、`qiyu-ui` 41、`qiyu-features` 13、`qiyu-macos` 6（另 2 ignored）、`qiyu-windows` 7
- 2026-12-06：Windows 适配器 `--target x86_64-pc-windows-msvc --tests` 交叉检查通过（未链接/未实机运行）
- 2026-12-06：重新打包 Universal `Qiyu.app` / `Qiyu.dmg`，`codesign --verify --deep --strict` 与 `hdiutil verify` 通过；SHA-256 `e7fd9613161c07567cfb37c182801e149b67a30978325c7ccdc2e4a7c70f8be6`
- 2026-12-06：发布包使用隔离数据目录启动成功，未覆盖用户正在运行的 `/Applications/Qiyu.app`
- 2026-12-07：平台能力与设置窗口定向测试通过；`cargo check --bin qiyu` 通过
- 2026-12-07：根库 `cargo test --lib` 通过，`1236 passed, 0 failed, 89 ignored`
- 2026-12-07：消息提醒统一协议完成；`qiyu-macos` 通知测试通过，根库 `1244 passed, 0 failed, 89 ignored`
- 2026-12-08：修复 macOS 开启微信通知后启动崩溃；移除窗口/AX 猜测，改为读取 macOS 通知中心中微信、QQ、企业微信的真实通知对象，使用真实配置隔离运行无崩溃
- 2026-12-07：隔离数据目录启动 `qiyu --settings` 运行 10 秒，Metal 后端初始化正常且无错误输出

### 2026-12-09 · 栖屿品牌迁移

- [x] 公共界面、平台身份、Rust crate、二进制、安装和打包统一为「栖屿 / Qiyu」。
- [x] 配置升级先识别再复制；账号按原槽位兼容读取，旧资料和第三方许可证不删。自定义安装目录、桌面入口及自启动偏好可延续。
- [x] Windows 安装、升级和卸载通过 Unicode 接口校验快捷方式目标；非中文系统无需切换代码页，不认领同名的其他入口。
- [ ] 使用新 bundle ID 的 macOS 辅助功能和自动化授权仍须在 macOS 上验收。

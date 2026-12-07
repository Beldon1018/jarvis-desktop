# 贾维斯消息提醒统一协议

## 目标

Windows、macOS 和聊天应用桥接器使用同一套提醒事件、过滤、去重和岛上 UI。
平台适配器只负责发现事件和打开应用，不再各自维护一份通知页。

## 数据流

```text
Windows 通知中心 ─┐
macOS AX 未读探测 ─┼→ NotificationEvent → NotificationHub → AlertSource / 岛上通知
本地桥接 HTTP ────┘
```

`NotificationHub` 统一完成：

- 应用开关和提醒总开关
- 正文预览策略
- 重复事件去重（6 秒同身份窗口）
- 字段长度、控制字符和点击目标清理
- 点击动作：打开应用 / 打开会话

## 事件字段

定义在 `crates/jarvis-platform/src/notification.rs`：

```json
{
  "source_id": "local.bridge",
  "app_id": "QQ",
  "app_name": "QQ",
  "kind": "Chat",
  "title": "张三",
  "body": "下午三点开会",
  "received_at_ms": 1765000000000,
  "process_id": null,
  "target": null,
  "badge": "Unread",
  "dedupe_key": "qq:message:42",
  "open_app_on_click": true,
  "open_conversation_on_click": false,
  "preview_available": true
}
```

`preview_available=false` 时即便设置了显示正文，也会显示“收到新通知 · 内容已隐藏”。

## 本地 HTTP 接入

用户打开“本地应用桥接”后：

- 只绑定 `127.0.0.1`，动态端口
- 每次启动生成一次性随机令牌
- 接口：`POST /notification`
- 请求头：`Authorization: Bearer <token>`
- 请求体上限：32 KiB
- 端口、令牌和 endpoint 写入本机数据目录的 `notification-bridge.json`
- 当前进程同时提供 `JARVIS_NOTIFICATION_PORT` /
  `JARVIS_NOTIFICATION_TOKEN` 环境变量

桥接器示例：

```bash
curl -fsS \
  -H "Authorization: Bearer $JARVIS_NOTIFICATION_TOKEN" \
  -H "Content-Type: application/json" \
  --data '{
    "app_id": "QQ",
    "app_name": "QQ",
    "title": "张三",
    "body": "下午三点开会",
    "preview": true,
    "dedupe_key": "qq:42:1"
  }' \
  "http://127.0.0.1:$JARVIS_NOTIFICATION_PORT/notification"
```

当前 HTTP 输入使用 JSON 字段 `preview` 表示是否有正文；内部协议字段名为
`preview_available`。

## macOS 第一阶段

macOS 没有公开的个人聊天消息读取 API。当前只实现：

- 微信 / QQ / 企业微信 / 飞书 / 钉钉运行状态识别
- Accessibility 未读标签变化检测
- 只提示“有新消息”，不读取正文
- 点击“查看”打开对应应用（不承诺跳到具体会话）

需要“辅助功能”权限。不会逐句扫描聊天正文，也不会把窗口标题当作消息内容。

## Windows 第一阶段

- 保留 Windows 通知中心读取
- 保留任务栏闪动适配
- 后续逐步把任务栏/Toast 事件转换成同一 `NotificationEvent`
- 不再把 Windows 通知中心作为所有平台的唯一入口

## 后续适配器

每个聊天适配器实现同样的入口：

1. 官方 Webhook / 事件订阅
2. 本地桥接协议
3. `NotificationEvent` → `NotificationHub`
4. 设置页显示真实状态和权限要求

不在 UI 层直接调用具体聊天软件，也不在平台层复制通知过滤逻辑。

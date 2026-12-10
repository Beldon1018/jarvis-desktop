# 通过 GitHub 自动发布桌面安装包

仓库包含 `.github/workflows/release.yml`。发布流程会在 GitHub 托管的 Windows 和 macOS runner 上构建，并把安装包上传到 GitHub Release。

## 自动触发

1. 用版本脚本同时更新 `Cargo.toml` 和 Windows 资源版本：

```bash
python3 scripts/bump-version.py 0.1.3
```

2. 同步更新 `CHANGELOG.md` 与 `.github/RELEASE_NOTES.md` 中本次变化和下载文件名。

3. 提交并推送代码
4. 主分支 CI 通过后，创建与版本一致的标签并推送：

```bash
git tag v0.1.3
git push origin main
git push origin v0.1.3
```

标签必须以 `v` 开头，并且和 `Cargo.toml` 的版本完全一致。工作流会构建：

- `Qiyu.dmg`
- `Qiyu-Setup-v0.1.3-x64.exe`
- `Qiyu-v0.1.3-windows-x64.zip`
- macOS、Windows 和合并后的 SHA-256 文件

## 手动触发

打开：

`Actions → Release Desktop Builds → Run workflow`

输入：

- `tag`：已有版本标签，或从当前提交创建的新标签，例如 `v0.1.3`
- `draft`：是否创建草稿 Release

工作流会先校验标签和 `Cargo.toml` 版本是否一致，然后并行构建两个平台。

## 平台构建

### macOS

- 安装 `x86_64-apple-darwin` 与 `aarch64-apple-darwin`
- 构建 Universal 二进制
- 使用 `lipo` 合并
- 创建 `.app` 和 `.dmg`
- 执行 `codesign --verify --deep --strict`
- 执行 `hdiutil verify`

当前使用 ad-hoc 签名。正式分发需要增加 Developer ID 签名和 notarization。

### Windows

- 使用 `windows-latest` 和 MSVC toolchain
- 构建 `qiyu.exe` 与 `qiyu-codex-adapter.exe`
- 构建内置电量组件
- 使用 NSIS 生成安装器
- 生成便携 ZIP
- 计算 SHA-256

当前 Windows 程序未做代码签名，SmartScreen 可能显示未知发布者提示。

## 需要的 GitHub 权限

工作流使用仓库自动提供的 `GITHUB_TOKEN`，并声明：

```yaml
permissions:
  contents: write
```

不需要把个人 Token 写入仓库。

## 发布前检查

- 标签和版本一致
- CI 在主分支通过
- macOS DMG 校验通过
- Windows EXE 和 ZIP 都已生成
- Release 附件包含三份 SHA-256 文件
- 如果使用 Developer ID 或 Windows 代码签名，证书只通过 GitHub Secrets 注入，不提交到仓库

## 已验证记录

2026-12-06 的手动发布测试使用更名前的产物名称；这是历史记录，不代表新品牌已发布或已通过 macOS 实机验证：

- macOS Universal DMG 构建、签名检查和 DMG 校验通过
- Windows EXE、NSIS 安装器和便携 ZIP 构建成功
- 两类产物上传到 GitHub Release
- 合并 SHA-256 文件下载并通过 `shasum -a 256 -c` 校验

测试运行：<https://github.com/Beldon1018/jarvis-desktop/actions/runs/47669367830>

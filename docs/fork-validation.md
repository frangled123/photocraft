# Iride 0.24.9 验证范围

基线 `b1374ccc7884558bdcfc13949bb8a108fcf19617`，上游 `7713187ab9b781bbea5d4547bf290c36f0c7a7ad`。完整构建输入见 [release-inputs.json](../packaging/fork/release-inputs.json)。

- 对照上次正式版清单检查 29 个图稿的原始 Git 对象。核对原生图标、旧系统 ICNS、共享标志和 DMG 资源引用。
- 使用 `packaging/fork/audit-i18n.py` 检查简繁界面字面量。动态文本、平台原生控件和其他语言不在该扫描的覆盖范围内。
- 原生构建、签名、挂载和安装副本检查、CLI 版本、上传附件回读结果以正式发布说明中链接的 GitHub Actions 运行为准。未进行 Apple 公证或实体 Mac 外观检查。

## 手动升级

1. 下载 `iride-0.24.9-macos-aarch64.dmg` 和 `SHA256SUMS.txt`，在下载目录运行 `shasum -a 256 iride-0.24.9-macos-aarch64.dmg`，核对同名文件的摘要。
2. 保存文档并退出 Iride。打开 DMG，将 Iride.app 拖入“应用程序”，确认替换旧版，再推出磁盘映像。
3. 从“应用程序”启动，打开“关于”核对 0.24.9。本版本采用 ad-hoc 签名，未经 Apple 公证。若系统拦截，请先确认下载来源和摘要，再按 macOS“系统设置 → 隐私与安全性”中的提示选择“仍要打开”。

旧版安装器会核验上游 Apple Team ID，无法用它自动替换此独立签名包。更新检查和源代码均指向 [本分支](https://github.com/frangled123/photocraft/tree/macos-arm64)。保留原有文档格式和 `photocraft-cli` 命令。

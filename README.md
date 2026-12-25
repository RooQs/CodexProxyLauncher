<p align="center"><img src="docs/icon.png" width="112" alt="CodexProxyLauncher"></p>

# CodexProxyLauncher

在 macOS 菜单栏切换 Codex Desktop 和 Codex CLI 的上游代理。支持 HTTP、HTTPS 和 SOCKS5，无需更改系统代理。独立社区项目，与 OpenAI 无隶属关系。

**[下载最新版 DMG · Apple Silicon](https://github.com/RooQs/CodexProxyLauncher/releases/latest/download/CodexProxyLauncher-arm64.dmg)** · [全部版本](https://github.com/RooQs/CodexProxyLauncher/releases) · [构建记录](https://github.com/RooQs/CodexProxyLauncher/actions/workflows/dmg.yml)

## 安装

1. 使用 Apple Silicon Mac，目标系统为 macOS 13 或更新版本。需要另行安装 Codex 桌面端或 CLI。
2. 打开下载的 DMG，把 CodexProxyLauncher 拖到 Applications 文件夹。如果正在升级，请先在菜单栏退出旧版。
3. 从「应用程序」中打开 CodexProxyLauncher。此版本使用临时签名，未经 Apple 公证。如果系统阻止打开，请先核实来源和校验值，确认信任后参考 [Apple 的单个应用打开说明](https://support.apple.com/guide/mac-help/open-a-mac-app-from-an-unknown-developer-mh40616/mac)。
4. 点击菜单栏的纸飞机，进入「管理代理」添加节点。选好节点后点击「启动 Codex Desktop」，或按下文配置 CLI。

可选校验步骤：从同一版本下载 [SHA-256 文件](https://github.com/RooQs/CodexProxyLauncher/releases/latest/download/CodexProxyLauncher-arm64.dmg.sha256)，将两个文件放在同一目录，在该目录运行：

```sh
shasum -a 256 -c CodexProxyLauncher-arm64.dmg.sha256
```

## 使用

- 在「选择代理」中切换节点，或进入「管理代理」添加、复制、编辑、删除节点。节点较多时菜单提供搜索。名称需唯一。
- 代理协议可选 HTTP、HTTPS、SOCKS5。HTTPS 表示与上游代理之间也使用 TLS。HTTP 代理使用 Basic 认证，SOCKS5 支持用户名和密码。HTTP 和普通 SOCKS5 本身不加密认证信息，请使用可信网络或 HTTPS 代理。
- 账号和地址保存在本机配置中，密码单独保存在 macOS 钥匙串。编辑同一账号和地址时留空密码会保留旧密码。更改地址或账号时需重新输入。清空两栏取消认证。
- 从「启动 Codex Desktop」打开桌面端。已运行的实例需先保存工作并按 ⌘Q 退出。直接打开原版应用不会注入本工具的环境变量。
- 在「客户端」中检查安装的版本，悬停查看路径。默认优先检测 Homebrew 和其他独立 CLI，最后检测桌面内置 CLI。未经识别的可执行文件须在菜单确认。手动选择后可通过「恢复自动选择」重置。
- 「客户端 → 复制 codex-proxy 路径」可取得 IDE 使用的路径。IDE 自定义可执行文件只填以下路径，无需附加参数。

```text
/Applications/CodexProxyLauncher.app/Contents/MacOS/codex-proxy
```

包装程序会自动唤起管理器，并将参数、输入输出和退出状态交给选定的 CLI。可以直接在终端执行上述路径，也可通过「客户端 → 安装 codexp 到 ~/.local/bin」创建软链接，需要该目录已在 PATH 中。原始 codex 命令不变。

## 连接与诊断

- 绿色表示通过选定的代理成功建立到 api.openai.com 与 chatgpt.com 的 TLS 连接。显示的毫秒数是两次检测耗时之和，不是单次网络延迟。橙色表示检测中，红色表示异常，灰色表示直连、未配置或未检测。检测不会携带 OpenAI API 密钥，不验证登录、额度或模型响应。
- 默认每 60 秒检测当前节点一次，单站超时 10 秒。可在偏好设置调整或关闭。所有节点只在点击「检测全部代理」后一起检测。诊断日志只记录运行事件和检测结果，位于 ~/Library/Application Support/CodexProxyLauncher/events.log。
- 本地服务默认在 127.0.0.1:17890 接受 HTTP CONNECT，供 HTTPS 和 WSS 隧道使用。它不处理普通明文 HTTP 转发，不解密客户端的 TLS 流量。本机其他能访问该端口的程序也可使用转发服务。请勿将此端口设置为自己的上游。
- 默认切换节点仅影响新连接。启用「切换时断开旧连接」可能中断正在生成的响应。上游故障不会自动回退到直连。手动取消勾选「启用代理」会让新连接通过本地服务直连。
- 更改监听端口后重启已接入的客户端。退出管理器会断开已有隧道，已启动的客户端不会自动恢复系统网络配置。重新运行 codex-proxy 会自动启动管理器。
- 登录自启默认关闭，可在偏好设置中打开。macOS 可能要求在系统设置中批准。这个版本使用本机临时签名，未做 Apple 公证。

## 从源码构建

在 macOS 上安装 Xcode Command Line Tools 和 Rust 稳定版（1.89 或更高），然后在仓库根目录执行以下命令。

```sh
bash source/build.sh         # 单元测试并生成 build/CodexProxyLauncher.app
bash scripts/package.sh      # 重新构建，打包并挂载校验 DMG，输出到 dist/
```

可选的 `LOCAL_TESTS=1 bash source/build.sh` 还会启动本机模拟代理，并在钥匙串中创建、读取和删除临时测试项。测试不需要真实代理凭据。

## 发布

推送到 main、提交拉取请求或在 Actions 页面手动运行 **macOS DMG** 会生成可下载的构建产物。发布新版本时，先更新根目录的 `VERSION` 并提交，再推送对应的版本标签。

```sh
git push origin main
tag="v$(cat VERSION)"
git tag "$tag"
git push origin "$tag"
```

标签必须与 VERSION 匹配。工作流检查 DMG 完整性、应用签名、架构、版本号和 Applications 快捷方式。验证通过后，发布任务才会将 DMG 和 SHA-256 文件上传到 GitHub Releases。

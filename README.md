<p align="center"><img src="docs/icon.png" width="112" alt="CodexProxyLauncher"></p>

# CodexProxyLauncher

在 macOS 菜单栏切换 Codex Desktop 和 Codex CLI 的上游代理。支持 HTTP、HTTPS 和 SOCKS5，无需更改系统代理。独立社区项目，与 OpenAI 无隶属关系。

**[下载最新版 DMG · Apple Silicon](https://github.com/RooQs/CodexProxyLauncher/releases/latest/download/CodexProxyLauncher-arm64.dmg)** · [全部版本](https://github.com/RooQs/CodexProxyLauncher/releases) · [构建记录](https://github.com/RooQs/CodexProxyLauncher/actions/workflows/dmg.yml)

## 安装

1. 使用 Apple Silicon Mac，目标系统为 macOS 13 或更新版本。需要另行安装 Codex 桌面端或 CLI。
2. 打开下载的 DMG，把 CodexProxyLauncher 拖到 Applications 文件夹。如果正在升级，请先在菜单栏退出旧版。
3. 从「应用程序」中打开 CodexProxyLauncher。如果 macOS 提示「Apple 无法验证」，请按下方步骤处理。
4. 点击菜单栏的纸飞机，进入「管理代理」添加节点。选好节点后点击「启动 Codex Desktop」，或按下文配置 CLI。

### 首次打开时提示「Apple 无法验证」

v1.0.0 使用临时签名，未经 Apple 公证。从 GitHub 下载后，macOS 可能会显示以下提示。

<img src="docs/macos-first-open.png" width="360" alt="macOS 提示未打开 CodexProxyLauncher，Apple 无法验证应用，窗口底部有完成和移到纸篓两个按钮">

1. 在上图中点击 **「完成」**，保留已安装的应用。
2. 确认 DMG 来自[本项目的 Releases 页面](https://github.com/RooQs/CodexProxyLauncher/releases)，并按下方说明核对 SHA-256。
3. 如果你信任该应用，打开 **「系统设置」→「隐私与安全性」**，向下滚动到「安全性」，找到 CodexProxyLauncher，点击 **「仍要打开」**。
4. 按系统提示验证身份，并在确认窗口中点击 **「打开」**。macOS 会记住这次授权，以后通常可以直接打开这个版本。

如果找不到「仍要打开」，请从「应用程序」再次尝试打开 CodexProxyLauncher，然后返回「隐私与安全性」查看。

> [!IMPORTANT]
> 以上步骤只适用于图中的「Apple 无法验证」提示，无需关闭系统安全保护。如果校验失败，或系统明确提示应用会损坏电脑，请停止安装。详见 [Apple 官方说明](https://support.apple.com/zh-cn/102445)。

### 校验安装包

从同一版本的发布页下载 DMG 和对应的 `.sha256` 文件，放在同一目录。以[最新版校验文件](https://github.com/RooQs/CodexProxyLauncher/releases/latest/download/CodexProxyLauncher-arm64.dmg.sha256)为例，在该目录运行以下命令。

```sh
shasum -a 256 -c CodexProxyLauncher-arm64.dmg.sha256
```

看到 `CodexProxyLauncher-arm64.dmg: OK` 表示文件与发布的校验值一致。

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

## 代理绕过规则（NO_PROXY）

点击菜单栏图标，打开「偏好设置 → 代理绕过规则…」。规则对所有节点共用，默认只添加 `localhost,127.0.0.1,::1`。点击「恢复默认」后保存即可还原。

- 可选私有网段包括 `10.0.0.0/8`、`172.16.0.0/12`、`192.168.0.0/16` 和 `fc00::/7`。
- 继承环境变量默认关闭。开启后，管理器和 CLI 包装程序分别合并各自启动环境中的 `NO_PROXY` 和 `no_proxy`。从 Finder、终端和 IDE 启动时，继承的值可能不同。要让各入口使用同一份规则，建议直接在窗口中填写。
- 自定义规则可每行一条，也可用逗号分隔。只写主机或网段，省略协议和路径。单独的 `*` 会让所有目标直连。

| 示例 | 通过本地转发服务时的直连范围 |
| --- | --- |
| `git.example.com` | 仅该主机 |
| `*.example.com` | 所有子域名，不含根域名 |
| `.example.org` | 根域名和所有子域名 |
| `git.example.net:8443`、`[2001:db8::1]:443` | 仅指定端口 |
| `192.0.2.0/24` | 请求目标直接写为该网段内的 IP，域名不会预先解析 |

保存后，本地转发服务对新连接立即应用规则，已有连接保持不变。客户端也会在启动时收到环境变量，桌面端还会收到 Chromium 绕过列表。不同客户端对域名后缀、端口和网段的支持可能不同。删除或修改规则后，重启桌面端或新建 CLI / IDE 会话可刷新客户端配置。节点检测始终测试上游代理。

设置保存在 `~/Library/Application Support/CodexProxyLauncher/bypass.conf`，不会修改系统代理或直接启动的原始 codex 命令。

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

## 持续集成与发布

| 操作 | 自动执行 | 是否发布 |
| --- | --- | --- |
| 只修改 README、截图或文档 | 跳过构建 | 否 |
| 向 main 推送或提交 PR，修改源码、构建脚本、工作流或 VERSION | [CI](https://github.com/RooQs/CodexProxyLauncher/actions/workflows/ci.yml) 执行测试和编译，同一分支过期的 CI 自动取消 | 否 |
| 手动运行 [macOS DMG](https://github.com/RooQs/CodexProxyLauncher/actions/workflows/dmg.yml)，留空 `publish_tag` | 构建并校验 Apple Silicon DMG，保留产物 14 天 | 否 |
| 推送与 VERSION 一致的版本标签 | 构建、挂载、检查签名和架构，生成 SHA-256 校验文件 | 是 |

默认使用 Intel 构建机执行原生测试，发布时交叉编译两个 arm64 可执行文件。手动构建可通过 `runner` 切换为 `macos-26` 原生 ARM 构建机或另一台 Intel 构建机。构建机架构不会改变下载包的目标架构。

### 发布新版本

先更新根目录的 `VERSION`（例如 `1.0.1`），提交修改，确认 CI 通过后再推送版本标签。

```sh
git push origin main
tag="v$(cat VERSION)"
git tag "$tag"
git push origin "$tag"
```

### 发布失败时

- 构建机长时间未分配时，可以取消排队的发布任务，在 **macOS DMG → Run workflow** 中选择其他构建机。只想试打包时保留分支 main 并留空 `publish_tag`。
- 要恢复发布，请在 **Use workflow from** 中选中对应的版本标签，在 `publish_tag` 填入同一个标签。只适用于含新版工作流的标签。选择分支时不能发布。
- 工作流会先创建草稿，两份文件上传完成后才公开。重试可补齐草稿。已公开的完整版本会跳过，已公开但缺文件的版本会停止并提示检查。不要移动已经发布的标签。

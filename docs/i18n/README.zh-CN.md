<p align="center">
  <a href="../../README.md">🇺🇸 English</a> |
  <strong>🇨🇳 简体中文</strong> |
  <a href="README.zh-TW.md">🇹🇼 繁體中文</a> |
  <a href="README.ja.md">🇯🇵 日本語</a> |
  <a href="README.ko.md">🇰🇷 한국어</a> |
  <a href="README.es.md">🇪🇸 Español</a> |
  <a href="README.fr.md">🇫🇷 Français</a> |
  <a href="README.de.md">🇩🇪 Deutsch</a> |
  <a href="README.pt-BR.md">🇧🇷 Português (Brasil)</a> |
  <a href="README.ru.md">🇷🇺 Русский</a>
</p>

<p align="center">
  <img src="../../assets/img/spotty_tui.png" alt="Spotty TUI" width="760">
</p>

<p align="center">
  <strong>你的音乐，你的终端。</strong><br>
  使用 Rust 和 Ratatui 构建的 Linux 终端音乐伴侣。
</p>

<p align="center">
  <a href="https://github.com/wintercraxker/SpottyTUI/releases/latest">
    <img src="https://img.shields.io/github/v/release/wintercraxker/SpottyTUI?style=for-the-badge&amp;label=Release&amp;color=16A34A" alt="最新版本">
  </a>
  <img src="https://img.shields.io/badge/Rust-stable-15803D?style=for-the-badge&amp;logo=rust&amp;logoColor=white" alt="稳定版 Rust">
  <img src="https://img.shields.io/badge/Platform-Linux-166534?style=for-the-badge&amp;logo=linux&amp;logoColor=white" alt="Linux">
  <a href="../../LICENSE">
    <img src="https://img.shields.io/badge/License-MIT-16A34A?style=for-the-badge" alt="MIT 许可证">
  </a>
  <a href="https://github.com/wintercraxker/SpottyTUI">
    <img src="https://img.shields.io/github/stars/wintercraxker/SpottyTUI?style=for-the-badge&amp;color=15803D" alt="GitHub 星标">
  </a>
</p>

<p align="center">
  <a href="https://github.com/wintercraxker/SpottyTUI/releases/latest">下载</a> ·
  <a href="#%E5%AE%89%E8%A3%85">安装</a> ·
  <a href="#%E5%BF%AB%E9%80%9F%E5%85%A5%E9%97%A8">快速入门</a> ·
  <a href="#%E6%92%AD%E6%94%BE%E5%99%A8%E8%A7%86%E5%9B%BE">播放器视图</a> ·
  <a href="#%E6%96%87%E6%A1%A3">文档</a>
</p>

## 〢 🌿 概览

Spotty TUI 将 Spotify 和其他支持 **MPRIS** 的播放器带到 Linux 终端。桌面播放器在后台运行时，你可以用键盘查看正在播放的曲目、控制播放和切换播放器。

<p align="center">
  <img src="../../assets/screenshots/current/demo.gif" alt="启动角色立绘与显示实际播放状态的启动器" width="760">
</p>

## 〢 ✨ 功能

- 六种播放器视图、当前曲目封面和可选的 CAVA 音频可视化工具。
- 支持同步歌词或纯文本歌词，提供本地缓存和 LRC 编辑器。
- 命令面板、本地收听统计面板和可选的更新检查。

[启动器](../../assets/screenshots/current/home.png) ·
[命令面板](../../assets/screenshots/current/command-palette.png) ·
[音频可视化](../../assets/screenshots/current/visualizer.png) ·
[歌词](../../assets/screenshots/current/lyrics.png) ·
[收听统计面板](../../assets/screenshots/current/history.png)

<a name="安装"></a>

## 〢 📦 安装

### 预编译二进制文件

从 [GitHub 发布页](https://github.com/wintercraxker/SpottyTUI/releases/latest)下载最新的 Linux x86_64 压缩包、安装程序或 Arch Linux 软件包。

| 发行版 | 安装方式 |
| --- | --- |
| Linux x86_64 | 用户级安装程序 |
| Linux x86_64 | 预编译二进制压缩包 |
| Arch Linux | 原生 `.pkg.tar.zst` 软件包 |
| 已安装 Rust 的 Linux | Cargo |

### Linux 安装程序

下载并检查最新版本中的 `install.sh`，然后运行：

```sh
sh install.sh --version v0.15.0
```

安装程序会在替换文件前验证 SHA-256 校验和，并保留现有设置和收听历史。

### 预编译压缩包

将 Linux 压缩包及其校验和文件下载到同一目录：

```sh
sha256sum -c spotty-tui-linux-x86_64.tar.gz.sha256
tar -xzf spotty-tui-linux-x86_64.tar.gz
./spotty-tui-linux-x86_64/spotty --version
```

### Arch Linux

从发布附件中下载 Arch Linux 软件包：

```sh
sudo pacman -U ./spotty-tui-0.15.0-1-x86_64.pkg.tar.zst
```

### 使用 Cargo 安装

直接从带标签的发布版本安装：

```sh
cargo install --locked --git https://github.com/wintercraxker/SpottyTUI --tag v0.15.0
```

### 从源代码安装

在 Linux 下，使用稳定版 Rust 和 Cargo，在仓库根目录运行：

```sh
cargo install --locked --path .
spotty --version
```

Cargo 会同时安装 `spotty` 和 `spotty-tui`。

### 配置 shell

如果 Bash 或 Zsh 找不到 `spotty`，请将相应的 bin 目录添加到 PATH。

使用发布版安装程序时：

```sh
export PATH="$HOME/.local/bin:$PATH"
```

使用 Cargo 时：

```sh
export PATH="$HOME/.cargo/bin:$PATH"
```

如需配置 Fish、永久设置 shell、自定义 Cargo 安装根目录或了解其他安装选项，请参阅[安装指南](../../docs/installation.md)。

<a name="快速入门"></a>

## 〢 🎧 快速入门

1. 在 Spotify 或其他支持 MPRIS 的桌面播放器中播放一首曲目。
2. 运行 `spotty` 并选择 **Start Player**。按 **Esc** 跳过启动画面。
3. 按 **Space** 播放或暂停，按 **/** 打开命令面板，按 **F1** 查看帮助。

直接打开播放器：

```sh
spotty --player
```

检查是否有新版本：

```sh
spotty update --check
```

[媒体播放器](../../assets/screenshots/current/players.png) ·
[上下文帮助](../../assets/screenshots/current/context-help.png) ·
[PNG 启动画面](../../assets/screenshots/current/startup.png) ·
[Braille](../../assets/screenshots/current/startup-braille.png) ·
[ASCII](../../assets/screenshots/current/startup-ascii.png) ·
[极简模式](../../assets/screenshots/current/startup-minimal.png)

<a name="播放器视图"></a>

## 〢 🎵 播放器视图

| Classic | Mini | Focus |
| --- | --- | --- |
| [![Classic](../../assets/screenshots/current/view-1.png)](../../assets/screenshots/current/view-1.png) | [![Mini](../../assets/screenshots/current/view-2.png)](../../assets/screenshots/current/view-2.png) | [![Focus](../../assets/screenshots/current/view-3.png)](../../assets/screenshots/current/view-3.png) |
| 封面和完整的播放控件 | 占用更少的垂直空间 | 封面和曲目详情 |

| Zen | Spectrum | Compact Bar |
| --- | --- | --- |
| [![Zen](../../assets/screenshots/current/view-4.png)](../../assets/screenshots/current/view-4.png) | [![Spectrum](../../assets/screenshots/current/view-5.png)](../../assets/screenshots/current/view-5.png) | [![Compact Bar](../../assets/screenshots/current/view-6.png)](../../assets/screenshots/current/view-6.png) |
| 极简播放界面 | CAVA 提供的实际音频频段 | 适合高度有限或浮动的窗口 |

## 〢 🎨 个性化

在 **Theme Studio** 中调整颜色，在 **Layout Studio** 中重排播放器布局，并通过 **Keybinding Studio** 分享快捷键。Settings 集中管理播放、封面和集成选项。

[主题编辑器](../../assets/screenshots/current/themes.png) ·
[布局编辑器](../../assets/screenshots/current/layout.png) ·
[快捷键编辑器](../../assets/screenshots/current/keys.png) ·
[设置](../../assets/screenshots/current/settings.png)

## 〢 🔗 集成

- [Last.fm](../../docs/lastfm.md) 支持 Now Playing、收听记录提交（scrobbling）和可启用的持久化队列。
- [Discord Rich Presence](../../docs/discord.md) 使用你的公开应用 ID，将曲目详情共享给 Discord 桌面客户端。

## 〢 ⚡ 性能

在隔离的 MPRIS 会话中，以 Classic 视图播放 30 分钟时，两个版本平均占用**单个 CPU 核心的 0.03%**。采样所得的平均 RSS 从 0.13.0 的 **14.09 MiB** 上升到 0.14.0 的 **14.36 MiB**。两个版本暂停时均未绘制任何帧。

| 指标 | v0.13.0 | v0.14.0 |
| --- | ---: | ---: |
| 平均 CPU 占用率 | 0.03% | 0.03% |
| 平均 RSS | 14.09 MiB | 14.36 MiB |
| 峰值 RSS | 14.12 MiB | 14.39 MiB |
| 直接启动 Classic | 5.52 ms | 5.38 ms |
| 暂停期间的额外帧数 | 0 | 0 |
| Classic 中的辅助进程数 | 0 | 0 |

[完整报告与原始数据](../../benchmarks/README.md)

<a name="文档"></a>

## 〢 📚 文档

| 指南 | 说明 |
| --- | --- |
| [安装](../../docs/installation.md) | 安装方式和 shell 配置 |
| [配置](../../docs/configuration.md) | 应用设置与配置 |
| [个性化](../../docs/customization.md) | 主题、布局和外观 |
| [键盘快捷键](../../docs/keybindings.md) | 导航和播放控制 |
| [歌词](../../docs/lyrics.md) | 同步歌词与 LRC 编辑 |
| [Last.fm](../../docs/lastfm.md) | 身份验证与收听记录提交 |
| [Discord](../../docs/discord.md) | Rich Presence 配置 |
| [故障排查](../../docs/troubleshooting.md) | 常见问题与解决方法 |
| [性能](../../docs/performance.md) | 基准测试方法 |
| [开发](../../docs/development.md) | 构建与开发 Spotty TUI |

运行 `spotty doctor --sanitized` 生成报告，检查后可在 issue 中分享。

## 〢 🤝 参与贡献

欢迎提交贡献、报告错误或提出功能建议。

[贡献指南](../../CONTRIBUTING.md) ·
[行为准则](../../CODE_OF_CONDUCT.md) ·
[安全问题报告](../../SECURITY.md) ·
[更新日志](../../CHANGELOG.md)

## 〢 📜 许可证

Spotty 的代码采用 [MIT 许可证](../../LICENSE)发布。横幅和启动插画中的角色是 Cygames 作品 *Umamusume: Pretty Derby* 中的 Agnes Tachyon。请参阅[同人创作指南](https://umamusume.jp/derivativework_guidelines/)。

本项目使用 Ratatui、Crossterm、MPRIS、LRCLIB 和 CAVA。

演示中播放的是 Kevin MacLeod 创作的 *Night on the Docks - Sax*
([Incompetech](https://incompetech.com/music/royalty-free/index.html?isrc=USUAN1100137),
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)).

重新分发前，请分别确认插画和专辑封面的使用权限。

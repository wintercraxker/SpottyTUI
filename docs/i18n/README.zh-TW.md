<p align="center">
  <a href="../../README.md">🇺🇸 English</a> |
  <a href="README.zh-CN.md">🇨🇳 简体中文</a> |
  <strong>🇹🇼 繁體中文</strong> |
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
  <strong>你的音樂，你的終端機。</strong><br>
  以 Rust 和 Ratatui 打造的 Linux 終端機音樂夥伴。
</p>

<p align="center">
  <a href="https://github.com/wintercraxker/SpottyTUI/releases/latest">
    <img src="https://img.shields.io/github/v/release/wintercraxker/SpottyTUI?style=for-the-badge&amp;label=Release&amp;color=16A34A" alt="最新版本">
  </a>
  <img src="https://img.shields.io/badge/Rust-stable-15803D?style=for-the-badge&amp;logo=rust&amp;logoColor=white" alt="穩定版 Rust">
  <img src="https://img.shields.io/badge/Platform-Linux-166534?style=for-the-badge&amp;logo=linux&amp;logoColor=white" alt="Linux">
  <a href="../../LICENSE">
    <img src="https://img.shields.io/badge/License-MIT-16A34A?style=for-the-badge" alt="MIT 授權條款">
  </a>
  <a href="https://github.com/wintercraxker/SpottyTUI">
    <img src="https://img.shields.io/github/stars/wintercraxker/SpottyTUI?style=for-the-badge&amp;color=15803D" alt="GitHub 星號">
  </a>
</p>

<p align="center">
  <a href="https://github.com/wintercraxker/SpottyTUI/releases/latest">下載</a> ·
  <a href="#%E5%AE%89%E8%A3%9D">安裝</a> ·
  <a href="#%E5%BF%AB%E9%80%9F%E5%85%A5%E9%96%80">快速入門</a> ·
  <a href="#%E6%92%AD%E6%94%BE%E5%99%A8%E6%AA%A2%E8%A6%96">播放器檢視</a> ·
  <a href="#%E6%96%87%E4%BB%B6">文件</a>
</p>

## 〢 🌿 總覽

Spotty TUI 讓你在 Linux 終端機使用 Spotify 和其他支援 **MPRIS** 的播放器。桌面播放器在背景執行時，你可以用鍵盤查看目前播放的曲目、控制播放及切換播放器。

<p align="center">
  <img src="../../assets/screenshots/current/demo.gif" alt="啟動角色立繪與顯示實際播放狀態的啟動器" width="760">
</p>

## 〢 ✨ 功能

- 六種播放器檢視、目前播放曲目的封面，以及選用的 CAVA 音訊視覺化工具。
- 支援同步歌詞或純文字歌詞，提供本機快取和 LRC 編輯器。
- 指令面板、本機收聽統計儀表板，以及選用的更新檢查。

[啟動器](../../assets/screenshots/current/home.png) ·
[指令面板](../../assets/screenshots/current/command-palette.png) ·
[音訊視覺化](../../assets/screenshots/current/visualizer.png) ·
[歌詞](../../assets/screenshots/current/lyrics.png) ·
[收聽統計儀表板](../../assets/screenshots/current/history.png)

<a name="安裝"></a>

## 〢 📦 安裝

### 預先編譯的執行檔

從 [GitHub 發行頁面](https://github.com/wintercraxker/SpottyTUI/releases/latest)下載最新的 Linux x86_64 壓縮檔、安裝程式或 Arch Linux 套件。

| 發行版 | 安裝方式 |
| --- | --- |
| Linux x86_64 | 使用者層級的安裝程式 |
| Linux x86_64 | 預先編譯的執行檔壓縮檔 |
| Arch Linux | 原生 `.pkg.tar.zst` 套件 |
| 已安裝 Rust 的 Linux | Cargo |

### Linux 安裝程式

下載並檢查最新發行版本中的 `install.sh`，接著執行：

```sh
sh install.sh --version v0.14.0
```

安裝程式會在取代檔案前驗證 SHA-256 校驗值，並保留現有設定及收聽記錄。

### 預先編譯的壓縮檔

將 Linux 壓縮檔及其校驗值檔案下載到同一個目錄：

```sh
sha256sum -c spotty-tui-linux-x86_64.tar.gz.sha256
tar -xzf spotty-tui-linux-x86_64.tar.gz
./spotty-tui-linux-x86_64/spotty --version
```

### Arch Linux

從發行版本的附件下載 Arch Linux 套件：

```sh
sudo pacman -U ./spotty-tui-0.14.0-1-x86_64.pkg.tar.zst
```

### 使用 Cargo 安裝

直接從帶有標籤的發行版本安裝：

```sh
cargo install --locked --git https://github.com/wintercraxker/SpottyTUI --tag v0.14.0
```

### 從原始碼安裝

在 Linux 使用穩定版 Rust 和 Cargo，並從儲存庫根目錄執行：

```sh
cargo install --locked --path .
spotty --version
```

Cargo 會同時安裝 `spotty` 和 `spotty-tui`。

### 設定 shell

如果 Bash 或 Zsh 找不到 `spotty`，請將相應的 bin 目錄加入 PATH。

使用發行版安裝程式時：

```sh
export PATH="$HOME/.local/bin:$PATH"
```

使用 Cargo 時：

```sh
export PATH="$HOME/.cargo/bin:$PATH"
```

如需設定 Fish、永久設定 shell、自訂 Cargo 安裝根目錄，或查看其他安裝選項，請參閱[安裝指南](../../docs/installation.md)。

<a name="快速入門"></a>

## 〢 🎧 快速入門

1. 在 Spotify 或其他支援 MPRIS 的桌面播放器播放一首曲目。
2. 執行 `spotty` 並選擇 **Start Player**。按 **Esc** 可略過啟動畫面。
3. 按 **Space** 播放或暫停，按 **/** 開啟指令面板，按 **F1** 查看說明。

直接開啟播放器：

```sh
spotty --player
```

檢查是否有新版本：

```sh
spotty update --check
```

[媒體播放器](../../assets/screenshots/current/players.png) ·
[情境說明](../../assets/screenshots/current/context-help.png) ·
[PNG 啟動畫面](../../assets/screenshots/current/startup.png) ·
[Braille](../../assets/screenshots/current/startup-braille.png) ·
[ASCII](../../assets/screenshots/current/startup-ascii.png) ·
[極簡模式](../../assets/screenshots/current/startup-minimal.png)

<a name="播放器檢視"></a>

## 〢 🎵 播放器檢視

| Classic | Mini | Focus |
| --- | --- | --- |
| [![Classic](../../assets/screenshots/current/view-1.png)](../../assets/screenshots/current/view-1.png) | [![Mini](../../assets/screenshots/current/view-2.png)](../../assets/screenshots/current/view-2.png) | [![Focus](../../assets/screenshots/current/view-3.png)](../../assets/screenshots/current/view-3.png) |
| 封面和完整播放控制項 | 佔用較少垂直空間 | 封面和曲目詳細資訊 |

| Zen | Spectrum | Compact Bar |
| --- | --- | --- |
| [![Zen](../../assets/screenshots/current/view-4.png)](../../assets/screenshots/current/view-4.png) | [![Spectrum](../../assets/screenshots/current/view-5.png)](../../assets/screenshots/current/view-5.png) | [![Compact Bar](../../assets/screenshots/current/view-6.png)](../../assets/screenshots/current/view-6.png) |
| 極簡播放介面 | CAVA 提供的實際音訊頻帶 | 適合高度有限或浮動的視窗 |

## 〢 🎨 自訂

在 **Theme Studio** 調整色彩，在 **Layout Studio** 重新配置播放器，並透過 **Keybinding Studio** 分享快速鍵。Settings 集中管理播放、封面及整合選項。

[主題編輯器](../../assets/screenshots/current/themes.png) ·
[版面配置編輯器](../../assets/screenshots/current/layout.png) ·
[快速鍵編輯器](../../assets/screenshots/current/keys.png) ·
[設定](../../assets/screenshots/current/settings.png)

## 〢 🔗 整合

- [Last.fm](../../docs/lastfm.md) 支援 Now Playing、收聽記錄回報（scrobbling），以及可啟用的持久佇列。
- [Discord Rich Presence](../../docs/discord.md) 使用公開的應用程式 ID，將曲目詳細資訊分享到 Discord 桌面用戶端。

## 〢 ⚡ 效能

在隔離的 MPRIS 工作階段中，以 Classic 檢視播放 30 分鐘時，兩個版本平均使用**單一 CPU 核心的 0.03%**。採樣所得的平均 RSS 從 0.13.0 的 **14.09 MiB** 升至 0.14.0 的 **14.36 MiB**。兩個版本暫停時皆未繪製任何畫格。

| 指標 | v0.13.0 | v0.14.0 |
| --- | ---: | ---: |
| 平均 CPU 使用率 | 0.03% | 0.03% |
| 平均 RSS | 14.09 MiB | 14.36 MiB |
| RSS 峰值 | 14.12 MiB | 14.39 MiB |
| 直接啟動 Classic | 5.52 ms | 5.38 ms |
| 暫停期間的額外畫格數 | 0 | 0 |
| Classic 中的輔助程序數 | 0 | 0 |

[完整報告與原始資料](../../benchmarks/README.md)

<a name="文件"></a>

## 〢 📚 文件

| 指南 | 說明 |
| --- | --- |
| [安裝](../../docs/installation.md) | 安裝方式與 shell 設定 |
| [設定](../../docs/configuration.md) | 應用程式選項與設定 |
| [自訂](../../docs/customization.md) | 主題、版面配置與外觀 |
| [鍵盤快速鍵](../../docs/keybindings.md) | 導覽與播放控制 |
| [歌詞](../../docs/lyrics.md) | 同步歌詞與 LRC 編輯 |
| [Last.fm](../../docs/lastfm.md) | 身分驗證與收聽記錄回報 |
| [Discord](../../docs/discord.md) | Rich Presence 設定 |
| [疑難排解](../../docs/troubleshooting.md) | 常見問題與解決方式 |
| [效能](../../docs/performance.md) | 基準測試方法 |
| [開發](../../docs/development.md) | 建置與開發 Spotty TUI |

執行 `spotty doctor --sanitized` 產生報告，檢閱後即可分享到 issue。

## 〢 🤝 參與貢獻

歡迎貢獻、回報錯誤或提出功能建議。

[貢獻指南](../../CONTRIBUTING.md) ·
[行為準則](../../CODE_OF_CONDUCT.md) ·
[安全性問題回報](../../SECURITY.md) ·
[變更記錄](../../CHANGELOG.md)

## 〢 📜 授權條款

Spotty 的程式碼依 [MIT 授權條款](../../LICENSE)發行。橫幅和啟動插畫描繪的是 Cygames 作品 *Umamusume: Pretty Derby* 中的 Agnes Tachyon。請參閱[二次創作指南](https://umamusume.jp/derivativework_guidelines/)。

本專案使用 Ratatui、Crossterm、MPRIS、LRCLIB 和 CAVA。

示範中播放的是 Kevin MacLeod 創作的 *Night on the Docks - Sax*
([Incompetech](https://incompetech.com/music/royalty-free/index.html?isrc=USUAN1100137),
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)).

重新散布前，請分別確認插畫和專輯封面的使用權限。

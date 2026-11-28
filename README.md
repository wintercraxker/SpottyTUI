<p align="center">
  <strong>🇺🇸 English</strong> |
  <a href="docs/i18n/README.zh-CN.md">🇨🇳 简体中文</a> |
  <a href="docs/i18n/README.zh-TW.md">🇹🇼 繁體中文</a> |
  <a href="docs/i18n/README.ja.md">🇯🇵 日本語</a> |
  <a href="docs/i18n/README.ko.md">🇰🇷 한국어</a> |
  <a href="docs/i18n/README.es.md">🇪🇸 Español</a> |
  <a href="docs/i18n/README.fr.md">🇫🇷 Français</a> |
  <a href="docs/i18n/README.de.md">🇩🇪 Deutsch</a> |
  <a href="docs/i18n/README.pt-BR.md">🇧🇷 Português (Brasil)</a> |
  <a href="docs/i18n/README.ru.md">🇷🇺 Русский</a>
</p>

<p align="center">
  <img src="assets/img/spotty_tui.png" alt="Spotty TUI" width="760">
</p>

<p align="center">
  <strong>Your music, your terminal.</strong><br>
  A Linux terminal music companion built with Rust and Ratatui.
</p>

<p align="center">
  <a href="https://github.com/wintercraxker/SpottyTUI/releases/latest">
    <img src="https://img.shields.io/github/v/release/wintercraxker/SpottyTUI?style=for-the-badge&amp;label=Release&amp;color=16A34A" alt="Latest release">
  </a>
  <img src="https://img.shields.io/badge/Rust-stable-15803D?style=for-the-badge&amp;logo=rust&amp;logoColor=white" alt="Rust stable">
  <img src="https://img.shields.io/badge/Platform-Linux-166534?style=for-the-badge&amp;logo=linux&amp;logoColor=white" alt="Linux">
  <a href="LICENSE">
    <img src="https://img.shields.io/badge/License-MIT-16A34A?style=for-the-badge" alt="MIT license">
  </a>
  <a href="https://github.com/wintercraxker/SpottyTUI">
    <img src="https://img.shields.io/github/stars/wintercraxker/SpottyTUI?style=for-the-badge&amp;color=15803D" alt="GitHub stars">
  </a>
</p>

<p align="center">
  <a href="https://github.com/wintercraxker/SpottyTUI/releases/latest">Download</a> ·
  <a href="#installation">Install</a> ·
  <a href="#quick-start">Quick Start</a> ·
  <a href="#player-views">Player Views</a> ·
  <a href="#documentation">Documentation</a>
</p>

## 〢 🌿 Overview

Spotty TUI brings Spotify and other **MPRIS** players into your Linux
terminal. See what’s playing, control playback and switch players from
the keyboard while your desktop player runs in the background.

<p align="center">
  <img src="assets/screenshots/current/demo.gif" alt="Startup portraits and launcher showing real playback" width="760">
</p>

## 〢 ✨ Features

- Six player views, live cover art and an optional CAVA visualizer.
- Synced or plain lyrics with a local cache and LRC editor.
- Command palette, local listening dashboard and optional update checks.

[Launcher](assets/screenshots/current/home.png) ·
[Command palette](assets/screenshots/current/command-palette.png) ·
[Visualizer](assets/screenshots/current/visualizer.png) ·
[Lyrics](assets/screenshots/current/lyrics.png) ·
[Listening dashboard](assets/screenshots/current/history.png)

<a name="installation"></a>

## 〢 📦 Installation

### Prebuilt binaries

Download the latest Linux x86_64 archive, installer or Arch Linux
package from [GitHub Releases](https://github.com/wintercraxker/SpottyTUI/releases/latest).

| Distribution | Installation method |
| --- | --- |
| Linux x86_64 | User-space installer |
| Linux x86_64 | Prebuilt binary archive |
| Arch Linux | Native `.pkg.tar.zst` package |
| Linux with Rust | Cargo |

### Linux installer

Download and inspect `install.sh` from the latest release, then run:

```sh
sh install.sh --version v0.14.0
```

The installer verifies SHA-256 checksums before replacing files and
preserves your existing settings and listening history.

### Prebuilt archive

Download the Linux archive and its checksum into the same directory:

```sh
sha256sum -c spotty-tui-linux-x86_64.tar.gz.sha256
tar -xzf spotty-tui-linux-x86_64.tar.gz
./spotty-tui-linux-x86_64/spotty --version
```

### Arch Linux

Download the Arch Linux package from the release assets:

```sh
sudo pacman -U ./spotty-tui-0.14.0-1-x86_64.pkg.tar.zst
```

### Install with Cargo

Install directly from the tagged release:

```sh
cargo install --locked --git https://github.com/wintercraxker/SpottyTUI --tag v0.14.0
```

### Install from source

From the repository root on Linux, with stable Rust and Cargo:

```sh
cargo install --locked --path .
spotty --version
```

Cargo installs both `spotty` and `spotty-tui`.

### Shell setup

If Bash or Zsh cannot find `spotty`, add the appropriate bin directory.

For the release installer:

```sh
export PATH="$HOME/.local/bin:$PATH"
```

For Cargo:

```sh
export PATH="$HOME/.cargo/bin:$PATH"
```

For Fish, permanent shell setup, custom Cargo roots or additional
installation options, see the [installation guide](docs/installation.md).

<a name="quick-start"></a>

## 〢 🎧 Quick Start

1. Play a track in Spotify or another desktop MPRIS player.
2. Run `spotty` and choose **Start Player**. Press **Esc** to skip startup.
3. Use **Space** to play or pause, **/** for commands and **F1** for help.

Launch directly into the player:

```sh
spotty --player
```

Check for a new release:

```sh
spotty update --check
```

[Media Players](assets/screenshots/current/players.png) ·
[Context help](assets/screenshots/current/context-help.png) ·
[PNG startup](assets/screenshots/current/startup.png) ·
[Braille](assets/screenshots/current/startup-braille.png) ·
[ASCII](assets/screenshots/current/startup-ascii.png) ·
[Minimal](assets/screenshots/current/startup-minimal.png)

<a name="player-views"></a>

## 〢 🎵 Player Views

| Classic | Mini | Focus |
| --- | --- | --- |
| [![Classic](assets/screenshots/current/view-1.png)](assets/screenshots/current/view-1.png) | [![Mini](assets/screenshots/current/view-2.png)](assets/screenshots/current/view-2.png) | [![Focus](assets/screenshots/current/view-3.png)](assets/screenshots/current/view-3.png) |
| Artwork and full controls | A smaller vertical footprint | Artwork and track detail |

| Zen | Spectrum | Compact Bar |
| --- | --- | --- |
| [![Zen](assets/screenshots/current/view-4.png)](assets/screenshots/current/view-4.png) | [![Spectrum](assets/screenshots/current/view-5.png)](assets/screenshots/current/view-5.png) | [![Compact Bar](assets/screenshots/current/view-6.png)](assets/screenshots/current/view-6.png) |
| Minimal playback | Real audio bands from CAVA | For short or floating windows |

## 〢 🎨 Customization

Tune colors in **Theme Studio**, rearrange the player in **Layout Studio**
and share shortcuts from **Keybinding Studio**. Settings groups playback,
artwork and integration options.

[Theme Studio](assets/screenshots/current/themes.png) ·
[Layout Studio](assets/screenshots/current/layout.png) ·
[Keybinding Studio](assets/screenshots/current/keys.png) ·
[Settings](assets/screenshots/current/settings.png)

## 〢 🔗 Integrations

- [Last.fm](docs/lastfm.md) supports Now Playing, scrobbling and a persistent queue when enabled.
- [Discord Rich Presence](docs/discord.md) shares track details with the desktop client using your public application ID.

## 〢 ⚡ Performance

Across 30 minutes of Classic playback in an isolated MPRIS session, both
versions averaged **0.03% of one CPU core**. Average sampled RSS rose
from **14.09 MiB** in 0.13.0 to **14.36 MiB** in 0.14.0. Both versions
drew zero frames while paused.

| Metric | v0.13.0 | v0.14.0 |
| --- | ---: | ---: |
| Average CPU | 0.03% | 0.03% |
| Average RSS | 14.09 MiB | 14.36 MiB |
| Peak RSS | 14.12 MiB | 14.39 MiB |
| Direct Classic startup | 5.52 ms | 5.38 ms |
| Additional frames while paused | 0 | 0 |
| Auxiliary processes in Classic | 0 | 0 |

[Full report and raw data](benchmarks/README.md)

<a name="documentation"></a>

## 〢 📚 Documentation

| Guide | Description |
| --- | --- |
| [Installation](docs/installation.md) | Installation methods and shell setup |
| [Configuration](docs/configuration.md) | Application settings and configuration |
| [Customization](docs/customization.md) | Themes, layouts and appearance |
| [Keyboard Shortcuts](docs/keybindings.md) | Navigation and playback controls |
| [Lyrics](docs/lyrics.md) | Synced lyrics and LRC editing |
| [Last.fm](docs/lastfm.md) | Authentication and scrobbling |
| [Discord](docs/discord.md) | Rich Presence configuration |
| [Troubleshooting](docs/troubleshooting.md) | Common issues and solutions |
| [Performance](docs/performance.md) | Benchmark methodology |
| [Development](docs/development.md) | Building and developing Spotty TUI |

Run `spotty doctor --sanitized` for a report you can review and share in an issue.

## 〢 🤝 Contributing

Contributions, bug reports and feature suggestions are welcome.

[Contribution guide](CONTRIBUTING.md) ·
[Code of conduct](CODE_OF_CONDUCT.md) ·
[Security reporting](SECURITY.md) ·
[Changelog](CHANGELOG.md)

## 〢 📜 License

Spotty's code is released under the [MIT License](LICENSE). The banner and
startup artwork depict Agnes Tachyon from *Umamusume: Pretty Derby* by
Cygames. See the [fan work guidelines](https://umamusume.jp/derivativework_guidelines/).

The project uses Ratatui, Crossterm, MPRIS, LRCLIB and CAVA.

The demo plays *Night on the Docks - Sax* by Kevin MacLeod
([Incompetech](https://incompetech.com/music/royalty-free/index.html?isrc=USUAN1100137),
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)).

Check the illustration and album artwork permissions separately before redistribution.

<p align="center">
  <img src="assets/img/spotty_tui.png" alt="Spotty TUI" width="760">
</p>

<p align="center">
  <strong>Your music, your terminal.</strong><br>
  A Linux terminal music companion built with Rust and Ratatui.
</p>

<p align="center">
  <a href="https://github.com/wintercraxker/SpottyTUI/releases"><img src="https://img.shields.io/github/v/release/wintercraxker/SpottyTUI?style=for-the-badge&amp;color=16A34A" alt="GitHub release"></a>
  <img src="https://img.shields.io/badge/Rust-stable-15803D?style=for-the-badge&amp;logo=rust&amp;logoColor=white" alt="Rust stable">
  <img src="https://img.shields.io/badge/Platform-Linux-166534?style=for-the-badge&amp;logo=linux&amp;logoColor=white" alt="Linux">
  <img src="https://img.shields.io/badge/Code-MIT-16A34A?style=for-the-badge" alt="MIT license">
  <a href="https://github.com/wintercraxker/SpottyTUI/stargazers"><img src="https://img.shields.io/github/stars/wintercraxker/SpottyTUI?style=for-the-badge&amp;color=15803D" alt="GitHub stars"></a>
</p>

Spotty controls an existing desktop player over **MPRIS**. Open Spotify or
another MPRIS player in your Linux session to see its current track, artwork
and playback progress, then control it from your terminal.

## 〢 📦 Installation

Build from a source checkout with a current stable Rust toolchain:

```sh
cargo install --locked --path .
spotty --version
spotty
```

Both `spotty` and `spotty-tui` are installed. If the shell cannot find them,
try `"$HOME/.cargo/bin/spotty" --version` and add that directory to PATH:

```sh
export PATH="$HOME/.cargo/bin:$PATH"
```

See [Installation](docs/installation.md) for permanent Bash, Zsh and Fish
setup, installation from Git, checksum-verified releases and Arch Linux.

## 〢 🎧 Quick start

1. Start a desktop music player and play a song.
2. Run `spotty` and choose **Start Player**. Press **Esc** to skip the splash.
3. Use **Space** to play or pause, **/** for the command palette and **F1** for help.
4. Use **Media Players** to choose a different player or **Settings** to configure Spotty.
5. Use `spotty doctor --sanitized` for a report you can share in an issue.

<p align="center">
  <img src="assets/screenshots/current/demo.gif" alt="Startup portraits and launcher showing real playback" width="760">
</p>

[Launcher](assets/screenshots/current/home.png) ·
[Compact launcher](assets/screenshots/current/launcher-narrow.png) ·
[PNG startup](assets/screenshots/current/startup.png) ·
[Braille](assets/screenshots/current/startup-braille.png) ·
[ASCII](assets/screenshots/current/startup-ascii.png)

## 〢 🎵 Player views

| Classic | Mini | Focus |
| --- | --- | --- |
| [![Classic](assets/screenshots/current/view-1.png)](assets/screenshots/current/view-1.png) | [![Mini](assets/screenshots/current/view-2.png)](assets/screenshots/current/view-2.png) | [![Focus](assets/screenshots/current/view-3.png)](assets/screenshots/current/view-3.png) |
| Artwork and full controls | A smaller vertical footprint | Artwork and track detail |

| Zen | Spectrum | Compact Bar |
| --- | --- | --- |
| [![Zen](assets/screenshots/current/view-4.png)](assets/screenshots/current/view-4.png) | [![Spectrum](assets/screenshots/current/view-5.png)](assets/screenshots/current/view-5.png) | [![Compact Bar](assets/screenshots/current/view-6.png)](assets/screenshots/current/view-6.png) |
| Minimal playback | Real audio bands from CAVA | For short or floating windows |

## 〢 ✨ Features and customization

- **Theme Studio** edits themes beside a live preview. **Layout Studio**
  changes the player composition. **Keybinding Studio** edits and shares shortcuts.
- **Lyrics** shows synced or plain lyrics with a local cache and an LRC editor.
- **Audio Visualizer** uses real audio from optional CAVA.
- **Listening Dashboard** records your history locally when enabled.
- **Cover art** uses Kitty graphics when supported, and colored blocks in text terminals.
- **Update checks** are opt-in in **Settings → Advanced** or via
  `spotty update --check`. The checker only reports published versions.

[Theme Studio](assets/screenshots/current/themes.png) ·
[Layout Studio](assets/screenshots/current/layout.png) ·
[Keybinding Studio](assets/screenshots/current/keys.png) ·
[Settings](assets/screenshots/current/settings.png) ·
[Lyrics](assets/screenshots/current/lyrics.png) ·
[Visualizer](assets/screenshots/current/visualizer.png) ·
[Listening Dashboard](assets/screenshots/current/history.png) ·
[Media Players](assets/screenshots/current/players.png) ·
[Command palette](assets/screenshots/current/command-palette.png) ·
[Context help](assets/screenshots/current/context-help.png)

## 〢 🔗 Music integrations

- [Last.fm](docs/lastfm.md) supports Now Playing, scrobbling and an optional
  persistent queue. The default local credential file has restricted
  permissions and is unencrypted. Secret Service is optional.
- [Discord Rich Presence](docs/discord.md) sends the current track to the
  desktop client's local IPC socket. Supply your own public application ID.
  Integration settings control which fields Discord receives.

## 〢 ⚡ Performance

In the 0.13.0 comparison, Classic measured 13.04 MiB peak RSS and 0.02%
of one CPU core over 45 seconds. Paused Classic produced no additional
frames. See the [benchmark methodology and results](benchmarks/README.md)
for the exact environment and longer runs.

## 〢 📚 Documentation

[Installation](docs/installation.md) · [Configuration](docs/configuration.md) ·
[Customization](docs/customization.md) · [Keybindings](docs/keybindings.md) ·
[Lyrics](docs/lyrics.md) · [Performance](docs/performance.md) ·
[Troubleshooting](docs/troubleshooting.md) · [Development](docs/development.md)

## 〢 🤝 Contributing

See the [contribution guide](CONTRIBUTING.md), [code of conduct](CODE_OF_CONDUCT.md),
[security reporting policy](SECURITY.md) and [changelog](CHANGELOG.md).

## 〢 📜 License and credits

Spotty's code is released under the [MIT License](LICENSE). The banner and
startup artwork depict Agnes Tachyon from *Umamusume: Pretty Derby* by
Cygames. See the [fan work guidelines](https://umamusume.jp/derivativework_guidelines/).
The project uses Ratatui, Crossterm, MPRIS, LRCLIB and CAVA.

The demo plays *Night on the Docks - Sax* by Kevin MacLeod
([Incompetech](https://incompetech.com/music/royalty-free/index.html?isrc=USUAN1100137),
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)). Check the
illustration and album artwork permissions separately before redistribution.

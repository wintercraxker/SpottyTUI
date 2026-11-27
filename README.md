<p align="center">
  <img src="assets/img/spotty_tui.png" alt="Spotty TUI" width="780">
</p>

<p align="center">
  <strong>Your music, your terminal.</strong><br>
  A keyboard-driven Spotify companion for Linux, built with Rust and Ratatui.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Version-0.13.0-16A34A?style=for-the-badge" alt="Version 0.13.0">
  <img src="https://img.shields.io/badge/Rust-1.89%2B-15803D?style=for-the-badge&amp;logo=rust&amp;logoColor=white" alt="Rust 1.89 or newer">
  <img src="https://img.shields.io/badge/Platform-Linux-166534?style=for-the-badge&amp;logo=linux&amp;logoColor=white" alt="Linux">
  <img src="https://img.shields.io/badge/License-MIT-16A34A?style=for-the-badge" alt="MIT license">
  <a href="https://github.com/wintercraxker/SpottyTUI/stargazers"><img src="https://img.shields.io/github/stars/wintercraxker/SpottyTUI?style=for-the-badge&amp;color=15803D&amp;logo=github&amp;label=Stars" alt="GitHub stars"></a>
</p>

<p align="center">
  <a href="#about">Overview</a> ·
  <a href="#features">Features</a> ·
  <a href="#installation">Install</a> ·
  <a href="#getting-started">Start</a> ·
  <a href="#player-views">Views</a> ·
  <a href="#customization">Customize</a> ·
  <a href="#keyboard-shortcuts">Shortcuts</a> ·
  <a href="#lyrics">Lyrics</a> ·
  <a href="#statistics">Statistics</a> ·
  <a href="#performance">Performance</a> ·
  <a href="#linux-integration">Linux</a> ·
  <a href="#music-integrations">Music integrations</a> ·
  <a href="#development">Develop</a>
</p>

# Spotty TUI

<a name="about"></a>

## 〢 💭 Overview

Spotty TUI shows and controls your desktop music player over MPRIS. Open
Spotify in the same Linux session to see the live track, artwork, progress
and playback status. You can switch to other MPRIS players from the launcher.

![Spotty TUI startup and animated launcher](assets/screenshots/current/demo.gif)

The recording shows the four Agnes portraits and the SPOTTY title reveal.
The capture contains only the Kitty window. Playback uses an original
recording of *Night on the Docks - Sax* by Kevin MacLeod and its embedded
cover. The Lyrics view shows timed arrangement notes imported as local LRC.
[Recording and attribution](https://incompetech.com/music/royalty-free/index.html?isrc=USUAN1100137) ·
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).

[Launcher](assets/screenshots/current/home.png) ·
[Compact launcher](assets/screenshots/current/launcher-narrow.png) ·
[Settings](assets/screenshots/current/settings.png).

[PNG startup](assets/screenshots/current/startup.png) ·
[Braille startup](assets/screenshots/current/startup-braille.png) ·
[ASCII startup](assets/screenshots/current/startup-ascii.png).

<a name="features"></a>

## 〢 ✨ Features

- Six adaptive player views, three densities and three distribution modes for full terminals, split panes and floating windows.
- Catppuccin Mocha on first launch, saved presets, custom themes and cached Dynamic Album colors with configurable transitions.
- Cover art through Kitty graphics, iTerm2 inline images or color half-blocks.
- Synced and plain LRCLIB lyrics with alternate-match selection, audio visualization from real output, and a local Listening Dashboard.
- A four-stage startup with the original Agnes Tachyon expressions,
  live initialization status, and reduced-motion support.
- A two-column launcher with an animated SPOTTY title, current playback,
  grouped text navigation and layouts for narrower terminals.
- Automatic Spotify priority with configurable fallback, remembered manual
  picks and player exclusions.
- Theme Studio color roles with palette undo and redo, portable Layout
  Studio profiles, and a dedicated searchable Keybinding Studio.
- Line-timed karaoke, a timestamp editor for LRC, and local history
  comparisons, streaks, play-count rankings, and JSON or CSV exports.
- Local song favorites and playback markers, a shortcut to recent tracks,
  and a sleep timer bound to the selected media service.
- Optional Last.fm scrobbling, Discord Rich Presence and desktop notifications.

<a name="installation"></a>

## 〢 📦 Installation

Build from a checkout with Rust 1.89 or newer, a C toolchain and a desktop
D-Bus session. On Arch Linux:

```sh
sudo pacman -S --needed base-devel rust dbus
cargo install --locked --path .
spotty
```

Both `spotty` and `spotty-tui` accept the same options and subcommands.
`cargo uninstall spotty-tui` removes both commands. To build and install the
local Arch package, run `makepkg -si` from `packaging/`. This package
includes Bash, Zsh and Fish completions for both command names. Remove it
with `sudo pacman -R spotty-tui`.

You can also run from source with `./launch.sh`. The script builds offline
and reuses an up-to-date release binary. Run `cargo fetch --locked` once for
a fresh checkout, then use `./launch.sh --rebuild` when you need to rebuild
the release binary. Append any Spotty command or option as usual.

<a name="getting-started"></a>

## 〢 🚀 Getting Started

Start Spotify, run `spotty`, and press **Enter** on **Start Player**. Use
**F2** in the launcher to set your starting theme and view, mouse controls
and history preferences. **/** searches the launcher commands and **F3**
opens the palette over the current screen. It supports fuzzy search, recent
actions, theme and view switching, playback commands and individual setting
names. Search for **Sleep timer** to schedule a pause on the current media
service. Reopen it to see the remaining time or enter `0` to cancel.
**F1** opens contextual help for the current screen.
[Command palette](assets/screenshots/current/command-palette.png) · [Contextual help](assets/screenshots/current/context-help.png).
**M** or **Esc** returns you to the launcher
from the player.

| Command | Opens or prints |
| --- | --- |
| `spotty --player` | The player directly |
| `spotty --view compact-bar` | A specific player view |
| `spotty --theme album` | The player with Dynamic Album |
| `spotty themes`, `spotty layouts`, `spotty settings` | The theme, layout or settings editor |
| `spotty setup`, `spotty visualizer`, `spotty lyrics` | First-run setup, audio visualization or lyrics |
| `spotty keys` | The Keybinding Studio |
| `spotty history` | Listening Dashboard and optional Last.fm charts |
| `spotty history --export plays.jsonl` | Local listening history as JSON Lines |
| `spotty history --export plays.csv`, `spotty history --export stats.json` | CSV listening entries or JSON summaries |
| `spotty export-config backup.toml` | Effective settings in a new TOML file |
| `spotty import-config backup.toml` | Validate and replace the selected configuration |
| `spotty lastfm auth`, `spotty lastfm status` | Authorize Last.fm or check the current setup |
| `spotty lastfm charts`, `spotty lastfm logout` | Read charts or remove the stored session |
| `spotty discord test` | Publish and clear a labelled desktop IPC test activity |
| `spotty doctor`, `spotty now-playing` | Terminal diagnostics or Waybar-compatible JSON |
| `spotty --list-themes`, `spotty completions zsh` | Available themes or shell completions |

Use `--config /path/to/config.toml` to select a different configuration
file and `--help` for the full command reference.

<a name="player-views"></a>

## 〢 🎵 Player Views

| View | What it shows |
| --- | --- |
| Classic | Cover, title, album, artist, playback state and progress |
| Mini | Text and playback controls in a smaller panel |
| Focus | Cover and track details with fewer on-screen controls |
| Zen | Title, artist and progress with minimal decoration |
| Spectrum | The player with a live frequency plot from CAVA |
| Compact Bar | Horizontal title, playback state and progress, with artist on a second line when space allows |

![Classic view in Kitty](assets/screenshots/current/view-1.png)

[Mini](assets/screenshots/current/view-2.png) ·
[Focus](assets/screenshots/current/view-3.png) ·
[Zen](assets/screenshots/current/view-4.png) ·
[Spectrum](assets/screenshots/current/view-5.png) ·
[Compact Bar floating in Hyprland](assets/screenshots/current/view-6.png).

### Audio Visualization

**Audio Visualizer** displays real frequency bands from CAVA. It can read
PipeWire or a PulseAudio monitor. Capture runs while the visualizer is open
or an enabled player chart has room during playback. Press **Tab** to
switch styles, **+/-** for gain, **[ ]** for bands, **↑↓** for height,
**C** for the alternate theme color, and **Space** to play or pause.
Configure persistent values, smoothing, a custom HEX color or an explicit
Pulse monitor under **Settings → Audio Visualizer**. An older
`style = "waveform"` value loads as bars. The Braille style displays
frequency data from CAVA.

Move the chart above, below or beside the player in Layout Studio. Side
placement falls back below the player in a narrow window. [Audio Visualizer](assets/screenshots/current/visualizer.png) ·
[CAVA configuration](https://github.com/karlstav/cava/blob/master/example_files/config).

<a name="lyrics"></a>

## 〢 🎵 Lyrics

**Lyrics** opens beside the current cover and playback progress in a wide
terminal. **V** cycles through automatic, full, focused and karaoke layouts.
The current line uses the theme's lyric accent. **P** opens the options
panel with the source, timing offset and follow mode. **↑/↓** and
**PgUp/PgDn** scroll, **F** resumes following the current line, and **+/-**
adjusts timing in 250 ms steps. **A** changes alignment and **O** saves
view, alignment and timing for the current track.

**S** searches for alternate LRCLIB matches by title, artist or album. Use
**↑/↓** and **Enter** to select a result. **I** imports a local LRC file.
Imported files are stored under `$XDG_STATE_HOME/spotty-tui/lyrics-local/`.
Settings control optional timestamp labels, the active-line position,
auto-follow behavior and the local cache.

Press **E** to open the LRC editor. **↑/↓** selects a line, **Enter** stamps
it with the current player position, **T** edits its text, and **X** exports
an ordered LRC to a new file. **I** can import the exported file.
[LRCLIB API](https://lrclib.net/docs).

![Combined Lyrics view with synchronized local arrangement notes](assets/screenshots/current/lyrics.png)

<a name="statistics"></a>

## 〢 📊 Listening Statistics

The **Listening Dashboard** keeps local recording off by default. Press
**T** to toggle it and **W** to filter today, the last seven days, the last
30 days, the last 365 days or all time. **Tab** cycles through the overview, recent activity,
rankings and daily activity. The overview includes listening time, playback
starts, streaks, preceding-period totals, hourly distribution and a 35-day
activity calendar. The Most Played tab ranks tracks by recorded starts.
Command-line exports support CSV entries, JSON summaries and JSON Lines.
**E** exports local entries, **D** opens the delete confirmation, and **F** opens or refreshes
Last.fm charts. Use **Recent tracks** in the command palette to open that
report directly. It lists recorded activity. Playback remains with the
connected player.

Use **Toggle song favorite** to add or remove the current track in the
**Saved Songs** tab. **Save playback marker** stores the current position
for the song, and **Jump to playback marker** seeks where the MPRIS player
allows it. **Clear playback marker** removes that position. Favorites and
markers are stored under `$XDG_STATE_HOME/spotty-tui/tracks.json`, separately
from listening history. These actions affect local data only.

![Listening Dashboard in Kitty](assets/screenshots/current/history.png)

<a name="customization"></a>

## 〢 🎨 Customization

**Theme Studio** places palette swatches alongside the live player preview.
Use **/** to filter by name or collection (`@built-in`, `@custom`,
`@dynamic`, `@external`, `@favorite`). **F** toggles a favorite and **\***
filters to favorites. **C** edits colors, **Delete** restores a focused
color, and **A** tunes Dynamic Album. **N** copies a theme, **I** imports
Spotty TOML, Pywal `colors.json` or Wallust JSON, and **X** exports the
current theme. **Enter** applies the draft for the session and **S** saves
it. **F2** renames a custom theme’s display label while retaining its ID.
**Ctrl+Z/Y** undoes or redoes palette edits. Color roles cover headings,
selection, keycaps, the visualizer, lyric emphasis and notifications.
Dynamic Album starts with its last
cached palette or the configured fallback. Set
`dynamic_theme.transition_ms = 0` to apply theme changes instantly.
[Pywal exports](https://github.com/dylanaraps/pywal/blob/master/pywal/export.py) ·
[Wallust colors](https://github.com/explosion-mental/wallust/blob/master/src/colors.rs).

**Layout Studio** lets each view override its dimensions, alignment,
metadata and progress. **Tab** changes focus and **[** and **]** switch
sections. In **Components**, use **Space** to toggle a component and
**Shift+←/→** to move it. Artwork and the visualizer use the placement
selected under their layout settings. **Delete** restores inherited
components or resets the focused property. **P** and **L** save and load
layout profiles, **D** duplicates one, **F2** renames one, and **I/X**
imports or exports a portable layout. **S** saves your draft.
A profile can declare the same
components directly in TOML.

```toml
[views.classic]
components = ["artwork", "title", "artist", "album", "progress", "controls"]
```

The shared workspace has Compact, Balanced and Spacious densities.
Centered uses the shared width preference. Adaptive and Expanded allow
more room up to their respective limits. The progress bar supports Classic,
Segmented, Block, Dotted, Minimal and Slider, with adjustable labels,
weight, glyphs, color, width and alignment.

| Theme Studio | Layout Studio |
| --- | --- |
| ![Theme Studio live preview](assets/screenshots/current/themes.png) | ![Layout Studio live preview](assets/screenshots/current/layout.png) |

**Settings → Startup** offers Auto, PNG, Braille, ASCII and Minimal.
Auto uses the prepared PNG portraits with Kitty and Braille elsewhere.
Kitty blends the expressions inside a single fixed-size canvas. The
presentation runs for about three seconds by default while Spotty checks
the session bus and discovers players. Slow discovery can extend the
Connecting stage. A session-bus failure is shown explicitly, and successful
discovery can complete without an active player.

Set the minimum presentation time from 0 to 5 seconds. **Esc**, Quick
startup and direct player commands bypass the presentation. **Reduced
motion** keeps the portrait and launcher title static and disables theme
color interpolation. The compact startup uses a terminal-text wordmark.
The launcher reveals **SPOTTY** letter by letter with a one-pass accent
sweep that settles in about 735 ms. The legacy `startup.mascot = "graphic"`
setting still selects PNG.

**Settings** groups Last.fm and Discord under **Integrations**.
**/** searches, **Tab** changes focus and **S** saves preferences.
Open **Keybinding Studio** with `spotty keys` or the launcher. **/** filters
actions, **Enter** replaces the primary key, **+** adds a key, and **Delete**
removes one. **F2** restores the selected action, **R** restores all default
bindings, **P/L** saves or loads a profile, and **I/X** imports or exports
shortcuts. Conflicts are checked before applying a binding.
[Keybinding Studio](assets/screenshots/current/keys.png).

The configuration defaults to `~/.config/spotty-tui/config.toml` and reloads
after valid edits. Saving through the app preserves existing comments and
unknown fields. `export-config` backs up effective settings and profiles.
Theme Studio exports custom palettes separately.
[Example config](config/example.toml) · [Example custom theme](config/themes/example.toml).

<a name="keyboard-shortcuts"></a>

## 〢 ⌨️ Keyboard Shortcuts

| Action | Default keys |
| --- | --- |
| Play/pause | **Space** or **P** |
| Next/previous | **N** or **→**, **B** or **←** |
| Seek backward/forward | **Shift+←** / **Shift+→** |
| Volume up/down | **+** / **-** |
| Shuffle/repeat/mute | **Z** / **R** / **U** |
| Classic/Mini/Focus | **1** / **2** / **3** |
| Zen/Spectrum/Compact Bar | **4** / **5** / **6** |
| Lyrics / Theme Studio / Settings | **L** / **T** / **,** |
| Media Players | **G** |
| Launcher / Help / Quit | **M** or **Esc** / **?** / **Q** or **Ctrl+C** |

Controls depend on what the active MPRIS service exposes. Automatic selection
prefers Spotify by default and keeps the current service until it disappears
or a higher-priority one becomes available. Open **Media Players** with
**G**, select a service with **Enter**, and press **A** to forget the selection.
**Settings → General** enables Manual mode, controls whether selections are
remembered, and accepts exclusions such as `brave` or `vlc`. Manual mode
waits for a chosen service. With remembering enabled, the selected service
returns after a restart when available. [Media Players screenshot](assets/screenshots/current/players.png) · [MPRIS player interface](https://specifications.freedesktop.org/mpris/latest/Player_Interface.html).

<a name="performance"></a>

## 〢 ⚡ Performance

The release comparison exercises startup, idle, pause, Classic, navigation
and sustained playback in a fixed PTY on a private D-Bus session. The report records CPU, sampled RSS, terminal traffic, frames
and child processes. [Benchmark report](benchmarks/README.md) · [Raw 0.12.2 and 0.13.0 comparison](benchmarks/results-0.13.0.json).

<a name="linux-integration"></a>

## 〢 🐧 Linux Integration

- [Hyprland Lua binding](integrations/hyprland.lua) and [hyprlang binding](integrations/hyprland.conf) for floating player windows.
- [Waybar module](integrations/waybar.jsonc) for current track and playback state.
- **Track notifications** sends track changes to the desktop notification service over D-Bus when enabled.

| Terminal | Cover rendering |
| --- | --- |
| Kitty or Ghostty | Kitty protocol |
| iTerm2, WezTerm or mintty | iTerm2 inline images where identified |
| VS Code, multiplexers and other terminals | RGB half-blocks, or monochrome shading under `NO_COLOR` |

In VS Code, `terminal.integrated.enableImages` and GPU acceleration control
native image support. After enabling them, use `SPOTTY_GRAPHICS=iterm2`
or `SPOTTY_GRAPHICS=kitty` to select a native path. Use
`SPOTTY_GRAPHICS=blocks` to force blocks in a direct terminal. Sixel-only
terminals use half-blocks. Spotty keeps its cached Kitty placements and
small block thumbnails. Ratatui-image also supports Sixel and offers terminal
probing and threaded encoding. [VS Code terminal images](https://code.visualstudio.com/docs/terminal/advanced#_images) ·
[ratatui-image](https://docs.rs/crate/ratatui-image/latest).

If the launch colors look gray, run `spotty doctor` in the same terminal.
It reports terminal variables, the artwork protocol, `NO_COLOR`, session
D-Bus, MPRIS, notifications, audio backends, caches and music integration
configuration. Use
`appearance.respect_terminal_background` to opt into the terminal background.

<a name="music-integrations"></a>

## 〢 🔗 Music Integrations

Both services are off by default. Their settings are under **Settings →
Integrations**.

**Last.fm**

1. Open **Settings → Integrations → Last.fm**, turn on **Enable Last.fm**
   and leave Settings open.
2. Use **Create a Last.fm application** to get your API Key and API Shared
   Secret. Press **Enter** on each credential field, paste its value and
   press **Enter** to save it. Saved values stay masked.
3. Choose **Authorize Account** to save your Last.fm settings and open the
   browser. Approve access on Last.fm and press **Enter** on **Authorize Account**
   again to confirm. The account name and connection status appear in Settings.
   If the token expires or becomes invalid, choose **Authorize Account** again
   to start over. An early confirmation can be retried after browser approval.
   **Diagnostics** shows the storage method and which credentials are set without displaying their values.
4. Use **Test Connection** to check your session. Its result appears in the
   reserved status row at the bottom of Settings. **Now Playing** and
   **Scrobbling** are independent settings. **Disconnect Account** removes
   the API credentials and session from the selected store after confirmation.

**Local file** is the default storage method. Spotty writes
`$XDG_CONFIG_HOME/spotty-tui/credentials.toml` (normally
`~/.config/spotty-tui/credentials.toml`) atomically and requires
user ownership and mode `600`. The file is unencrypted and protected by
Linux file permissions. It stays separate from `config.toml`, profile exports
and release packages. If a file-permissions error appears, restore ownership
and restrict access to your user before retrying.

Choose **Secret Service** under **Storage Method** and save with **S** if
you prefer an already running desktop keyring with `secret-tool` (`libsecret`
on Arch). The local workflow uses no keyring. Use **Import from Secret
Service** while **Local file** is selected to copy existing credentials
and their saved session. Spotty verifies the written file and retains the
original keyring entries. If the local file holds different credentials,
Spotty asks you to disconnect that local account first. If an older Spotty
saved a session for environment-supplied credentials, use the same environment
when invoking the import. The import copies the session and leaves those
API credentials in the environment.

Spotty uses the desktop browser portal when available and falls back to
`xdg-open`. The browser receives the application identifier and a one-use
authorization token. Your Last.fm password is entered only on Last.fm.
You can also use `spotty lastfm auth`, `spotty lastfm status`,
`spotty lastfm logout` and `spotty lastfm charts`. Enable the integration
before CLI authorization or charts. Logout removes the credentials and
session from the selected store. Externally managed
`SPOTTY_LASTFM_KEY` and `SPOTTY_LASTFM_SECRET` take precedence when supplied.
For headless sessions, also supply `SPOTTY_LASTFM_USERNAME` and
`SPOTTY_LASTFM_SESSION` through your secret manager. Environment-supplied
credentials are managed separately.

Scrobbling requires a track longer than 30 seconds. Spotty counts actual
playback and submits after half the track or four minutes, whichever is
earlier. Paused or skipped time does not count. The optional local retry
queue holds up to 100 eligible scrobbles. Retries keep the original
timestamp. Only one Spotty instance sends playback updates for an account
at a time. Press **F** in Listening History to fetch the account charts.

[Secret Service](https://specifications.freedesktop.org/secret-service/latest/) ·
[Create an API application](https://www.last.fm/api/account/create) ·
[Desktop authorization](https://www.last.fm/api/authspec) ·
[Scrobbling rules](https://www.last.fm/api/scrobbling).

**Discord**

Open **Integrations → Discord** and set the numeric **Application ID**
for your Discord application, or supply `SPOTTY_DISCORD_APP_ID`. Turn on
**Enable Rich Presence**, press **S** and keep the Discord desktop client
running. The form shows the connection status and lets you choose whether
to share the album artwork, album name, playback progress and activity
while paused. Discord's timer runs while playback is active. Album
artwork sharing is opt-in and uses public HTTPS cover URLs without
credentials, query parameters or fragments. An optional uploaded branding
asset can be set under **Discord branding asset**.

Use **Test connection** from Settings and read the result in the status row.
You can also use **Test Rich Presence** from the
command palette, **T** in Diagnostics, or `spotty discord test`. The test
publishes a labelled activity briefly and then restores or clears it.
**Activity published** means Discord acknowledged the request. Profile
visibility depends on Discord activity privacy and which activity the
client selects. **Skip Spotify tracks** suppresses Spotty's own updates
for Spotify when enabled.

[Discord Rich Presence](https://docs.discord.com/developers/discord-social-sdk/development-guides/setting-rich-presence#rich-presence-without-authentication).

For 0.13.0, the linked Last.fm account passed **Test Connection**. With
permission, playback of a real local recording appeared as Now Playing
and Last.fm returned one new matching scrobble after the listening
threshold. The native Discord client acknowledged Spotify activity
with the real cover and timestamps, and acknowledged cleanup on exit.
Automated checks submit no scrobbles.

<a name="development"></a>

## 〢 🛠️ Development

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
dbus-run-session -- cargo test --locked player::mpris::integration -- --ignored --test-threads=1
cargo build --locked --release
cargo package --locked
```

The private D-Bus tests cover discovery, player priority, manual selection, exclusions, reconnects and playback commands.
Use `python3 assets/startup/prepare.py` to regenerate the startup derivatives
from the supplied static portrait and four expressions. This asset preparation command uses
ImageMagick and updates only missing or outdated files. The full PNG, ASCII
and Braille portraits are bundled. Compact text portraits are scaled on
demand, cached during startup and released when the splash closes.
Building and running Spotty does not require Python.
See the [performance benchmark](benchmarks/README.md) for measurements
and instructions to compare release binaries on your system.
When reporting a regression, include the terminal and player versions,
viewport dimensions, and reproduction steps. The
[release workflow](.github/workflows/release-binary.yml) packages both
commands for Linux. The [Arch recipe](packaging/PKGBUILD) builds from a
local checkout. A distributable AUR recipe needs a tagged source URL and
checksum.

<a name="credits"></a>

## 〢 📜 License

Spotty TUI is built with Rust, Ratatui and Crossterm. The project uses
LRCLIB for lyrics, CAVA for frequency data, and the freedesktop MPRIS
and notification interfaces for desktop integration. The supplied Spotty TUI
logo depicts Agnes Tachyon from *Umamusume: Pretty Derby* by Cygames.

Spotty TUI is released under the [MIT License](LICENSE).

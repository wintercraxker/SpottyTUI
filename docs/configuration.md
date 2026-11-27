# Configuration

## 〢 🐧 Linux Integration

- [Hyprland Lua binding](../integrations/hyprland.lua) and [hyprlang binding](../integrations/hyprland.conf) for floating player windows.
- [Waybar module](../integrations/waybar.jsonc) for current track and playback state.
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

![Listening Dashboard in Kitty](../assets/screenshots/current/history.png)

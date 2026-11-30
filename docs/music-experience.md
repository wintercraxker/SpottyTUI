## 〢 🎧 Music experience

### Playback and lyrics

The player, elapsed time, progress, and lyrics read the same monotonic playback
clock. MPRIS position samples are in microseconds. Spotty anchors a polled
sample at the midpoint of its D-Bus round trip and reconciles its estimate with
signals and periodic reads. The midpoint estimates latency on the D-Bus path.
Players can still cache positions or buffer audio, and lyric providers can
supply imprecise timestamps.

In Lyrics, `+` shows words 100 ms earlier and `-` shows them 100 ms later.
`0` restores the configured global offset and `O` saves the current effective
offset and presentation for the song. The command palette also exposes these
actions. Set the default with `lyrics.offset_ms` in
[the example configuration](../config/example.toml). An LRC file can supply its
own timing offset. Distinct lines with the same timestamp display together.

Choose Focus, Full, Compact, or Karaoke from Lyrics or Settings. Karaoke
uses explicit word timestamps when an enhanced LRC provides them. It
highlights whole lines when only line timestamps are available. A verse
becomes active as soon as the playback clock crosses its timestamp. The
line-based LRC editor exports line timestamps only.

### Spotty Mini and motion

From the repository root, open a track in a desktop player that exposes
MPRIS, then run:

```sh
./launch.sh --mini
```

For an installed build, run `spotty --mini` or `spotty-tui --mini`.
From the main player, press `2` to switch to Spotty Mini. Press `1` to return
to Classic, or press `M` for the launcher. These keys are configurable.
Press `F3` from either the launcher or the player and search for **Spotty
Mini** or **Classic view** to switch without relying on a view key.

Mini reuses the main player's MPRIS connection, artwork cache, theme and
playback shortcuts. Use Space to play or pause with the default bindings.
Playback commands depend on the player's MPRIS capabilities. Settings →
General offers Automatic, Horizontal, Compact and Lyrics layouts. Automatic
uses a horizontal layout with a small cover when it fits. Very small
terminals show fewer controls on screen and keep keyboard shortcuts
available. The Lyrics layout shows synced lines for tracks with matching
lyrics and reserves extra rows for adjacent lines when space permits.
Explicit Layout Studio component orders take precedence over these defaults.

Mini runs inside the current terminal window and needs no Mini-specific
configuration. On Wayland, the terminal and compositor manage window
geometry. For a separate window on Hyprland, open a terminal with a distinct
window class and apply your own float, size or pin rule to that class. For
example, from the repository root with Kitty:

```sh
kitty --class spotty-mini ./launch.sh --mini
```

Spotty itself does not resize, float or pin the window. Artwork uses the
terminal's graphics protocol when supported, with colored blocks as a
fallback. See [Hyprland's window rules](https://wiki.hypr.land/configuring/core/rules/window-rules/).

Settings → Startup offers Full, Balanced and Minimal motion. Balanced is
the default. Full schedules more frequent frames during active theme and
palette transitions. Minimal disables decorative transitions, as does the
legacy reduced-motion override. CAVA smoothing uses elapsed time between
incoming samples. Playback timing remains independent.

In Theme Studio, search `@collection` to find the twelve palettes. Collection
palette identifiers start with `collection:`, leaving the custom-theme
identifier space available. In the command palette, `F2` pins or unpins a
command in the active configuration. `Ctrl+U` clears the search, and the
selected action shows its description and availability. The stable footer
stays separate from the two-line command description.

About lists the project version, contributors, license and links. Project
links open in the desktop browser.

### Local history

Local history defaults to Automatic when no preference exists. The interface
discloses local recording and offers **Tracking disabled** in Command
Palette. Explicit modes and the legacy `enabled = true` or `enabled = false`
preferences retain their meaning. Manual starts each run paused until you
press `T`. Automatic records while Spotty is running.

Use `M` in Local to cycle modes and `T` for the tracking action shown on
screen. In Manual, `T` starts or pauses recording for the current run. In
Automatic or Disabled, `T` switches between those two modes. You can also
select a mode in Settings or Command Palette.
Open the period picker with `W`, select with Up or Down, then press Enter.
Use Tab and Shift+Tab to move between sections. Use `E` to export and `D` to
open deletion confirmation. In Activity, use Up and Down to select a date
and Left and Right to inspect an hourly interval. Short periods show only
dates in the selected range. A dot in the calendar means Spotty has no log for that day. In the hourly
graph, a dot marks a logged hour with zero observed listening. A blank hour
has no record. The hourly chart scales against the highest recorded hour in
the selected period.
Override history shortcuts in `[keybindings.history]` in the active TOML
configuration. Those shortcuts apply within Listening History.

The private JSONL log stores song metadata, observed listening duration and
starts. An observed start requires positive playback time for a distinct track
within an active recording interval. Spotty uses the MPRIS owner and track ID
when available, with metadata as a fallback. Pauses and seeks do not accrue
listening time while the position is stationary or jumps. Starts can include
joining a song already in progress. They represent local observations. A local
writer lock allows one Spotty instance per state directory to record at a
time. Other instances can still read the history.

New rows can include pause and resume observations, inferred completions,
inferred skips, and a local session identifier. A completion requires a change
to another playing track on the same player, a sampled position within the last
three seconds or ten percent of the track, whichever is smaller, and at least
80% of the track duration observed as listening time. Earlier comparable
changes count as skips. Same-track seeks, player disconnects, and ambiguous
track endings are left unclassified. A session is a group of observed playback
intervals separated by less than 30 minutes of inactivity in one Spotty run.
The average uses the part of each session inside the selected period. Counts
from the new fields cover only records that contain those fields. Older rows
remain readable and contribute to duration and the historical aggregate data.

### Last.fm

Press `F` in Listening History to open Last.fm. While there, `F` refreshes,
`L` returns to Local, and `Tab` / `Shift+Tab` switch sections. `W` opens the period picker used
by Top Tracks, Artists and Albums. The account total is lifetime scrobbles.
Use `[` and `]` to page through Tracks, Artists, Albums and History.
History shows recent scrobbles independently of the rankings period.
A Now Playing entry appears separately from completed scrobbles.

Activity shows up to eight completed weekly charts overlapping the selected
period and counts the plays represented by each weekly track chart. `R`
fetches weekly activity. Weekly totals may differ from account-level totals.

Only the visible remote view refreshes automatically. Switching periods or
leaving the view cancels the active fetch. Each of the six period snapshots can
be read offline after a successful query. The snapshots are private, capped at
256 KiB each, and scoped to the authenticated account. Clearing local history
does not change the Last.fm account. Local duration and remote scrobbles are
reported separately.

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

![Combined Lyrics view with synchronized local arrangement notes](../assets/screenshots/current/lyrics.png)

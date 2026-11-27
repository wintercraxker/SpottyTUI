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
| ![Theme Studio live preview](../assets/screenshots/current/themes.png) | ![Layout Studio live preview](../assets/screenshots/current/layout.png) |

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
[Keybinding Studio](../assets/screenshots/current/keys.png).

The configuration defaults to `~/.config/spotty-tui/config.toml` and reloads
after valid edits. Saving through the app preserves existing comments and
unknown fields. `export-config` backs up effective settings and profiles.
Theme Studio exports custom palettes separately.
[Example config](../config/example.toml) · [Example custom theme](../config/themes/example.toml).

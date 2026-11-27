-- Optional Hyprland Lua binding. Include this in your own Hyprland configuration.
hl.bind("SUPER + SHIFT + M", hl.dsp.exec_cmd(
    "kitty --class spotty-tui spotty-tui",
    { float = true, center = true, size = { 940, 520 } }
))

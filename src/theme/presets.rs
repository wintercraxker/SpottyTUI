use super::Theme;

pub const NAMES: &[&str] = &[
    "spotify-green",
    "catppuccin-mocha",
    "tokyo-night",
    "dracula",
    "nord",
    "gruvbox",
    "rose-pine",
    "monochrome",
];

pub fn get(name: &str) -> Option<Theme> {
    // Background, accent, title, artist, muted, empty track.
    let colors = match name {
        "spotify-green" => [0x131715, 0x8fd6a3, 0xe9eee9, 0xb5c1b7, 0x9bae9e, 0x53645a],
        "catppuccin-mocha" => [0x1e1e2e, 0xcba6f7, 0xcdd6f4, 0xbac2de, 0xa6adc8, 0x585b70],
        "tokyo-night" => [0x1a1b26, 0x7aa2f7, 0xc0caf5, 0xa9b1d6, 0x9aa5ce, 0x565f89],
        "dracula" => [0x282a36, 0xff79c6, 0xf8f8f2, 0xd9d9e7, 0xb3b9d5, 0x6272a4],
        "nord" => [0x2e3440, 0x88c0d0, 0xeceff4, 0xd8dee9, 0xb6c3d7, 0x63718a],
        "gruvbox" => [0x282828, 0xfabd2f, 0xfbf1c7, 0xebdbb2, 0xbdae93, 0x665c54],
        "rose-pine" => [0x191724, 0xebbcba, 0xe0def4, 0xc8c4df, 0xa6a0c4, 0x56526e],
        "monochrome" => [0x171717, 0xe5e5e5, 0xf6f6f6, 0xcdcdcd, 0xa9a9a9, 0x686868],
        _ => return None,
    };
    Some(Theme::from_colors(colors))
}

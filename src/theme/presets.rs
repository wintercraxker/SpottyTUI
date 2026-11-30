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
    "collection:spotify-oled",
    "collection:obsidian",
    "collection:manga",
    "collection:crimson",
    "collection:sakura",
    "collection:matcha",
    "collection:amber",
    "collection:kanagawa",
    "collection:nordic",
    "collection:rose",
    "collection:coffee",
    "collection:ivory",
];

pub fn collection_label(id: &str) -> Option<&'static str> {
    let names = [
        "Spotify OLED",
        "Obsidian",
        "Manga",
        "Crimson",
        "Sakura",
        "Matcha",
        "Amber",
        "Kanagawa",
        "Nordic",
        "Rosé",
        "Coffee",
        "Ivory",
    ];
    NAMES
        .iter()
        .filter(|name| name.starts_with("collection:"))
        .zip(names)
        .find_map(|(&name, label)| (name == id).then_some(label))
}

pub fn get(name: &str) -> Option<Theme> {
    // Background, accent, title, artist, muted, empty track.
    let Some(collection) = name.strip_prefix("collection:") else {
        return classic(name);
    };
    let palette = match collection {
        "spotify-oled" => [0x050706, 0x36df78, 0xe9f7ed, 0xb6c4bb, 0x90a598, 0x316045],
        "obsidian" => [0x0d1014, 0xb8d1e8, 0xf2f6fa, 0xc3ccd6, 0x9eaab7, 0x4e5b6b],
        "manga" => [0xf4f4f2, 0x232324, 0x171719, 0x454549, 0x595963, 0xa0a0a8],
        "crimson" => [0x201014, 0xff798e, 0xffe9ee, 0xe5b7c2, 0xd294a6, 0x784055],
        "sakura" => [0xfff1f5, 0x9d255d, 0x432437, 0x6f3c55, 0x804360, 0xb8809c],
        "matcha" => [0x212619, 0xc6d98a, 0xf4efdc, 0xdad9ba, 0xb5bd91, 0x596743],
        "amber" => [0x24180e, 0xffba64, 0xffeed5, 0xe9c89e, 0xcba06e, 0x765531],
        "kanagawa" => [0x19232d, 0xe7b888, 0xf0e8dc, 0xc7d5d5, 0x9ebcc1, 0x4a6676],
        "nordic" => [0x234052, 0xacddef, 0xf0fbff, 0xc2dbe4, 0xb0cbd9, 0x648698],
        "rose" => [0x342128, 0xffa7a0, 0xffe9e2, 0xefd0c5, 0xd1a7a0, 0x875e65],
        "coffee" => [0x34251c, 0xe6b791, 0xf6ebdb, 0xe1cab8, 0xc6a88f, 0x805c45],
        "ivory" => [0xf9f4e6, 0x56501b, 0x282519, 0x514737, 0x62543e, 0xa99c7b],
        _ => return None,
    };
    let mut theme = Theme::from_colors(palette);
    theme.border = theme.progress_empty;
    theme.status = theme.artist;
    theme.heading = theme.title;
    theme.selection = theme.accent;
    theme.visualizer = super::blend_color(theme.accent, theme.title, 0.15);
    theme.notification = super::blend_color(theme.accent, theme.title, 0.25);
    Some(theme)
}

fn classic(name: &str) -> Option<Theme> {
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

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::style::Color;

    #[test]
    fn collection_has_complete_distinct_and_legible_light_and_dark_palettes() {
        let rgb = |ink| match ink {
            Color::Rgb(r, g, b) => [r, g, b],
            _ => panic!("Expected a truecolor preset"),
        };
        let colors: Vec<_> = NAMES
            .iter()
            .filter(|name| collection_label(name).is_some())
            .map(|name| get(name).unwrap())
            .collect();
        assert_eq!(colors.len(), 12);
        for (index, theme) in colors.iter().enumerate() {
            assert!(!colors[..index].contains(theme));
            for ink in [
                theme.title,
                theme.artist,
                theme.lyric_active,
                theme.lyric_inactive,
            ] {
                assert!(super::super::palette::contrast(rgb(ink), rgb(theme.surface)) >= 4.5);
            }
        }
    }
}

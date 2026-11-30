use ratatui::layout::Rect;

use crate::{
    cli::View,
    config::{
        Alignment, ArtworkSize, Component, Density, Distribution, Layout as Settings, Orientation,
    },
};

#[derive(Clone, Copy, Debug, Default, serde::Deserialize, serde::Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum MiniLayout {
    #[default]
    Auto,
    Horizontal,
    Compact,
    Lyrics,
}

pub struct Layout {
    pub panel: Rect,
    pub border: bool,
    pub artwork: Rect,
    pub heading: Rect,
    pub title: Rect,
    pub artist: Rect,
    pub album: Rect,
    pub volume: Rect,
    pub lyric: Rect,
    pub player: Rect,
    pub status: Rect,
    pub progress: Rect,
    pub shortcuts: Rect,
    pub horizontal: bool,
}

pub struct Options<'a> {
    pub settings: &'a Settings,
    pub view: View,
    pub mini: MiniLayout,
    pub borders: bool,
    pub heading: bool,
    pub album: bool,
    pub artist: bool,
    pub status: bool,
    pub progress: bool,
    pub shortcuts: bool,
    pub artwork: bool,
    pub cover_right: bool,
    pub cell_aspect: f32,
    pub order: Option<&'a [Component]>,
    pub show_lyrics: bool,
}

pub fn calculate(screen: Rect, options: Options<'_>) -> Layout {
    let settings = options.settings;
    let mini = options.view == View::Mini;
    let mini_lyrics = mini && options.mini == MiniLayout::Lyrics;
    let narrow_mini = mini && (screen.width < 42 || screen.height < 7);
    let compact_mini =
        mini && (options.mini == MiniLayout::Compact || (narrow_mini && !mini_lyrics));
    if options.order.is_none() && (options.view == View::CompactBar || compact_mini) {
        return compact(screen, &options);
    }
    let panel_width = player_width(screen.width, settings, options.view);
    let border = options.borders && panel_width >= 12 && screen.height >= 7;
    let edge = u16::from(border);
    let explicit = options.order.is_some();
    let enabled = |part, legacy| options.order.map_or(legacy, |order| order.contains(&part));
    let controls = options.shortcuts && enabled(Component::Controls, true);
    let shortcuts_height =
        u16::from(!explicit && controls && panel_width >= 9 && screen.height >= 5);
    let outer_gap = u16::from(shortcuts_height != 0 && screen.height >= 10);
    let vertical = screen
        .height
        .saturating_sub(2 * edge + shortcuts_height + outer_gap);
    let padding_x = settings
        .padding_horizontal
        .saturating_add(settings.density.padding().saturating_sub(2))
        .min(panel_width.saturating_sub(2 * edge + 10) / 2);
    let width = panel_width.saturating_sub(2 * (edge + padding_x));
    let padding_y = settings
        .padding_vertical
        .saturating_add(u16::from(settings.density == Density::Spacious))
        .saturating_sub(u16::from(settings.density == Density::Compact))
        .min(vertical.saturating_sub(7) / 2);
    let height = vertical.saturating_sub(2 * padding_y);

    let mut remaining = if width == 0 { 0 } else { height };
    let mut reserve = |requested| {
        let available = requested && remaining > 0;
        remaining -= u16::from(available);
        available
    };
    let title = reserve(enabled(Component::Title, true));
    let artist = reserve(options.artist && enabled(Component::Artist, true));
    let status = reserve(options.status && enabled(Component::Status, true));
    let progress = reserve(options.progress && enabled(Component::Progress, true) && width >= 5);
    let album = reserve(options.album && enabled(Component::Album, true));
    let volume = reserve(enabled(Component::Volume, false));
    let info = reserve(enabled(Component::Player, false));
    let lyrics = reserve(options.show_lyrics && enabled(Component::Lyrics, mini_lyrics));
    let lyric_context = lyrics && mini_lyrics && !explicit && screen.height >= 10;
    let lyric_extra = u16::from(reserve(lyric_context && height >= 8))
        + u16::from(reserve(lyric_context && height >= 8));
    let chart_controls = reserve(explicit && controls && width >= 9);
    let heading = reserve(!explicit && options.heading && width >= 11);
    let progress_row = explicit && progress;
    let metadata_gap = u16::from(
        heading
            && remaining >= 2
            && matches!(options.view, View::Classic | View::Spectrum | View::Focus),
    );
    remaining = remaining.saturating_sub(metadata_gap);
    let details_height = [
        title,
        artist,
        status,
        album,
        heading,
        volume,
        info,
        lyrics,
        chart_controls,
        progress_row,
    ]
    .into_iter()
    .map(u16::from)
    .sum::<u16>()
        + metadata_gap
        + lyric_extra;
    let progress = progress && !explicit;
    let aspect = options.cell_aspect.clamp(0.25, 8.0);
    let scale = settings.artwork_max_width;
    let art_width = match settings.artwork_size {
        ArtworkSize::Auto(_) if matches!(options.view, View::Classic | View::Spectrum) => {
            scale.min((width * 2 / 5).max(12))
        }
        ArtworkSize::Auto(_) if options.view == View::Focus => scale.min(width.saturating_sub(2)),
        ArtworkSize::Auto(_) if options.view == View::Mini => scale.min(12),
        ArtworkSize::Auto(_) => scale,
        ArtworkSize::Columns(columns) => columns.min(settings.artwork_max_width),
    };
    let gap = if width >= 56 { 3 } else { 2 };
    let progress_gap = u16::from(progress && height > details_height.saturating_add(2));
    let mut art = Rect::default();
    let mut horizontal = false;
    if options.artwork
        && !narrow_mini
        && !mini_lyrics
        && enabled(Component::Artwork, options.view.has_cover())
    {
        let fits_side_by_side = match (options.mini, mini, settings.orientation) {
            (MiniLayout::Horizontal, true, _) | (_, _, Orientation::Horizontal) => width >= 29,
            (_, _, Orientation::Auto) => width >= 33,
            (_, _, Orientation::Vertical) => false,
        };
        if (explicit
            || matches!(options.view, View::Classic | View::Spectrum | View::Mini)
            || settings.orientation == Orientation::Horizontal)
            && fits_side_by_side
        {
            let available = height.saturating_sub(u16::from(progress) + progress_gap);
            art = square(art_width.min(width - gap - 17), available, aspect);
            horizontal = !art.is_empty();
        }
        if art.is_empty() {
            art = square(art_width.min(width), remaining.saturating_sub(2), aspect);
        }
    }
    let art_gap = u16::from(!horizontal && !art.is_empty());
    let progress_gap = progress_gap.min(u16::from(horizontal || remaining > art.height + art_gap));
    let body_height = if horizontal {
        details_height.max(art.height)
    } else {
        art.height + art_gap + details_height
    };
    let used = body_height + u16::from(progress) + progress_gap;
    let panel_height = used + 2 * (edge + padding_y);
    let x_space = screen.width - panel_width;
    let panel_x = screen.x
        + match settings.alignment {
            Alignment::Center => x_space / 2,
            Alignment::Left => 0,
            Alignment::Right => x_space,
        };
    let panel_y = screen.y
        + screen
            .height
            .saturating_sub(panel_height + shortcuts_height + outer_gap)
            / 2;
    let x = panel_x + edge + padding_x;
    let y = panel_y + edge + padding_y;
    let (data_x, data_width, mut row) = if horizontal {
        let width = width - art.width - gap;
        art.x = if options.cover_right {
            x + width + gap
        } else {
            x
        };
        art.y = y + (body_height - art.height) / 2;
        let text_x = if options.cover_right {
            x
        } else {
            x + art.width + gap
        };
        (text_x, width, y + (body_height - details_height) / 2)
    } else {
        if !art.is_empty() {
            art.x = x + (width - art.width) / 2;
            art.y = y;
        }
        (x, width, y + art.height + art_gap)
    };
    let mut next = |present| {
        if present {
            let rect = Rect::new(data_x, row, data_width, 1);
            row += 1;
            rect
        } else {
            Rect::default()
        }
    };
    let heading = next(heading);
    if metadata_gap != 0 {
        next(true);
    }
    let mut result = Layout {
        panel: Rect::new(panel_x, panel_y, panel_width, panel_height),
        border,
        artwork: art,
        horizontal,
        heading,
        title: Rect::default(),
        artist: Rect::default(),
        album: Rect::default(),
        status: Rect::default(),
        volume: Rect::default(),
        player: Rect::default(),
        lyric: Rect::default(),
        progress: if progress {
            Rect::new(x, y + body_height + progress_gap, width, 1)
        } else {
            Rect::default()
        },
        shortcuts: if shortcuts_height == 0 {
            Rect::default()
        } else {
            Rect::new(
                panel_x,
                panel_y + panel_height + outer_gap,
                panel_width,
                shortcuts_height,
            )
        },
    };
    for component in options.order.unwrap_or(&[
        Component::Title,
        Component::Artist,
        Component::Album,
        Component::Status,
        Component::Lyrics,
    ]) {
        match component {
            Component::Title => result.title = next(title),
            Component::Artist => result.artist = next(artist),
            Component::Album => result.album = next(album),
            Component::Status => result.status = next(status),
            Component::Volume => result.volume = next(volume),
            Component::Player => result.player = next(info),
            Component::Lyrics => {
                result.lyric = next(lyrics);
                for _ in 0..lyric_extra {
                    next(true);
                }
                result.lyric.height += lyric_extra;
            }
            Component::Progress => result.progress = next(progress_row),
            Component::Controls => result.shortcuts = next(chart_controls),
            Component::Visualizer | Component::Artwork => {}
        }
    }
    result
}

fn player_width(cols: u16, settings: &Settings, view: View) -> u16 {
    let margin = u16::from(cols >= 48) * settings.density.padding() * 2;
    let usable = cols.saturating_sub(margin);
    let compact = matches!(
        view,
        View::Mini | View::Zen | View::Focus | View::CompactBar
    );
    let allowance = match settings.distribution {
        Distribution::Centered => return cols.min(settings.max_width),
        Distribution::Adaptive if compact => 0,
        Distribution::Adaptive => {
            if cols >= 112 {
                16
            } else {
                8
            }
        }
        Distribution::Expanded if compact => 12,
        Distribution::Expanded => 24,
    };
    usable.min(settings.max_width.saturating_add(allowance))
}

pub fn workspace(screen: Rect, density: Density, distribution: Distribution) -> Rect {
    let margin = u16::from(screen.width >= 44) * density.padding();
    let vertical = u16::from(screen.height >= 20);
    let area = screen.inner(ratatui::layout::Margin::new(margin, vertical));
    let limit = match distribution {
        Distribution::Centered => 100,
        Distribution::Adaptive => 124,
        Distribution::Expanded => 150,
    };
    let width = area.width.min(limit);
    let height = area.height.min(36);
    Rect::new(
        area.x + (area.width - width) / 2,
        area.y + (area.height - height) / 2,
        width,
        height,
    )
}

fn compact(screen: Rect, options: &Options<'_>) -> Layout {
    let width = player_width(screen.width, options.settings, options.view);
    let panel_x = screen.x
        + match options.settings.alignment {
            Alignment::Left => 0,
            Alignment::Center => (screen.width - width) / 2,
            Alignment::Right => screen.width - width,
        };
    let padding = options
        .settings
        .padding_horizontal
        .min(width.saturating_sub(12) / 2);
    let panel_width = width;
    let x = panel_x + padding;
    let width = width - 2 * padding;
    let shortcuts = u16::from(options.shortcuts && screen.height >= 3 && width >= 12);
    let height = screen.height.saturating_sub(shortcuts).min(2);
    let y = screen.y + (screen.height - height - shortcuts) / 2;
    let progress = if options.progress && width >= 24 {
        width / 3
    } else {
        0
    };
    let status = if options.status && height == 2 {
        width / 3
    } else {
        0
    };
    Layout {
        panel: Rect::new(panel_x, y, panel_width, height),
        title: Rect::new(x, y, width - progress, height.min(1)),
        artist: if options.artist && height == 2 {
            Rect::new(x, y + 1, width - status, 1)
        } else {
            Rect::default()
        },
        status: if status > 0 {
            Rect::new(x + width - status, y + 1, status, 1)
        } else {
            Rect::default()
        },
        progress: Rect::new(x + width - progress, y, progress, height.min(1)),
        artwork: Rect::default(),
        heading: Rect::default(),
        album: Rect::default(),
        volume: Rect::default(),
        player: Rect::default(),
        lyric: Rect::default(),
        shortcuts: Rect::new(x, y + height, width, shortcuts),
        horizontal: true,
        border: false,
    }
}

fn square(columns: u16, rows: u16, aspect: f32) -> Rect {
    let rows = rows.min((f32::from(columns) / aspect).floor() as u16);
    let columns = ((f32::from(rows) * aspect).round() as u16).min(columns);
    if rows >= 3 && columns >= 6 {
        Rect::new(0, 0, columns, rows)
    } else {
        Rect::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mini_adapts_without_overlapping_lyrics_or_artwork() {
        let settings = Settings::default();
        let wide = Rect::new(0, 0, 60, 16);
        let narrow = Rect::new(0, 0, 31, 4);
        let auto = calculate(wide, options(&settings, View::Mini, 2.0));
        assert!(auto.horizontal);
        assert!(!auto.artwork.is_empty());

        let compact = calculate(narrow, options(&settings, View::Mini, 2.0));
        assert!(compact.artwork.is_empty());
        assert!(!compact.progress.is_empty());
        assert!(!compact.shortcuts.is_empty());

        let mut mini = options(&settings, View::Mini, 2.0);
        mini.mini = MiniLayout::Lyrics;
        mini.show_lyrics = true;
        let lyrics = calculate(wide, mini);
        assert_eq!(lyrics.lyric.height, 3);
        assert!(lyrics.artwork.is_empty());
        assert!(!lyrics.lyric.intersects(lyrics.progress));
        assert!(!lyrics.lyric.intersects(lyrics.status));
    }

    fn options(settings: &Settings, view: View, cell_aspect: f32) -> Options<'_> {
        Options {
            settings,
            view,
            mini: MiniLayout::Auto,
            borders: true,
            heading: true,
            album: true,
            artist: true,
            status: true,
            progress: true,
            shortcuts: true,
            artwork: true,
            order: None,
            show_lyrics: false,
            cover_right: false,
            cell_aspect,
        }
    }

    #[test]
    fn wide_classic_places_cover_left_and_progress_below_panel_content() {
        let settings = Settings {
            distribution: Distribution::Centered,
            ..Settings::default()
        };
        let g = calculate(
            Rect::new(0, 0, 90, 24),
            options(&settings, View::Classic, 2.0),
        );
        assert!(g.horizontal);
        assert!(g.artwork.right() < g.title.x);
        assert!(g.progress.y >= g.artwork.bottom());
        assert!(g.shortcuts.y >= g.panel.bottom());
        assert_eq!(g.panel.width, 72);
        assert_eq!(g.panel.x, 9);
    }

    #[test]
    fn the_cover_can_move_to_the_right_without_overlapping_text() {
        let settings = Settings::default();
        let mut options = options(&settings, View::Classic, 2.);
        options.cover_right = true;
        let player = calculate(Rect::new(3, 1, 80, 23), options);
        assert!(player.horizontal);
        assert!(player.title.right() < player.artwork.x);
        assert!(player.artwork.right() < player.panel.right());
    }

    #[test]
    fn vertical_and_narrow_classic_place_cover_above_metadata() {
        let mut settings = Settings::default();
        let area = Rect::new(0, 0, 26, 25);
        let g = calculate(area, options(&settings, View::Classic, 2.0));
        assert!(!g.horizontal && !g.artwork.is_empty());
        assert!(g.artwork.bottom() < g.title.y);
        settings.orientation = Orientation::Vertical;
        let g = calculate(
            Rect::new(0, 0, 74, 30),
            options(&settings, View::Classic, 2.0),
        );
        assert!(!g.horizontal && !g.artwork.is_empty());
    }

    #[test]
    fn views_fit_small_wide_and_tall_terminals_without_overlap() {
        let settings = Settings::default();
        for width in 0..84 {
            for height in 0..42 {
                for view in View::ALL {
                    for aspect in [0.7, 1.8, 2.5, 7.0] {
                        let screen = Rect::new(4, 7, width, height);
                        let g = calculate(screen, options(&settings, view, aspect));
                        let areas = [
                            g.heading,
                            g.artwork,
                            g.title,
                            g.artist,
                            g.album,
                            g.progress,
                            g.status,
                            g.shortcuts,
                        ];
                        for (index, r) in areas.iter().enumerate().filter(|(_, r)| !r.is_empty()) {
                            assert!(
                                r.x >= screen.x && r.right() <= screen.right(),
                                "{view:?} {screen:?} {r:?}"
                            );
                            assert!(
                                r.y >= screen.y && r.bottom() <= screen.bottom(),
                                "{view:?} {screen:?} {r:?}"
                            );
                            assert!(
                                areas[index + 1..]
                                    .iter()
                                    .all(|other| other.is_empty() || !r.intersects(*other))
                            );
                        }
                        assert_eq!(g.title.is_empty(), width == 0 || height == 0);
                        if view == View::Mini && (width < 42 || height < 7) {
                            assert!(g.artwork.is_empty());
                        }
                        if !g.artwork.is_empty() {
                            assert!(
                                (g.artwork.width as f32 - g.artwork.height as f32 * aspect).abs()
                                    <= 0.51
                            );
                        }
                    }
                }
            }
        }
    }
}

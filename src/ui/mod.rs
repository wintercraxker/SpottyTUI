pub(crate) mod branding;
pub(crate) mod chrome;
pub mod feedback;
pub mod help;
pub mod icons;
pub(crate) mod progress;
mod shortcuts;

use std::{borrow::Cow, time::Instant};

use ratatui::{
    Frame,
    layout::Rect,
    style::Style,
    text::Line,
    widgets::{Block, BorderType, Borders, Paragraph},
};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

use crate::{
    artwork,
    cli::View,
    config::{Appearance, Border, Progress},
    input::{Action, Bindings},
    layout::Layout,
    player::{Playback, Repeat, State},
    theme::Theme,
};

pub(crate) struct Content<'a> {
    pub appearance: &'a Appearance,
    pub progress: &'a Progress,
    pub keys: &'a Bindings,
    pub view: View,
    pub state: &'a State,
    pub theme: Theme,
    pub now: Instant,
    pub lyric: [Option<&'a str>; 3],
    pub explicit: bool,
}

pub fn player(
    frame: &mut Frame<'_>,
    area: Rect,
    config: &crate::config::Config,
    content: &Content<'_>,
    cell_aspect: f32,
    show_cover: bool,
) -> (Rect, Rect, Vec<(Rect, Action)>) {
    let appearance = content.appearance;
    let view = config.views.get(content.view);
    let snapshot = content.state.snapshot();
    let area = if let Some(limit) = config.views.get(content.view).max_height {
        let height = area.height.min(limit);
        Rect {
            y: area.y + (area.height - height) / 2,
            height,
            ..area
        }
    } else {
        area
    };
    let geometry = crate::layout::calculate(
        area,
        crate::layout::Options {
            settings: &config
                .views
                .get(content.view)
                .layout(&config.layout, content.view),
            view: content.view,
            mini: config.general.mini_layout,
            borders: appearance.show_borders,
            heading: appearance.show_now_playing && snapshot.is_some(),
            artist: content.explicit || appearance.show_artist || snapshot.is_none(),
            album: (content.explicit || appearance.show_album)
                && snapshot
                    .is_some_and(|s| !s.track.album.is_empty() && s.track.album != s.track.title),
            status: (content.explicit || appearance.show_status) && snapshot.is_some(),
            progress: snapshot.is_some()
                && (content.explicit || view.show_progress.unwrap_or(true)),
            shortcuts: appearance.show_shortcuts,
            artwork: show_cover,
            cover_right: config.views.get(content.view).cover_right.unwrap_or(false),
            cell_aspect,
            order: view.components.as_deref(),
            show_lyrics: content.lyric[1].is_some(),
        },
    );
    let hits = draw(frame, &geometry, content);
    let occupied = if geometry.shortcuts.is_empty() {
        geometry.panel
    } else {
        geometry.panel.union(geometry.shortcuts)
    };
    (geometry.artwork, occupied, hits)
}

fn draw(frame: &mut Frame<'_>, layout: &Layout, content: &Content<'_>) -> Vec<(Rect, Action)> {
    let theme = content.theme;
    panel(
        frame,
        layout.panel,
        layout.border,
        content.appearance.border_style,
        theme,
    );
    let style = Style::default();
    let title = style.fg(theme.title).bold();
    let artist = style.fg(theme.artist);
    let album = style.fg(theme.album);
    let center = !layout.horizontal && content.view != View::Mini;
    let snapshot = content.state.snapshot();
    let hits = shortcuts::bar(
        frame,
        layout.shortcuts,
        content.view,
        snapshot,
        content.keys,
        theme,
    );
    let Some(snapshot) = snapshot else {
        let (message, detail) = match content.state {
            State::Loading | State::SettingUp | State::Discovering => {
                ("Connecting…", "Looking for a media player")
            }
            State::Disconnected => (
                "No player connected",
                "Open Spotify or another MPRIS player",
            ),
            State::Error => ("MPRIS unavailable", "Reconnecting automatically"),
            State::Connected(_) => return hits,
        };
        text(frame, layout.title, message, title, center);
        text(frame, layout.artist, detail, artist, center);
        return hits;
    };

    let heading = match content.view {
        View::Classic => "Now Playing",
        View::Mini => "Mini Player",
        View::Focus => "Focus",
        View::Zen => "Zen",
        View::Spectrum => "Spectrum",
        View::CompactBar => "Playback",
    };
    text(
        frame,
        layout.heading,
        heading,
        style.fg(theme.heading).bold(),
        center,
    );
    let track = &snapshot.track;
    let track_title = if track.title.is_empty() {
        "No track"
    } else {
        &track.title
    };
    let (label, icon) = match snapshot.playback {
        Playback::Playing => ("Playing", "▶"),
        Playback::Paused => ("Paused", "Ⅱ"),
        Playback::Stopped => ("Stopped", "■"),
        Playback::Unknown => ("Connected", "•"),
    };
    if content.view == View::CompactBar {
        let indicator = if content.appearance.show_icons {
            icon
        } else {
            label
        };
        let title_line = format!("{indicator}  {track_title}");
        text(frame, layout.title, &title_line, title, false);
    } else {
        text(frame, layout.title, track_title, title, center);
    }
    text(frame, layout.artist, &track.artist, artist, center);
    text(frame, layout.album, &track.album, album, center);
    if !layout.progress.is_empty() {
        let line = progress::line(
            snapshot.position(content.now),
            track.duration_us,
            layout.progress.width,
            style.fg(theme.progress),
            style.fg(theme.progress_empty),
            style.fg(theme.artist),
            content.progress,
        );
        frame.render_widget(Paragraph::new(line), layout.progress);
    }
    if !layout.volume.is_empty()
        && let Some(volume) = snapshot.volume
    {
        let label = if volume == 0. {
            "Muted".into()
        } else {
            format!("Volume {:.0}%", volume * 100.)
        };
        text(frame, layout.volume, &label, style.fg(theme.status), center);
    }
    text(frame, layout.player, &snapshot.player, artist, center);
    if !layout.lyric.is_empty() {
        let (first, last) = match layout.lyric.height {
            1 => (1, 2),
            2 => (1, 3),
            _ => (0, 3),
        };
        for (offset, line) in content.lyric[first..last].iter().enumerate() {
            if let Some(line) = line {
                let active = first + offset == 1;
                let ink = if active {
                    style.fg(theme.lyric_active).bold()
                } else {
                    style.fg(theme.lyric_inactive)
                };
                let line = line.lines().next().unwrap_or_default();
                text(
                    frame,
                    Rect::new(
                        layout.lyric.x,
                        layout.lyric.y + offset as u16,
                        layout.lyric.width,
                        1,
                    ),
                    line,
                    ink,
                    center,
                );
            }
        }
    }
    if layout.status.is_empty() {
        return hits;
    }
    let mut status = if content.appearance.show_icons {
        format!("{icon} {label}")
    } else {
        label.to_owned()
    };
    if !content.explicit
        && content.appearance.show_volume
        && let Some(volume) = snapshot.volume
    {
        let volume = if volume == 0. {
            " · Muted".into()
        } else {
            format!(" · Vol {:.0}%", volume * 100.0)
        };
        if status.width() + volume.width() <= usize::from(layout.status.width) {
            status.push_str(&volume);
        }
    }
    for option in [
        snapshot
            .shuffle
            .filter(|enabled| *enabled)
            .map(|_| " · Shuffle"),
        snapshot.repeat.and_then(|repeat| match repeat {
            Repeat::Track => Some(" · Repeat track"),
            Repeat::Playlist => Some(" · Repeat queue"),
            _ => None,
        }),
    ]
    .into_iter()
    .flatten()
    {
        if status.width() + option.width() <= usize::from(layout.status.width) {
            status.push_str(option);
        }
    }
    let player = format!(" · {}", snapshot.player);
    if !content.explicit && status.width() + player.width() <= usize::from(layout.status.width) {
        status.push_str(&player);
    }
    text(
        frame,
        layout.status,
        &status,
        style.fg(theme.status),
        center,
    );
    hits
}

pub(crate) fn cover_placeholder(
    frame: &mut Frame<'_>,
    area: Rect,
    status: artwork::Status,
    theme: Theme,
) {
    if area.is_empty() {
        return;
    }
    frame.render_widget(
        Block::new().style(Style::default().bg(theme.background)),
        area,
    );
    let mark = if status == artwork::Status::Loading {
        "···"
    } else {
        "♪"
    };
    let y = area.height.saturating_sub(2) / 2;
    text(
        frame,
        branding::line_at(area, y),
        mark,
        Style::default().fg(theme.accent).bold(),
        true,
    );
    if area.height >= 5 && area.width >= 12 {
        let label = if status == artwork::Status::Loading {
            "Loading"
        } else {
            "No artwork"
        };
        text(
            frame,
            branding::line_at(area, y + 1),
            label,
            Style::default().fg(theme.artist),
            true,
        );
    }
}

pub fn panel(frame: &mut Frame<'_>, area: Rect, border: bool, border_style: Border, theme: Theme) {
    let mut panel = Block::new().style(Style::default().bg(theme.background));
    if border {
        let kind = match border_style {
            Border::Rounded => BorderType::Rounded,
            Border::Plain => BorderType::Plain,
            Border::Double => BorderType::Double,
            Border::Thick => BorderType::Thick,
        };
        panel = panel
            .borders(Borders::ALL)
            .border_type(kind)
            .border_style(Style::default().fg(theme.border));
    }
    frame.render_widget(panel, area);
}

pub(crate) fn text(frame: &mut Frame<'_>, area: Rect, value: &str, style: Style, centered: bool) {
    if !area.is_empty() {
        let line = Paragraph::new(Line::styled(
            ellipsize(value, usize::from(area.width)),
            style,
        ));
        frame.render_widget(if centered { line.centered() } else { line }, area);
    }
}

pub(crate) fn ellipsize(value: &str, width: usize) -> Cow<'_, str> {
    if value.width() <= width {
        return Cow::Borrowed(value);
    }
    if width == 0 {
        return Cow::Borrowed("");
    }
    let mut used = 0;
    let mut end = 0;
    for (offset, cluster) in value.grapheme_indices(true) {
        let size = cluster.width();
        if used + size >= width {
            break;
        }
        used += size;
        end = offset + cluster.len();
    }
    Cow::Owned(format!("{}…", value[..end].trim_end()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_fits_without_splitting_graphemes() {
        assert_eq!(ellipsize("abcd", 1), "…");
        assert_eq!(ellipsize("界abc", 3), "界…");
        assert_eq!(ellipsize("a\u{0301}bc", 2), "a\u{0301}…");
        assert_eq!(ellipsize("👩‍🚀abcd", 3), "👩‍🚀…");
    }
}

use ratatui::{
    style::Style,
    text::{Line, Span},
};

use crate::config::{Alignment, Progress, ProgressStyle};

pub fn line(
    position: i64,
    duration: Option<i64>,
    width: u16,
    accent: Style,
    faded: Style,
    labels: Style,
    options: &Progress,
) -> Line<'static> {
    let alignment = match options.alignment {
        Alignment::Center => ratatui::layout::Alignment::Center,
        Alignment::Left => ratatui::layout::Alignment::Left,
        Alignment::Right => ratatui::layout::Alignment::Right,
    };
    let width =
        ((u32::from(width) * u32::from(options.width_percent) / 100) as u16).max(width.min(5));
    let left = options.show_elapsed.then(|| format_time(position));
    let mut right = options
        .show_duration
        .then(|| duration.map_or_else(|| "--:--".into(), format_time));
    if let Some(total) = duration.filter(|total| *total > 0) {
        for suffix in [
            options
                .show_remaining
                .then(|| format!("-{}", format_time(total.saturating_sub(position.max(0))))),
            options.show_percent.then(|| {
                format!(
                    "{}%",
                    i128::from(position.clamp(0, total)) * 100 / i128::from(total)
                )
            }),
        ]
        .into_iter()
        .flatten()
        {
            if let Some(text) = &mut right {
                if usize::from(width) >= text.len() + suffix.len() + 14 {
                    text.push(' ');
                    text.push_str(&suffix);
                }
            } else {
                right = Some(suffix);
            }
        }
    }
    let accent = options
        .color
        .as_deref()
        .and_then(|value| crate::theme::parse_hex(value).ok())
        .map_or(accent, |color| accent.fg(color));
    let width = usize::from(width);
    let time_width =
        left.as_ref().map_or(0, |s| s.len() + 1) + right.as_ref().map_or(0, |s| s.len() + 1);
    let slots = width.saturating_sub(time_width);
    if slots < 2 {
        let compact = match (&left, &right) {
            (Some(left), Some(right)) if left.len() + right.len() < width => {
                format!("{left}/{right}")
            }
            (Some(time), _) | (_, Some(time)) => time.chars().take(width).collect(),
            _ => String::new(),
        };
        return Line::styled(compact, labels).alignment(alignment);
    }
    let (fill, empty, marker) = match options.style {
        ProgressStyle::Solid => match options.weight {
            0 => ("─", "┄", None),
            2 => ("═", "─", None),
            _ => ("━", "─", None),
        },
        ProgressStyle::Thin => ("─", "┄", None),
        ProgressStyle::Blocks => ("█", "░", None),
        ProgressStyle::Line => ("─", "─", Some("●")),
        ProgressStyle::Segmented => ("▰", "▱", None),
        ProgressStyle::Dotted => ("●", "·", None),
    };
    let fill = options.filled.as_deref().unwrap_or(fill);
    let empty = options.empty.as_deref().unwrap_or(empty);
    let marker = options.marker.as_deref().or(marker);
    let mut spans = Vec::with_capacity(5);
    if let Some(left) = left {
        spans.push(Span::styled(format!("{left} "), labels));
    }
    let marker = marker.filter(|_| duration.is_some_and(|value| value > 0));
    let end = slots - usize::from(marker.is_some());
    let filled = duration.filter(|&value| value > 0).map_or(0, |value| {
        ((i128::from(position.clamp(0, value)) * end as i128 + i128::from(value / 2))
            / i128::from(value)) as usize
    });
    spans.push(Span::styled(fill.repeat(filled), accent));
    if let Some(marker) = marker {
        spans.push(Span::styled(marker.to_owned(), accent));
    }
    spans.push(Span::styled(empty.repeat(end - filled), faded));
    if let Some(right) = right {
        spans.push(Span::styled(format!(" {right}"), labels));
    }
    Line::from(spans).alignment(alignment)
}

fn format_time(micros: i64) -> String {
    let seconds = micros.max(0) / 1_000_000;
    if seconds >= 3600 {
        format!(
            "{}:{:02}:{:02}",
            seconds / 3600,
            seconds / 60 % 60,
            seconds % 60
        )
    } else {
        format!("{:02}:{:02}", seconds / 60, seconds % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_handles_unknown_length_negative_position_and_long_tracks() {
        let style = Style::default();
        let options = Progress::default();
        let unknown = line(-1, None, 24, style, style, style, &options);
        assert_eq!(unknown.width(), 24);
        assert!(unknown.to_string().starts_with("00:00 "));
        assert!(unknown.to_string().ends_with(" --:--"));
        assert_eq!(format_time(3_661_000_000), "1:01:01");
        assert_eq!(
            line(i64::MAX, Some(10), 28, style, style, style, &options).width(),
            28
        );
    }
}

#[cfg(test)]
mod style_tests {
    use super::*;

    #[test]
    fn segmented_uses_custom_single_cell_glyphs() {
        let cfg = crate::config::Config::parse("[progress]\nstyle='segmented'\nfilled='='\nempty='-'\nmarker='|'\nshow_elapsed=false\nshow_duration=false").unwrap();
        let style = Style::default();
        let bar = line(5, Some(10), 9, style, style, style, &cfg.progress);
        assert_eq!(bar.to_string(), "====|----");
        assert!(crate::config::Config::parse("[progress]\nfilled='🪐'").is_err());
    }

    #[test]
    fn styles_fill_the_available_width_without_time_labels() {
        for (style, expected) in [
            (ProgressStyle::Solid, "━"),
            (ProgressStyle::Thin, "┄"),
            (ProgressStyle::Blocks, "█"),
            (ProgressStyle::Line, "●"),
            (ProgressStyle::Segmented, "▰"),
            (ProgressStyle::Dotted, "·"),
        ] {
            let options = Progress {
                style,
                show_elapsed: false,
                show_duration: false,
                ..Progress::default()
            };
            let line = line(
                5,
                Some(10),
                9,
                Style::default(),
                Style::default(),
                Style::default(),
                &options,
            );
            assert_eq!(line.width(), 9);
            assert!(line.to_string().contains(expected));
        }
    }

    #[test]
    fn progress_alignment_applies_to_a_shortened_bar() {
        let options = Progress {
            width_percent: 50,
            alignment: Alignment::Right,
            ..Progress::default()
        };
        let style = Style::default();
        let result = line(10, Some(20), 40, style, style, style, &options);
        assert_eq!(result.width(), 20);
        assert_eq!(result.alignment, Some(ratatui::layout::Alignment::Right));
    }
}

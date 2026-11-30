use chrono::{Datelike, Days, Local, NaiveDate};
use ratatui::{
    Frame,
    layout::Rect,
    style::Style,
    text::{Line, Span},
    widgets::{Block, Paragraph},
};

use super::{
    Launcher, Preview,
    screens::{below, items, row},
    tools::{ToolView, duration},
};
use crate::{
    config::Config,
    history::{Summary, Tracking},
    player::Playback,
    theme::{self, Theme},
    ui::{self, chrome, feedback::Kind},
};

const LOCAL_SECTIONS: &[&str] = &[
    "Overview",
    "Tracks",
    "Artists",
    "Albums",
    "Activity",
    "History",
    "Most played",
    "Saved",
];

impl Launcher {
    pub(super) fn insight_navigation(
        &self,
        frame: &mut Frame<'_>,
        area: Rect,
        sections: &[&str],
        color: Theme,
    ) -> Rect {
        use unicode_width::UnicodeWidthStr;

        let remote = self.tool_tab == 6;
        let selected = if remote {
            self.lastfm_tab
        } else {
            self.tool_tab - usize::from(self.tool_tab >= 7)
        };
        let period = if remote {
            self.lastfm_period.label()
        } else {
            self.history_period.label()
        };
        let muted = Style::default().fg(color.artist);
        let inactive = Style::default().fg(color.title);
        let active = chrome::selection(color);
        let line = Line::from(vec![
            Span::styled(
                if remote { "  Local  " } else { " › Local " },
                if remote { inactive } else { active },
            ),
            Span::raw(" "),
            Span::styled(
                if remote {
                    " › Last.fm "
                } else {
                    "  Last.fm  "
                },
                if remote { active } else { inactive },
            ),
        ]);
        frame.render_widget(Paragraph::new(line), row(area, 0));
        let period = format!(" {period} ▾ ");
        let period_width = period.width() as u16;
        let inline_period = area.width >= 23 + period_width;
        if inline_period {
            ui::text(
                frame,
                Rect {
                    x: area.right() - period_width,
                    width: period_width,
                    ..row(area, 0)
                },
                &period,
                active,
                false,
            );
        } else {
            ui::text(frame, row(area, 2), &period, active, false);
        }

        let full_width: usize = sections.iter().map(|name| name.width() + 3).sum();
        let tabs = if full_width <= usize::from(area.width) {
            Line::from(
                sections
                    .iter()
                    .enumerate()
                    .map(|(i, name)| {
                        Span::styled(
                            if i == selected {
                                format!(" › {name} ")
                            } else {
                                format!("  {name} ")
                            },
                            if i == selected { active } else { muted },
                        )
                    })
                    .collect::<Vec<_>>(),
            )
        } else {
            Line::from(vec![
                Span::styled(format!(" ‹  {}  › ", sections[selected]), active),
                Span::styled(format!("  {} / {}", selected + 1, sections.len()), muted),
            ])
        };
        frame.render_widget(Paragraph::new(tabs), row(area, 1));
        below(
            area,
            if !inline_period || area.height >= 8 {
                3
            } else {
                2
            },
        )
    }

    pub(super) fn history_hints<'a>(
        &self,
        config: &'a Config,
        help: bool,
    ) -> Vec<(&'a str, &'static str)> {
        use crate::input::HistoryAction::*;
        let key = |action| config.keybindings.history_key(action);
        let remote = self.tool_tab == 6;
        let mut actions = vec![
            if remote {
                (key(Local), if help { "Switch to Local" } else { "Local" })
            } else {
                (
                    key(LastFm),
                    if help { "Switch to Last.fm" } else { "Last.fm" },
                )
            },
            (key(Period), if help { "Change period" } else { "Period" }),
            (
                key(NextSection),
                if help { "Next section" } else { "Section" },
            ),
        ];
        if remote {
            actions.push(if self.lastfm_tab == 4 {
                (key(RefreshActivity), "Refresh weekly activity")
            } else {
                (key(LastFm), "Refresh")
            });
            if matches!(self.lastfm_tab, 1..=3 | 5) {
                actions.extend([
                    (key(PreviousPage), "Prev page"),
                    (key(NextPage), "Next page"),
                ]);
            }
            if help {
                actions.push((key(LastFmSettings), "Last.fm settings"));
            }
        } else {
            actions.extend([
                (
                    key(TrackingMode),
                    if help { "Cycle tracking mode" } else { "Mode" },
                ),
                (
                    key(ToggleTracking),
                    if help {
                        match config.history.tracking() {
                            Tracking::Automatic => "Disable tracking",
                            Tracking::Manual => "Start / pause manual tracking",
                            Tracking::Disabled => "Enable automatic tracking",
                        }
                    } else {
                        "Tracking"
                    },
                ),
            ]);
            if self.tool_tab == 4 {
                actions.extend([("↑↓", "Select date"), ("←→", "Select hour")]);
            }
            if help {
                actions.extend([
                    (key(Export), "Export history"),
                    (key(Delete), "Delete history"),
                ]);
            }
        }
        if help {
            actions.push((key(PreviousSection), "Previous section"));
        }
        actions
    }
}

pub(super) struct MetricTile<'a> {
    pub label: &'a str,
    pub value: &'a str,
    pub emphasis: bool,
}

impl MetricTile<'_> {
    pub fn draw(self, frame: &mut Frame<'_>, area: Rect, theme: Theme) {
        let ink = if self.emphasis {
            theme.accent
        } else {
            theme.title
        };
        ui::text(
            frame,
            row(area, 0),
            self.value,
            Style::default().fg(ink).bold(),
            false,
        );
        ui::text(
            frame,
            row(area, 1),
            self.label,
            Style::default().fg(theme.artist),
            false,
        );
    }
}

fn columns(area: Rect, gap: u16) -> (Rect, Rect) {
    let width = (area.width - gap) / 2;
    (
        Rect { width, ..area },
        Rect::new(
            area.x + width + gap,
            area.y,
            area.width - width - gap,
            area.height,
        ),
    )
}

pub(super) fn tracking_status(
    frame: &mut Frame<'_>,
    area: Rect,
    cfg: &Config,
    preview: &Preview<'_>,
    data: &ToolView<'_>,
    color: Theme,
) {
    let muted = Style::default().fg(color.artist);
    let live = preview
        .state
        .snapshot()
        .is_some_and(|player| player.playback == Playback::Playing)
        && data.history_writer;
    let mode = cfg.history.tracking();
    let (tracking, glyph, kind) = match (mode, data.recording && live) {
        (Tracking::Disabled, _) => ("Tracking disabled", "○ ", Kind::Information),
        (_, true) => ("Tracking active", "● ", Kind::Success),
        _ => ("Tracking inactive", "◌ ", Kind::Warning),
    };
    let mode_label = match mode {
        Tracking::Automatic => "Automatic",
        Tracking::Manual => "Manual",
        Tracking::Disabled => "Disabled",
    };
    let line = Line::from(vec![
        Span::styled(
            glyph,
            Style::default().fg(if mode == Tracking::Disabled {
                color.artist
            } else {
                kind.ink(color)
            }),
        ),
        Span::styled(tracking, Style::default().fg(color.title).bold()),
        Span::styled("    Mode: ", muted),
        Span::styled(mode_label, Style::default().fg(color.title)),
    ]);
    frame.render_widget(Paragraph::new(line), area);
}

impl Launcher {
    pub(super) fn local_history(
        &self,
        frame: &mut Frame<'_>,
        area: Rect,
        data: &ToolView<'_>,
        color: Theme,
    ) {
        let body = self.insight_navigation(frame, area, LOCAL_SECTIONS, color);
        let report = data.history.get(self.history_period);
        let days = self.history_period.days().unwrap_or(364) + 1;
        let muted = Style::default().fg(color.artist);
        if self.tool_tab == 8 {
            if data.favorites.is_empty() {
                chrome::heading(frame, row(body, 0), "No saved songs", color);
                ui::text(
                    frame,
                    row(body, 2),
                    "Run Toggle song favorite in Command Palette during playback.",
                    muted,
                    false,
                );
            } else {
                items(frame, body, data.favorites, self.selected, true, color);
            }
            return;
        }
        if report.total_ms == 0 && self.tool_tab != 4 {
            chrome::heading(
                frame,
                row(body, 0),
                "No listening activity in this period",
                color,
            );
            ui::text(
                frame,
                row(body, 2),
                "Only playback metadata and observed listening time are saved to this device.",
                muted,
                false,
            );
            return;
        }
        match self.tool_tab {
            0 => overview(frame, body, report, days, color),
            1..=3 | 7 => {
                let (values, title) = match self.tool_tab {
                    1 => (&report.tracks, "Listening time by track"),
                    2 => (&report.artists, "Listening time by artist"),
                    3 => (&report.albums, "Listening time by album"),
                    _ => (&report.favorites, "Recorded starts by track"),
                };
                chrome::heading(frame, row(body, 0), title, color);
                rankings(
                    frame,
                    below(body, 2),
                    values,
                    Some(self.selected),
                    self.tool_tab == 7,
                    color,
                );
            }
            4 => {
                let side = body.width >= 68;
                let (calendar, clock) = if side {
                    columns(body, 4)
                } else {
                    {
                        let height =
                            body.height
                                .min(if days <= 7 || body.height < 19 { 6 } else { 12 });
                        (Rect { height, ..body }, below(body, height))
                    }
                };
                calendar_chart(frame, calendar, report, days, Some(self.selected), color);
                HourlyBarChart {
                    report,
                    selected: Some(self.history_hour),
                }
                .draw(frame, clock, color);
            }
            _ => {
                chrome::heading(frame, row(body, 0), "Recent listening", color);
                let lines: Vec<_> = report
                    .recent
                    .iter()
                    .map(|entry| {
                        let date = entry.date.get(..10).unwrap_or(&entry.date);
                        format!(
                            "{date}   {:>8}   {} · {}",
                            duration(entry.listened_ms),
                            entry.title,
                            entry.artist
                        )
                    })
                    .collect();
                items(
                    frame,
                    below(body, 2),
                    &lines,
                    self.selected.min(lines.len().saturating_sub(1)),
                    true,
                    color,
                );
            }
        }
    }
}

fn day_count(days: u32) -> String {
    format!("{days} {}", if days == 1 { "day" } else { "days" })
}

fn overview(frame: &mut Frame<'_>, area: Rect, report: &Summary, days: u64, color: Theme) {
    if area.height < 6 {
        ui::text(
            frame,
            row(area, 0),
            &format!(
                "{} listened · {} recorded starts",
                duration(report.total_ms),
                report.starts
            ),
            Style::default().fg(color.title).bold(),
            false,
        );
        return;
    }
    let values = [
        ("Listening time", duration(report.total_ms)),
        ("Recorded starts", report.starts.to_string()),
        ("Current streak", day_count(report.streak)),
        ("Unique tracks", report.unique_tracks.to_string()),
        ("Unique artists", report.unique_artists.to_string()),
        ("Unique albums", report.unique_albums.to_string()),
        (
            "Listening sessions",
            report
                .sessions
                .map_or_else(|| "—".into(), |n| n.to_string()),
        ),
    ];
    let count = match area.width {
        92.. => 4,
        58.. => 3,
        36.. => 2,
        _ => 1,
    };
    let step = if area.height >= 22 && count > 1 { 3 } else { 2 };
    let width = (area.width / count).min(26);
    for (i, (label, value)) in values.iter().enumerate() {
        let i = i as u16;
        MetricTile {
            label,
            value,
            emphasis: i == 0,
        }
        .draw(
            frame,
            Rect {
                x: area.x + (i % count) * width,
                width: width.saturating_sub(2),
                ..below(area, (i / count) * step)
            },
            color,
        );
    }
    let body = below(area, (values.len() as u16).div_ceil(count) * step + 1);
    if body.is_empty() {
        return;
    }
    let (artists, chart) = if area.width >= 72 {
        columns(body, 4)
    } else {
        (body, below(body, 6))
    };
    chrome::heading(frame, row(artists, 0), "Top artists", color);
    let ranking_area = below(artists, 2);
    rankings(
        frame,
        Rect {
            height: ranking_area.height.min(4),
            ..ranking_area
        },
        &report.artists,
        None,
        false,
        color,
    );
    let detail_start = ranking_area.height.min(report.artists.len().min(4) as u16) + 3;
    let (details, tracks) = if body.width >= 72 {
        let detail = below(artists, detail_start);
        if detail.height >= 9 && report.tracks.len() >= 2 {
            let tracks = Rect {
                height: 5,
                ..detail
            };
            (below(detail, 6), Some(tracks))
        } else if chart.height >= 15 && report.tracks.len() >= 2 {
            (detail, Some(below(chart, 12)))
        } else {
            (detail, None)
        }
    } else {
        (below(artists, detail_start), None)
    };
    if let Some(tracks) = tracks {
        chrome::heading(frame, row(tracks, 0), "Top tracks", color);
        let rows = below(tracks, 1);
        rankings(
            frame,
            Rect {
                height: rows.height.min(3),
                ..rows
            },
            &report.tracks,
            None,
            false,
            color,
        );
    }
    chrome::heading(frame, row(details, 0), "Listening details", color);
    let muted = Style::default().fg(color.artist);
    let streak = format!("Best streak  {}", day_count(report.longest_streak));
    ui::text(frame, row(details, 1), &streak, muted, false);
    if let Some(average) = report.average_session_ms {
        ui::text(
            frame,
            row(details, 2),
            &format!("Average session  {}", duration(average)),
            muted,
            false,
        );
    }
    if let Some(events) = &report.events {
        ui::text(
            frame,
            row(details, 3),
            &format!(
                "{} completed · {} skipped",
                events.completed, events.skipped
            ),
            muted,
            false,
        );
        ui::text(
            frame,
            row(details, 4),
            &format!("{} pauses · {} resumes", events.paused, events.resumed),
            muted,
            false,
        );
    }
    if let Some(hour) = report.peak_hour {
        let day = report.peak_day.map_or_else(String::new, |day| {
            format!(" · Peak day {}", day.format("%b %d"))
        });
        ui::text(
            frame,
            row(details, 6),
            &format!("Peak hour {hour:02}:00{day}"),
            muted,
            false,
        );
    }
    if let Some(previous) = report.previous_ms {
        ui::text(
            frame,
            row(details, 5),
            &format!("Previous period  {}", duration(previous)),
            muted,
            false,
        );
    }
    if area.width >= 72 {
        calendar_chart(frame, chart, report, days, None, color);
    }
}

fn rankings(
    frame: &mut Frame<'_>,
    area: Rect,
    values: &[(String, u64)],
    selected: Option<usize>,
    plays: bool,
    color: Theme,
) {
    let max = values.first().map_or(1, |(_, n)| (*n).max(1));
    let selected = selected.map(|i| i.min(values.len().saturating_sub(1)));
    let start = selected
        .unwrap_or(0)
        .saturating_sub(area.height.saturating_sub(1) as usize);
    for (i, (name, n)) in values
        .iter()
        .enumerate()
        .skip(start)
        .take(area.height as usize)
    {
        let line = row(area, (i - start) as u16);
        let is_selected = selected == Some(i);
        let style = if is_selected {
            chrome::selection(color)
        } else {
            Style::default().fg(color.title)
        };
        if is_selected {
            frame.render_widget(Block::new().style(style), line);
        }
        let value = if plays { n.to_string() } else { duration(*n) };
        let bar = if line.width >= 47 { line.width / 4 } else { 0 };
        let count = if line.width >= 26 { 11 } else { 0 };
        let label = Rect {
            width: line.width.saturating_sub(bar + count),
            ..line
        };
        let (main, secondary) = name.split_once(" · ").unwrap_or((name, ""));
        let formatted = format!(
            "{} {:02} {main}",
            if is_selected { "›" } else { " " },
            i + 1
        );
        let fitted = ui::ellipsize(&formatted, label.width as usize);
        let remaining = usize::from(label.width)
            .saturating_sub(unicode_width::UnicodeWidthStr::width(fitted.as_ref()));
        let line_text = Line::from(vec![
            Span::styled(fitted, style),
            Span::styled(
                if secondary.is_empty() {
                    String::new()
                } else {
                    ui::ellipsize(&format!(" · {secondary}"), remaining).into_owned()
                },
                style.fg(color.artist),
            ),
        ]);
        frame.render_widget(Paragraph::new(line_text), label);
        frame.render_widget(
            Paragraph::new(value).right_aligned().style(style),
            Rect {
                x: label.right(),
                width: count.saturating_sub(1),
                ..line
            },
        );
        proportional(
            frame,
            Rect {
                x: line.right() - bar,
                width: bar,
                ..line
            },
            *n,
            max,
            color,
        );
    }
}

pub(super) fn proportional(
    frame: &mut Frame<'_>,
    area: Rect,
    value: u64,
    maximum: u64,
    color: Theme,
) {
    let filled = (u128::from(value) * u128::from(area.width))
        .div_ceil(u128::from(maximum.max(1)))
        .min(u128::from(area.width)) as u16;
    for x in 0..area.width {
        let ink = if x < filled {
            theme::blend_color(
                color.visualizer,
                color.title,
                0.26 * f32::from(x) / f32::from(area.width),
            )
        } else {
            color.progress_empty
        };
        frame.buffer_mut()[(area.x + x, area.y)]
            .set_symbol(if x < filled { "━" } else { "─" })
            .set_fg(ink);
    }
}

#[derive(Debug)]
struct CalendarWindow {
    from: NaiveDate,
    through: NaiveDate,
    start_week: NaiveDate,
    weeks: u16,
}

fn calendar_window(
    today: NaiveDate,
    days: u64,
    capacity: u16,
    selected: NaiveDate,
) -> CalendarWindow {
    let monday = |day: NaiveDate| day - Days::new(day.weekday().num_days_from_monday().into());
    let from = today - Days::new(days.saturating_sub(1));
    let first = monday(from);
    let last = monday(today);
    let weeks = capacity
        .max(1)
        .min(((last - first).num_days() / 7 + 1) as u16);
    let span = Days::new(u64::from(weeks - 1) * 7);
    let start_week =
        (monday(selected) - Days::new(u64::from(weeks / 2) * 7)).clamp(first, last - span);
    let through = today.min(start_week + span + Days::new(6));
    CalendarWindow {
        from,
        through,
        start_week,
        weeks,
    }
}

fn day_ink(
    value: Option<u64>,
    maximum: u64,
    color: Theme,
) -> (&'static str, ratatui::style::Color) {
    match value {
        None => ("·", color.artist),
        Some(0) => ("□", color.artist),
        Some(ms) => {
            let level = ((ms as f64 / maximum.max(1) as f64).sqrt() * 4.)
                .ceil()
                .clamp(1., 4.) as usize;
            (
                ["░", "▒", "▓", "█"][level - 1],
                theme::blend_color(color.artist, color.accent, level as f32 / 4.),
            )
        }
    }
}

fn calendar_chart(
    frame: &mut Frame<'_>,
    area: Rect,
    report: &Summary,
    days: u64,
    selected: Option<usize>,
    color: Theme,
) {
    chrome::heading(frame, row(area, 0), "Activity calendar", color);
    if area.width < 11 || area.height < 4 {
        return;
    }
    let today = Local::now().date_naive();
    let selected = selected.map(|i| today - Days::new((i as u64).min(days.saturating_sub(1))));
    let value_at = |date: NaiveDate| {
        report
            .activity
            .binary_search_by_key(&date, |(day, _)| *day)
            .ok()
            .map(|i| report.activity[i].1)
    };
    let maximum = report.activity.iter().map(|(_, ms)| *ms).max().unwrap_or(1);
    let muted = Style::default().fg(color.artist);
    let swatch = |date| {
        let (glyph, ink) = day_ink(value_at(date), maximum, color);
        let style = if selected == Some(date) {
            chrome::selection(color).underlined()
        } else {
            Style::default().fg(ink)
        };
        (glyph, style)
    };
    let detail = selected.map(|date| {
        let value = value_at(date).map_or_else(|| "No log for this day".into(), duration);
        format!("{} · {value}", date.format("%a %d %b"))
    });
    let legend = "· Unknown   □ Zero   ░▒▓█ More listening";
    let mut note_row = 4;
    if days <= 7 || area.height < 10 {
        let visible = days.min(u64::from((area.width / 4).clamp(1, 7)));
        let left = today - Days::new(days - 1);
        let start = (selected.unwrap_or(today) - Days::new(visible / 2))
            .clamp(left, today - Days::new(visible - 1));
        for offset in 0..visible {
            let date = start + Days::new(offset);
            let (glyph, style) = swatch(date);
            let x = area.x + offset as u16 * 4;
            ui::text(
                frame,
                Rect::new(x, area.y + 1, 3, 1),
                &date.format("%a").to_string(),
                muted,
                false,
            );
            ui::text(
                frame,
                Rect::new(x, area.y + 2, 3, 1),
                &format!("{glyph}{}", date.format("%d")),
                style,
                false,
            );
        }
        if days > visible {
            ui::text(
                frame,
                row(area, 3),
                &format!(
                    "{}–{} · {} days",
                    start.format("%d %b"),
                    (start + Days::new(visible - 1)).format("%d %b"),
                    days
                ),
                muted,
                false,
            );
        } else {
            note_row = 3;
        }
    } else {
        let stride = if days <= 31 && area.width >= 34 { 5 } else { 2 };
        let capacity = ((area.width - 5) / stride).clamp(1, 52);
        let window = calendar_window(today, days, capacity, selected.unwrap_or(today));
        for (i, day) in ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]
            .into_iter()
            .enumerate()
        {
            ui::text(
                frame,
                Rect {
                    width: 3,
                    ..row(area, 2 + i as u16)
                },
                day,
                muted,
                false,
            );
        }
        let mut last_month = None;
        let mut label_end = 0;
        for col in 0..window.weeks {
            let week = window.start_week + Days::new(u64::from(col) * 7);
            let x = area.x + 5 + col * stride;
            let first = week.max(window.from);
            let last = (week + Days::new(6)).min(window.through);
            for date in [first, last] {
                if last_month == Some(date.month()) || x < label_end || x + 3 > area.right() {
                    continue;
                }
                ui::text(
                    frame,
                    Rect::new(x, area.y + 1, 3, 1),
                    &date.format("%b").to_string(),
                    muted,
                    false,
                );
                last_month = Some(date.month());
                label_end = x + 4;
            }
            for day in 0..7 {
                let date = week + Days::new(day);
                if date < window.from || date > window.through {
                    continue;
                }
                let (glyph, style) = swatch(date);
                if stride == 5 {
                    ui::text(
                        frame,
                        Rect::new(x, area.y + 2 + day as u16, 4, 1),
                        &format!("{glyph} {}", date.format("%d")),
                        style,
                        false,
                    );
                } else {
                    frame.buffer_mut()[(x, area.y + 2 + day as u16)]
                        .set_symbol(glyph)
                        .set_style(style);
                }
            }
        }
        note_row = 9;
    }
    ui::text(
        frame,
        row(area, note_row),
        detail.as_deref().unwrap_or(legend),
        muted,
        false,
    );
    if detail.is_some() {
        ui::text(frame, row(area, note_row + 1), legend, muted, false);
    }
}

struct HourlyBarChart<'a> {
    report: &'a Summary,
    selected: Option<usize>,
}

impl HourlyBarChart<'_> {
    fn draw(self, frame: &mut Frame<'_>, area: Rect, theme: Theme) {
        chrome::heading(frame, row(area, 0), "Listening by hour", theme);
        if area.height < 5 || area.width < 24 {
            return;
        }
        let muted = Style::default().fg(theme.artist);
        let selected = self.selected.filter(|hour| *hour < 24);
        let stride = if area.width >= 56 { 2 } else { 1 };
        let axis = if area.width >= 35 { 8 } else { 0 };
        let maximum = self.report.hours.iter().copied().max().unwrap_or_default();
        let height = area.height.saturating_sub(4).min(9);
        let chart = Rect::new(area.x + axis, area.y + 1, 24 * stride, height);
        let total_steps = u128::from(height) * 8;
        if axis > 0 {
            for (i, value) in [(0, maximum), (height / 2, maximum / 2)] {
                if i == 0 || height >= 4 {
                    ui::text(
                        frame,
                        Rect {
                            width: axis - 1,
                            ..row(area, i + 1)
                        },
                        &duration(value),
                        muted,
                        false,
                    );
                }
            }
        }
        const LEVELS: [&str; 9] = [" ", "▁", "▂", "▃", "▄", "▅", "▆", "▇", "█"];
        for (hour, value) in self.report.hours.iter().copied().enumerate() {
            let x = chart.x + hour as u16 * stride;
            let active = selected == Some(hour);
            let steps = (u128::from(value) * total_steps).div_ceil(u128::from(maximum.max(1)));
            for y in 0..height {
                let offset = u128::from(height - 1 - y) * 8;
                let level = steps.saturating_sub(offset).min(8) as usize;
                let observed = self.report.observed_hours & (1 << hour) != 0;
                let glyph = if level == 0 && y + 1 == height && value == 0 {
                    if observed { "·" } else { " " }
                } else {
                    LEVELS[level]
                };
                let ink = if active {
                    theme.title
                } else {
                    theme::blend_color(
                        theme.title,
                        theme.visualizer,
                        (0.35 + 0.65 * f32::from(y) / f32::from(height)).clamp(0., 1.),
                    )
                };
                let style = if active {
                    chrome::selection(theme).fg(ink)
                } else {
                    Style::default().fg(ink)
                };
                frame.buffer_mut()[(x, chart.y + y)]
                    .set_symbol(glyph)
                    .set_style(style);
            }
        }
        let ticks = row(area, height + 1);
        for hour in [0, 6, 12, 18, 23] {
            let x = (chart.x + hour * stride).min(chart.right() - 2);
            ui::text(
                frame,
                Rect {
                    x,
                    width: 2,
                    ..ticks
                },
                &format!("{hour:02}"),
                muted,
                false,
            );
        }
        if let Some(hour) = selected {
            let value = self.report.hours[hour];
            let description = if value == 0 && self.report.observed_hours & (1 << hour) == 0 {
                "No recorded data".into()
            } else {
                duration(value)
            };
            ui::text(
                frame,
                row(area, height + 3),
                &format!("{hour:02}:00–{hour:02}:59 · {description}"),
                Style::default().fg(theme.title).bold(),
                false,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::{Terminal, backend::TestBackend};

    #[test]
    fn calendar_window_covers_the_period_and_scrolls_with_the_selected_day() {
        let today = NaiveDate::from_ymd_opt(2026, 11, 29).unwrap();
        let window = calendar_window(today, 30, 20, today);
        assert_eq!(window.from, NaiveDate::from_ymd_opt(2026, 10, 31).unwrap());
        assert_eq!(window.through, today);
        assert_eq!(window.weeks, 5);
        let quarter = calendar_window(today, 90, 30, today);
        assert!((13..=14).contains(&quarter.weeks));
        let past = today - Days::new(89);
        let compact = calendar_window(today, 90, 4, past);
        assert!(compact.start_week <= past && compact.through >= past);
        assert_eq!(compact.weeks, 4);
        assert_eq!(day_count(1), "1 day");
    }

    #[test]
    fn narrow_calendar_distinguishes_zero_unknown_and_activity() {
        let today = Local::now().date_naive();
        let report = Summary {
            activity: vec![(today - Days::new(1), 60_000), (today, 0)],
            ..Summary::default()
        };
        let mut terminal = Terminal::new(TestBackend::new(42, 9)).unwrap();
        terminal
            .draw(|frame| {
                calendar_chart(
                    frame,
                    frame.area(),
                    &report,
                    7,
                    Some(0),
                    theme::default_theme(),
                )
            })
            .unwrap();
        let screen = terminal.backend().buffer();
        let row: String = (0..28).map(|x| screen[(x, 2)].symbol()).collect();
        assert_eq!(row.matches('·').count(), 5);
        assert!(row.contains('□') && row.contains('█'));
        assert!(!row.contains("Oct"));
    }

    #[test]
    fn chart_keeps_24_bins_and_renders_sparse_data_without_inventing_coverage() {
        let mut hours = [0; 24];
        hours[6] = 60_000;
        hours[18] = 23_000;
        let report = Summary {
            hours,
            observed_hours: (1 << 6) | (1 << 12) | (1 << 18),
            ..Summary::default()
        };
        for width in [32, 40, 65] {
            let mut terminal = Terminal::new(TestBackend::new(width, 12)).unwrap();
            terminal
                .draw(|frame| {
                    HourlyBarChart {
                        report: &report,
                        selected: Some(23),
                    }
                    .draw(frame, frame.area(), theme::default_theme())
                })
                .unwrap();
            let buffer = terminal.backend().buffer();
            let text = |y| {
                (0..width)
                    .map(|x| buffer[(x, y)].symbol())
                    .collect::<String>()
            };
            let ticks = text(9);
            assert!(
                ["00", "06", "12", "18", "23"]
                    .iter()
                    .all(|tick| ticks.contains(tick))
            );
            assert!(text(11).contains("No recorded data"));
            let axis = if width >= 35 { 8 } else { 0 };
            let stride = if width >= 56 { 2 } else { 1 };
            assert_eq!(buffer[(axis + 12 * stride, 8)].symbol(), "·");
            assert_eq!(buffer[(axis + 7 * stride, 8)].symbol(), " ");
            assert_ne!(buffer[(axis + 6 * stride, 8)].symbol(), " ");
            assert_ne!(buffer[(axis + 18 * stride, 8)].symbol(), " ");
        }
    }
    #[test]
    fn screen_keeps_the_tracking_status_above_the_contextual_footer() {
        use crate::{
            artwork::{Artwork, Protocol},
            player::State,
            visualizer::Feed,
        };
        let path = std::path::Path::new(".");
        let mut config = Config::default();
        config.history.set_tracking(Tracking::Disabled);
        let artwork = Artwork::new(config.artwork, path.into(), false, false, false);
        let audio = Feed::Idle;
        let preview = Preview {
            state: &State::Disconnected,
            artwork: &artwork,
            graphics: Protocol::Blocks,
            cell_aspect: 2.,
            now: std::time::Instant::now(),
            active_theme: "catppuccin-mocha",
            audio: &audio,
            lyric: [None; 3],
        };
        let mut lyrics = crate::lyrics::Lyrics::new(path.into(), path, config.lyrics);
        let mut view = ToolView {
            tools: &Default::default(),
            history: &Default::default(),
            recording: false,
            history_writer: false,
            favorites: &[],
            lyrics: &mut lyrics,
            lastfm: None,
            discord: "Disabled",
            lastfm_account: &Default::default(),
            audio: &audio,
        };
        for (width, height) in [(80, 24), (100, 30), (120, 40), (160, 50)] {
            let mut launcher = Launcher::new(false);
            launcher.open(super::super::Page::History, &config, 1, path);
            let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
            terminal
                .draw(|frame| {
                    launcher.draw(frame, &config, theme::default_theme(), &preview, &mut view);
                })
                .unwrap();
            let buffer = terminal.backend().buffer();
            let at = |needle: &str| {
                (0..height)
                    .find(|&y| {
                        let text: String = (0..width).map(|x| buffer[(x, y)].symbol()).collect();
                        text.contains(needle)
                    })
                    .unwrap()
            };
            assert!(at("Listening History") < at("No listening activity"));
            assert_eq!(at("Tracking disabled") + 1, at("Section"));
        }
    }
    #[test]
    fn navigation_keeps_controls_separate_at_supported_dimensions() {
        for (w, h) in [(80, 24), (100, 30), (120, 40), (160, 50)] {
            let mut terminal = Terminal::new(TestBackend::new(w, h)).unwrap();
            let launcher = Launcher::new(false);
            terminal
                .draw(|frame| {
                    launcher.insight_navigation(
                        frame,
                        frame.area(),
                        LOCAL_SECTIONS,
                        theme::default_theme(),
                    );
                })
                .unwrap();
            let buffer = terminal.backend().buffer();
            let text = |y| (0..w).map(|x| buffer[(x, y)].symbol()).collect::<String>();
            assert!(text(0).contains("All time") && text(0).contains("Last.fm"));
            assert!(text(0).trim_end().ends_with("▾"));
            assert!(!text(1).contains("Tab") && text(1).contains("Overview"));
            assert!(text(2).trim().is_empty());
        }
    }
}

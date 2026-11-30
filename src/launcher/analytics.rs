use ratatui::{
    Frame,
    layout::Rect,
    style::Style,
    widgets::{Block, Paragraph, Wrap},
};

use crate::{
    music::lastfm::ChartRow,
    theme::Theme,
    ui::{self, chrome, feedback::Kind},
};

use super::{
    Launcher,
    insights::{MetricTile, proportional},
    screens::{below, items, row},
    tools::ToolView,
};

const SECTIONS: &[&str] = &[
    "Overview", "Tracks", "Artists", "Albums", "Activity", "History",
];

impl Launcher {
    pub(super) fn remote_history(
        &self,
        frame: &mut Frame<'_>,
        area: Rect,
        data: &ToolView<'_>,
        config: &crate::config::Config,
        theme: Theme,
    ) {
        let area = self.insight_navigation(frame, area, SECTIONS, theme);
        use crate::input::HistoryAction::*;
        let key = |action| config.keybindings.history_key(action);
        let muted = Style::default().fg(theme.artist);
        let title = Style::default().fg(theme.title).bold();
        let Some(status) = &data.lastfm else {
            chrome::heading(frame, row(area, 0), "Connect Last.fm", theme);
            ui::text(
                frame,
                row(area, 2),
                "See scrobbles, personal rankings and weekly charts from your account.",
                muted,
                false,
            );
            chrome::keycaps(
                frame,
                row(area, 4),
                [((), (key(LastFmSettings), "Last.fm settings"))],
                theme,
                false,
            );
            return;
        };
        let message = if status.chart_label.is_empty() {
            &status.label
        } else {
            &status.chart_label
        };
        let chart = status
            .dashboard
            .as_ref()
            .filter(|chart| chart.period == self.lastfm_period);
        let Some(chart) = chart else {
            chrome::heading(frame, row(area, 0), "Last.fm account", theme);
            ui::text(frame, row(area, 2), message, muted, false);
            chrome::keycaps(
                frame,
                row(area, 4),
                [((), (key(LastFmSettings), "Settings"))],
                theme,
                false,
            );
            return;
        };
        let updated = chrono::DateTime::from_timestamp(chart.updated, 0).map_or_else(
            || "—".into(),
            |date| {
                date.with_timezone(&chrono::Local)
                    .format("%b %d · %H:%M")
                    .to_string()
            },
        );
        let cached = message.to_ascii_lowercase().contains("cached");
        let status_ink = if cached || status.problem.is_some() {
            Kind::Warning.ink(theme)
        } else {
            theme.artist
        };
        let show_header = area.height >= 9;
        let content = if show_header { below(area, 4) } else { area };
        if show_header {
            let wide = area.width >= 58;
            let first = (area.width / 2).min(30);
            let count = chart.totals.map_or_else(|| "—".into(), |n| n.to_string());
            MetricTile {
                label: "Last.fm account",
                value: &chart.name,
                emphasis: false,
            }
            .draw(
                frame,
                Rect {
                    width: first,
                    ..area
                },
                theme,
            );
            MetricTile {
                label: "Lifetime scrobbles",
                value: &count,
                emphasis: true,
            }
            .draw(
                frame,
                Rect {
                    x: area.x + first,
                    width: if wide { 23 } else { area.width - first },
                    ..area
                },
                theme,
            );
            if wide {
                let width = area.width - first - 23;
                MetricTile {
                    label: "Last updated",
                    value: &updated,
                    emphasis: false,
                }
                .draw(
                    frame,
                    Rect {
                        x: area.right() - width,
                        width,
                        ..area
                    },
                    theme,
                );
            }
            let message = if wide {
                message.to_owned()
            } else {
                format!("{message} · Updated {updated}")
            };
            ui::text(
                frame,
                row(area, 2),
                &message,
                Style::default().fg(status_ink),
                false,
            );
        }
        let area = content;
        match self.lastfm_tab {
            0 => {
                let wide = area.width >= 60;
                let cols = if wide { 2 } else { 1 };
                let col = (area.width / cols).min(50);
                let step = if area.height >= 15 { 4 } else { 3 };
                let latest = chart.lists[3].first();
                let latest_label = if latest.is_some_and(|entry| entry.now_playing) {
                    "Now playing"
                } else {
                    "Latest track"
                };
                let highlights = [
                    ("Top track", chart.lists[0].first()),
                    ("Top artist", chart.lists[1].first()),
                    ("Top album", chart.lists[2].first()),
                    (latest_label, latest),
                ];
                chrome::heading(frame, row(area, 0), "Highlights", theme);
                for (i, (heading, entry)) in highlights.into_iter().enumerate() {
                    let i = i as u16;
                    let pane = Rect {
                        x: area.x + (i % cols) * col,
                        width: col.saturating_sub(3),
                        ..below(area, 2 + i / cols * step)
                    };
                    MetricTile {
                        label: heading,
                        value: entry.map_or("—", |entry| entry.name.as_str()),
                        emphasis: false,
                    }
                    .draw(frame, pane, theme);
                    if let Some(entry) = entry {
                        let detail = entry.count.map_or_else(
                            || entry.artist.clone(),
                            |count| format!("{count} scrobbles in period"),
                        );
                        ui::text(frame, row(pane, 2), &detail, muted, false);
                    }
                }
                if let Some(date) = chart
                    .registered
                    .and_then(|stamp| chrono::DateTime::from_timestamp(stamp, 0))
                {
                    ui::text(
                        frame,
                        row(area, 2 + (4u16).div_ceil(cols) * step),
                        &format!("Member since {}", date.date_naive()),
                        muted,
                        false,
                    );
                }
            }
            1..=3 | 5 => {
                let section = if self.lastfm_tab == 5 {
                    3
                } else {
                    self.lastfm_tab - 1
                };
                let cached_page = status
                    .chart_page
                    .as_ref()
                    .filter(|page| page.section == section);
                let page = cached_page.map_or(1, |page| page.page);
                let total = cached_page
                    .map(|page| page.total)
                    .or(chart.total_pages[section])
                    .unwrap_or(1);
                let list = cached_page
                    .map_or(chart.lists[section].as_slice(), |page| page.rows.as_slice());
                let heading = if section == 3 {
                    "Recent tracks"
                } else {
                    SECTIONS[self.lastfm_tab]
                };
                chrome::heading(frame, row(area, 0), heading, theme);
                let pagination = format!("Page {page} / {total}");
                let page_width = area.width.min(pagination.len() as u16);
                if area.width >= 26 {
                    ui::text(
                        frame,
                        Rect {
                            x: area.right() - page_width,
                            width: page_width,
                            ..row(area, 0)
                        },
                        &pagination,
                        muted,
                        false,
                    );
                }
                let rows = below(area, if area.height >= 6 { 2 } else { 1 });
                if list.is_empty() {
                    ui::text(
                        frame,
                        row(rows, 0),
                        "No results for this selection",
                        muted,
                        false,
                    );
                } else if section == 3 {
                    let entries: Vec<_> = list
                        .iter()
                        .map(|entry| {
                            let stamp = if entry.now_playing {
                                "Now playing".into()
                            } else {
                                entry
                                    .timestamp
                                    .and_then(|ts| chrono::DateTime::from_timestamp(ts, 0))
                                    .map_or_else(
                                        || "Unknown time".into(),
                                        |date| {
                                            date.with_timezone(&chrono::Local)
                                                .format("%m-%d %H:%M")
                                                .to_string()
                                        },
                                    )
                            };
                            format!(
                                "{stamp:<13}  {} · {}{}{}",
                                entry.name,
                                entry.artist,
                                if entry.album.is_empty() { "" } else { " · " },
                                entry.album
                            )
                        })
                        .collect();
                    items(
                        frame,
                        rows,
                        &entries,
                        self.selected.min(entries.len() - 1),
                        true,
                        theme,
                    );
                } else {
                    let mut chart_area = rows;
                    let selected = self.selected.min(list.len() - 1);
                    if rows.width >= 75 {
                        let width = rows.width * 2 / 3;
                        chart_area.width = width;
                        let panel = Rect {
                            x: rows.x + width + 3,
                            width: rows.width - width - 3,
                            ..rows
                        };
                        let entry = &list[selected];
                        chrome::heading(frame, row(panel, 0), "Selected entry", theme);
                        let name_area = row(panel, 2);
                        if panel.height >= 4 {
                            frame.render_widget(
                                Paragraph::new(entry.name.as_str())
                                    .style(title)
                                    .wrap(Wrap { trim: true }),
                                Rect {
                                    height: 2,
                                    ..name_area
                                },
                            );
                        } else {
                            ui::text(frame, name_area, &entry.name, title, false);
                        }
                        ui::text(frame, row(panel, 4), &entry.artist, muted, false);
                        ui::text(
                            frame,
                            row(panel, 5),
                            &format!(
                                "#{} · {}",
                                u64::from(page - 1) * 50 + selected as u64 + 1,
                                self.lastfm_period.label()
                            ),
                            muted,
                            false,
                        );
                        let count = entry.count.map_or_else(|| "—".into(), |n| n.to_string());
                        MetricTile {
                            label: "Scrobbles in period",
                            value: &count,
                            emphasis: true,
                        }
                        .draw(frame, below(panel, 7), theme);
                    }
                    remote_ranked(
                        frame,
                        chart_area,
                        list,
                        selected,
                        u64::from(page - 1) * 50,
                        theme,
                    );
                }
            }
            4 => {
                chrome::heading(frame, row(area, 0), "Weekly activity", theme);
                ui::text(
                    frame,
                    row(area, 1),
                    "Scrobbles represented in completed weekly charts",
                    muted,
                    false,
                );
                if chart.weekly.is_empty() {
                    ui::text(
                        frame,
                        row(area, 3),
                        "No completed weekly charts available for this period",
                        muted,
                        false,
                    );
                }
                let max = chart
                    .weekly
                    .iter()
                    .filter_map(|week| week.scrobbles)
                    .max()
                    .unwrap_or(1);
                let scale_width = area.width.saturating_sub(20).min(44);
                if scale_width >= 16 && max > 0 {
                    let scale = Rect {
                        x: area.x + 20,
                        width: scale_width,
                        ..row(area, 2)
                    };
                    let midpoint = (max / 2).to_string();
                    let limit = max.to_string();
                    ui::text(frame, Rect { width: 1, ..scale }, "0", muted, false);
                    if scale.width >= 24 {
                        ui::text(
                            frame,
                            Rect {
                                x: scale.x + scale.width / 2,
                                width: midpoint.len() as u16,
                                ..scale
                            },
                            &midpoint,
                            muted,
                            false,
                        );
                    }
                    let width = (limit.len() as u16).min(scale.width);
                    ui::text(
                        frame,
                        Rect {
                            x: scale.right() - width,
                            width,
                            ..scale
                        },
                        &limit,
                        muted,
                        false,
                    );
                }
                for (i, week) in chart
                    .weekly
                    .iter()
                    .rev()
                    .take(area.height.saturating_sub(3) as usize)
                    .enumerate()
                {
                    let y = i as u16 + 3;
                    let date = chrono::DateTime::from_timestamp(week.from, 0)
                        .map_or_else(|| "—".into(), |from| from.format("%b %d").to_string());
                    let label = format!(
                        "{date:<8} {:>9}",
                        week.scrobbles.map_or_else(|| "—".into(), |n| n.to_string())
                    );
                    let row_area = row(area, y);
                    ui::text(
                        frame,
                        Rect {
                            width: row_area.width.min(19),
                            ..row_area
                        },
                        &label,
                        title,
                        false,
                    );
                    if row_area.width > 20
                        && let Some(value) = week.scrobbles
                    {
                        proportional(
                            frame,
                            Rect {
                                x: row_area.x + 20,
                                width: scale_width,
                                ..row_area
                            },
                            value,
                            max,
                            theme,
                        );
                    }
                }
            }
            _ => {}
        }
    }
}

fn remote_ranked(
    frame: &mut Frame<'_>,
    area: Rect,
    list: &[ChartRow],
    selected: usize,
    prior: u64,
    theme: Theme,
) {
    let count_width = list
        .iter()
        .filter_map(|row| row.count)
        .map(|count| count.to_string().len() as u16)
        .max()
        .unwrap_or(1)
        .min(area.width / 3);
    let bar_width = if area.width >= 42 {
        (area.width / 4).min(24)
    } else {
        0
    };
    let label_width = area.width.saturating_sub(count_width + bar_width + 2);
    let maximum = list.iter().filter_map(|row| row.count).max().unwrap_or(1);
    let offset = selected.saturating_sub(area.height.saturating_sub(1) as usize);
    for (index, entry) in list
        .iter()
        .enumerate()
        .skip(offset)
        .take(area.height as usize)
    {
        let area = row(area, (index - offset) as u16);
        let active = index == selected;
        let style = if active {
            chrome::selection(theme)
        } else {
            Style::default().fg(theme.title)
        };
        if active {
            frame.render_widget(Block::new().style(style), area);
        }
        let name = if entry.artist.is_empty() {
            entry.name.clone()
        } else {
            format!("{} · {}", entry.name, entry.artist)
        };
        ui::text(
            frame,
            Rect {
                width: label_width,
                ..area
            },
            &format!(
                "{} {:02} {name}",
                if active { "›" } else { " " },
                prior + index as u64 + 1
            ),
            style,
            false,
        );
        if let Some(count) = entry.count {
            frame.render_widget(
                Paragraph::new(count.to_string())
                    .right_aligned()
                    .style(style),
                Rect {
                    x: area.x + label_width,
                    width: count_width,
                    ..area
                },
            );
            proportional(
                frame,
                Rect {
                    x: area.right() - bar_width,
                    width: bar_width,
                    ..area
                },
                count,
                maximum,
                theme,
            );
        }
    }
}

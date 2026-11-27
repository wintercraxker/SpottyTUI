use ratatui::{Frame, layout::Rect, style::Style};

use crate::{
    config::Config,
    diagnostics::Check,
    history::Report,
    player::{Available, Command},
    theme::Theme,
    ui,
    visualizer::Feed,
};

use super::{
    Launcher, Page, Preview,
    screens::{below, items, row},
};

#[derive(Default)]
pub struct Tools {
    pub players: Vec<Available>,
    pub diagnostics: Vec<Check>,
    pub loading: bool,
    pub error: Option<String>,
    pub page: Option<Page>,
    pub generation: u64,
}

pub struct ToolView<'a> {
    pub tools: &'a Tools,
    pub history: &'a Report,
    pub favorites: &'a [String],
    pub lyrics: &'a mut crate::lyrics::Lyrics,
    pub lastfm: Option<crate::music::lastfm::Status>,
    pub discord: &'static str,
    pub lastfm_account: &'a crate::music::lastfm::AccountView,
    pub audio: &'a Feed,
}

impl Launcher {
    pub(super) fn tool_screen(
        &self,
        frame: &mut Frame<'_>,
        layout: (Rect, bool),
        cfg: &Config,
        preview: &Preview<'_>,
        color: Theme,
        data: &mut ToolView<'_>,
    ) {
        let (area, alongside_player) = layout;
        let subdued = Style::default().fg(color.artist);
        let strong = Style::default().fg(color.accent).bold();
        match self.page {
            Page::Visualizer => {
                let options = &cfg.visualizer;
                let status = preview
                    .state
                    .snapshot()
                    .map_or("No active player", |player| match player.playback {
                        crate::player::Playback::Playing => "Playing",
                        crate::player::Playback::Paused => "Paused",
                        crate::player::Playback::Stopped => "Stopped",
                        crate::player::Playback::Unknown => "Connected",
                    });
                let width = area.width.min(94);
                let area = Rect {
                    x: area.x + (area.width - width) / 2,
                    width,
                    ..area
                };
                let metadata = preview.state.snapshot().map_or_else(
                    || status.to_owned(),
                    |player| {
                        format!(
                            "{}  /  {}  ·  {status}",
                            player.track.title, player.track.artist
                        )
                    },
                );
                ui::text(frame, row(area, 0), &metadata, strong, false);
                let tuning = format!(
                    "{}   /   {} bands   /   Gain {}%   /   {} rows",
                    options.chart_label(),
                    options.bars,
                    options.sensitivity,
                    options.height
                );
                ui::text(frame, row(area, 1), &tuning, subdued, false);
                let band = below(area, 3);
                let height = band.height.min(cfg.visualizer.height);
                let width = band.width.min(90);
                let chart = Rect {
                    x: band.x + (band.width - width) / 2,
                    y: band.y,
                    width,
                    height,
                };
                ui::chrome::rule(frame, row(area, 2), color);
                crate::visualizer::draw(frame, chart, data.audio, options, color.visualizer);
            }
            Page::Players => {
                let policy = crate::player::Policy::new(&cfg.general, None);
                let mode = if cfg.general.player_selection == crate::config::SelectionMode::Manual {
                    "MANUAL  ·  Choose a service"
                } else {
                    "AUTOMATIC  ·  Preferred player, then MPRIS alternatives"
                };
                ui::chrome::heading(frame, row(area, 0), mode, color);
                let area = below(area, u16::from(area.height >= 4) * 2);

                if let Some(message) = &data.tools.error {
                    ui::text(frame, row(area, 0), message, subdued, false);
                } else if data.tools.loading {
                    ui::text(
                        frame,
                        row(area, 0),
                        "Discovering MPRIS players…",
                        subdued,
                        false,
                    );
                } else if data.tools.players.is_empty() {
                    ui::text(
                        frame,
                        row(area, 0),
                        "No players available · open Spotify or another MPRIS player",
                        subdued,
                        false,
                    );
                } else {
                    let entries: Vec<_> = data
                        .tools
                        .players
                        .iter()
                        .map(|candidate| {
                            let active = candidate.snapshot.as_ref().is_some_and(|p| {
                                preview.state.snapshot().is_some_and(|current| {
                                    current.owner == p.owner && current.player == p.player
                                })
                            });
                            let status = if policy.excluded(&candidate.name) {
                                "Excluded".into()
                            } else {
                                candidate
                                    .snapshot
                                    .as_ref()
                                    .map_or("Unavailable".into(), |p| format!("{:?}", p.playback))
                            };
                            format!(
                                "{} · {status}{}",
                                candidate.label,
                                if active { " · active" } else { "" }
                            )
                        })
                        .collect();
                    let detail = u16::from(area.height >= 5);
                    let list = Rect {
                        height: area.height.saturating_sub(3 * detail),
                        ..area
                    };
                    items(
                        frame,
                        list,
                        &entries,
                        self.selected.min(entries.len() - 1),
                        true,
                        color,
                    );
                    if detail > 0
                        && let Some(candidate) =
                            data.tools.players.get(self.selected.min(entries.len() - 1))
                    {
                        ui::text(
                            frame,
                            row(area, area.height - 2),
                            &candidate.name,
                            strong,
                            false,
                        );
                        let commands = [
                            (Command::Toggle, "Play/Pause"),
                            (Command::Next, "Next"),
                            (Command::Previous, "Previous"),
                            (Command::SeekForward, "Seek"),
                            (Command::VolumeUp, "Volume"),
                            (Command::Shuffle, "Shuffle"),
                            (Command::Repeat, "Repeat"),
                            (Command::Mute, "Mute"),
                        ];
                        let labels = commands
                            .into_iter()
                            .map(|(command, label)| {
                                if candidate
                                    .snapshot
                                    .as_ref()
                                    .is_some_and(|p| p.allowed(command))
                                {
                                    label.to_owned()
                                } else {
                                    format!("{label} —")
                                }
                            })
                            .collect::<Vec<_>>()
                            .join("  ·  ");
                        ui::text(frame, row(area, area.height - 1), &labels, subdued, false);
                    }
                }
            }
            Page::Diagnostics => {
                let detail = data
                    .lastfm
                    .as_ref()
                    .map_or("Last.fm disabled", |status| status.label.as_str());
                let footer = row(area, 0);
                ui::text(
                    frame,
                    footer,
                    &format!("{detail}  /  {}", data.discord),
                    subdued,
                    false,
                );
                let area = below(area, u16::from(area.height >= 5) * 2);
                if data.tools.loading {
                    ui::text(frame, row(area, 0), "Running local checks…", subdued, false);
                } else {
                    let count = usize::from(area.height);
                    let start = self.selected.saturating_sub(count.saturating_sub(1));
                    for (index, check) in data
                        .tools
                        .diagnostics
                        .iter()
                        .enumerate()
                        .skip(start)
                        .take(count)
                    {
                        let detail = check.detail.replace(['\n', '\r'], " ");
                        let outcome = detail.to_ascii_lowercase();
                        let state = if ["unavailable", "invalid", "failed"]
                            .iter()
                            .any(|pattern| outcome.contains(pattern))
                        {
                            "Error"
                        } else if ["missing", "retry", "disabled"]
                            .iter()
                            .any(|pattern| outcome.contains(pattern))
                        {
                            "Notice"
                        } else {
                            ""
                        };
                        let label = format!("{:<18} {detail}", check.name);
                        ui::chrome::columns(
                            frame,
                            row(area, (index - start) as u16),
                            state,
                            &label,
                            "",
                            index == self.selected,
                            color,
                        );
                    }
                }
            }
            Page::Lyrics => {
                use crate::lyrics::Status;
                let width = area.width.min(76);
                let area = Rect {
                    x: area.x + (area.width - width) / 2,
                    width,
                    ..area
                };
                let editing = data.lyrics.editor.is_some();
                let header = if editing {
                    3
                } else if alongside_player {
                    1
                } else {
                    4
                };
                if let Some(snapshot) = preview
                    .state
                    .snapshot()
                    .filter(|_| !alongside_player || editing)
                {
                    ui::text(
                        frame,
                        row(area, 0),
                        &snapshot.track.title,
                        Style::default().fg(color.title).bold(),
                        false,
                    );
                    if !editing {
                        ui::text(frame, row(area, 1), &snapshot.track.artist, subdued, false);
                    }
                }
                if let Some(player) = preview.state.snapshot().filter(|_| !alongside_player) {
                    let progress = row(area, 2);
                    if !progress.is_empty() {
                        let line = ui::progress::line(
                            player.position(preview.now),
                            player.track.duration_us,
                            progress.width,
                            strong,
                            Style::default().fg(color.progress_empty),
                            subdued,
                            &cfg.progress,
                        );
                        frame.render_widget(ratatui::widgets::Paragraph::new(line), progress);
                    }
                }
                let mut body = below(area, header);
                if self.lyric_options && !editing && body.height >= 4 {
                    let options = match &data.lyrics.status {
                        Status::Ready(lines) => format!(
                            "{} · {} · {:+} ms · {}",
                            if data.lyrics.manual.is_some() {
                                "Manual scroll"
                            } else {
                                "Auto-follow"
                            },
                            if lines.synced() {
                                "Synced lyrics"
                            } else {
                                "Plain lyrics"
                            },
                            data.lyrics.offset_ms,
                            lines.source.label()
                        ),
                        _ => format!("LRCLIB search · {:+} ms offset", data.lyrics.offset_ms),
                    };
                    ui::text(frame, row(body, 0), &options, subdued, false);
                    ui::chrome::rule(frame, row(body, 1), color);
                    body = below(body, 2);
                }
                if let Some(editor) = &data.lyrics.editor {
                    ui::text(
                        frame,
                        row(area, 1),
                        "LRC editor · Enter timestamps · T edits text · X exports",
                        strong,
                        false,
                    );
                    let start = editor
                        .selected
                        .saturating_sub(usize::from(body.height.saturating_sub(1)));
                    for (offset, (timestamp, text)) in editor
                        .rows
                        .iter()
                        .skip(start)
                        .take(usize::from(body.height))
                        .enumerate()
                    {
                        let label = timestamp.map_or_else(
                            || "--:--.---".into(),
                            |ms| {
                                format!(
                                    "{:02}:{:02}.{:03}",
                                    ms / 60_000,
                                    ms / 1_000 % 60,
                                    ms % 1_000
                                )
                            },
                        );
                        let selected = start + offset == editor.selected;
                        items(
                            frame,
                            row(body, offset as u16),
                            &[format!("{label}  {text}")],
                            usize::from(!selected),
                            true,
                            color,
                        );
                    }
                    return;
                }
                match &data.lyrics.status {
                    Status::Matches(results) => {
                        ui::text(frame, row(body, 0), "Choose a match", subdued, false);
                        let entries: Vec<_> =
                            results.iter().map(|result| result.label.as_str()).collect();
                        items(
                            frame,
                            below(body, 1),
                            &entries,
                            self.selected.min(entries.len().saturating_sub(1)),
                            true,
                            color,
                        );
                    }
                    Status::Ready(lines) => {
                        let current = preview.state.snapshot().and_then(|track| {
                            lines.current(data.lyrics.position(track.position(preview.now)))
                        });
                        if data.lyrics.view == crate::lyrics::View::Karaoke
                            && lines.synced()
                            && data.lyrics.manual.is_none()
                        {
                            let index = current.unwrap_or(0);
                            let mut y = body.height / 3;
                            for i in index.saturating_sub(1)
                                ..=(index + 1).min(lines.rows.len().saturating_sub(1))
                            {
                                let Some(text) = lines.rows.get(i) else { break };
                                let style = if current == Some(i) {
                                    Style::default().fg(color.lyric_active).bold()
                                } else {
                                    Style::default().fg(crate::theme::blend_color(
                                        color.artist,
                                        color.lyric_inactive,
                                        0.4,
                                    ))
                                };
                                for line in lyric_rows(text, usize::from(body.width)) {
                                    if y >= body.height {
                                        break;
                                    }
                                    ui::text(
                                        frame,
                                        row(body, y),
                                        line,
                                        style,
                                        !data.lyrics.left_aligned,
                                    );
                                    y += 1;
                                }
                            }
                            return;
                        }
                        let height = usize::from(body.height);
                        let gutter =
                            u16::from(cfg.lyrics.timestamps && lines.synced() && body.width >= 19)
                                * 8;
                        let width = usize::from(body.width.saturating_sub(gutter));
                        let mut padding = 0;
                        let start = if let Some(manual) = data.lyrics.manual {
                            manual
                        } else if let Some(active) = current {
                            let mut remaining =
                                height * usize::from(cfg.lyrics.center_percent) / 100;
                            let mut first = active;
                            while first > 0 {
                                let rows = lyric_rows(&lines.rows[first - 1], width)
                                    .take(remaining + 1)
                                    .count();
                                if rows > remaining {
                                    break;
                                }
                                remaining -= rows;
                                first -= 1;
                            }
                            padding = remaining;
                            first
                        } else {
                            0
                        };
                        data.lyrics.start = start;
                        let mut y = padding;
                        for (index, lyric) in lines.rows.iter().enumerate().skip(start).take(height)
                        {
                            let distance = current.map_or(0, |active| active.abs_diff(index));
                            let style = if current == Some(index) {
                                Style::default().fg(color.lyric_active).bold()
                            } else if data.lyrics.view == crate::lyrics::View::Focus && distance > 1
                            {
                                Style::default().fg(color.lyric_inactive).dim()
                            } else if distance <= 1 {
                                Style::default().fg(color.title)
                            } else if current.is_some() {
                                Style::default().fg(crate::theme::blend_color(
                                    color.title,
                                    color.lyric_inactive,
                                    (distance.saturating_sub(1) as f32 / 6.).min(1.),
                                ))
                            } else {
                                subdued
                            };
                            let timestamp = lines
                                .timestamp(index)
                                .filter(|_| cfg.lyrics.timestamps)
                                .map(|ms| {
                                    format!(
                                        "{:02}:{:02}",
                                        ms.max(0) / 60_000,
                                        ms.max(0) / 1000 % 60
                                    )
                                });
                            for (wrap_index, line) in
                                lyric_rows(lyric, width).take(height - y).enumerate()
                            {
                                let region = row(body, y as u16);
                                if wrap_index == 0
                                    && gutter != 0
                                    && let Some(label) = &timestamp
                                {
                                    ui::text(
                                        frame,
                                        Rect {
                                            width: gutter,
                                            ..region
                                        },
                                        label,
                                        subdued,
                                        false,
                                    );
                                }
                                ui::text(
                                    frame,
                                    Rect {
                                        x: region.x + gutter,
                                        width: region.width.saturating_sub(gutter),
                                        ..region
                                    },
                                    line,
                                    style,
                                    !data.lyrics.left_aligned,
                                );
                                y += 1;
                            }
                            if y == height {
                                break;
                            }
                        }
                    }
                    status => ui::text(
                        frame,
                        row(body, 0),
                        match status {
                            Status::Idle => "Waiting for a track with title and artist",
                            Status::Loading => "Finding lyrics…",
                            Status::Missing => "No lyrics found for this track",
                            Status::Instrumental => "Instrumental track",
                            Status::Error => "Lyrics are unavailable · R to retry",
                            Status::LocalError => {
                                "LRC import failed · expected a readable file with timestamps"
                            }
                            Status::Limited => "Lyrics service is busy · try again later",
                            Status::Ready(_) | Status::Matches(_) => unreachable!(),
                        },
                        subdued,
                        true,
                    ),
                }
            }
            Page::History if self.tool_tab == 6 => {
                ui::chrome::heading(frame, row(area, 0), "LAST.FM   /   REMOTE DATA", color);
                if let Some(status) = &data.lastfm {
                    ui::text(frame, row(area, 1), &status.label, subdued, false);
                    if let Some(charts) = &status.dashboard {
                        ui::text(
                            frame,
                            row(area, 2),
                            &format!("{} · {} scrobbles", charts.name, charts.totals),
                            strong,
                            false,
                        );
                        let columns = area.width >= 72;
                        let width = if columns {
                            (area.width - 2) / 2
                        } else {
                            area.width
                        };
                        let height = if columns {
                            area.height.saturating_sub(5) / 2
                        } else {
                            area.height.saturating_sub(4) / 4
                        };
                        for (index, (title, entries)) in
                            ["Top tracks", "Top artists", "Top albums", "Recent tracks"]
                                .into_iter()
                                .zip(&charts.lists)
                                .enumerate()
                        {
                            let index = index as u16;
                            let (column, band) = if columns {
                                (index % 2, index / 2)
                            } else {
                                (0, index)
                            };
                            let part = Rect::new(
                                area.x + column * (width + 2),
                                (area.y + 4 + band * height).min(area.bottom()),
                                width,
                                height,
                            );
                            ui::chrome::heading(frame, row(part, 0), title, color);
                            for (row_index, value) in entries
                                .iter()
                                .take(height.saturating_sub(1) as usize)
                                .enumerate()
                            {
                                ui::text(
                                    frame,
                                    row(part, row_index as u16 + 1),
                                    value,
                                    subdued,
                                    false,
                                );
                            }
                        }
                    } else {
                        ui::text(
                            frame,
                            row(area, 3),
                            "F fetches profile, charts and recent scrobbles",
                            subdued,
                            false,
                        );
                    }
                } else {
                    ui::text(
                        frame,
                        row(area, 1),
                        "Enable Last.fm in Settings → Last.fm",
                        subdued,
                        false,
                    );
                }
            }
            Page::History if self.tool_tab == 8 => {
                ui::chrome::heading(frame, row(area, 0), "SAVED SONGS  /  LOCAL", color);
                if data.favorites.is_empty() {
                    ui::text(
                        frame,
                        row(area, 2),
                        "Use Toggle song favorite in the command palette.",
                        subdued,
                        false,
                    );
                } else {
                    items(
                        frame,
                        below(area, 2),
                        data.favorites,
                        self.selected,
                        true,
                        color,
                    );
                }
            }
            Page::History => {
                let width = area.width.min(104);
                let area = Rect {
                    x: area.x + (area.width - width) / 2,
                    width,
                    ..area
                };
                let report = data.history.get(self.history_period);
                let tab = [
                    "Overview",
                    "Top tracks",
                    "Top artists",
                    "Top albums",
                    "Activity",
                    "Recent activity",
                    "Last.fm",
                    "Most played",
                ][self.tool_tab.min(7)];
                ui::chrome::heading(
                    frame,
                    row(area, 0),
                    &format!("LOCAL  /  {tab}  /  {}", self.history_period.label()),
                    color,
                );
                ui::text(
                    frame,
                    row(area, 1),
                    &format!(
                        "{} listening  ·  {} unique tracks  ·  {} recorded starts  ·  Recording {}",
                        duration(report.total_ms),
                        report.unique_tracks,
                        report.starts,
                        if cfg.history.enabled { "on" } else { "off" }
                    ),
                    subdued,
                    false,
                );
                let comparison = report.previous_ms.map_or(String::new(), |ms| {
                    format!("  ·  Previous period {}", duration(ms))
                });
                ui::text(
                    frame,
                    row(area, 2),
                    &format!(
                        "{}-day streak  ·  Best {} days{comparison}",
                        report.streak, report.longest_streak
                    ),
                    subdued,
                    false,
                );
                let body = below(area, 4);
                if report.total_ms == 0 {
                    ui::text(
                        frame,
                        row(body, 0),
                        "No listening activity in this period",
                        strong,
                        false,
                    );
                    ui::text(
                        frame,
                        row(body, 1),
                        if cfg.history.enabled {
                            "Listening activity appears here after playback is recorded."
                        } else {
                            "Press T to start local recording. F opens Last.fm charts."
                        },
                        subdued,
                        false,
                    );
                    return;
                }
                match self.tool_tab {
                    0 | 4 => activity(frame, body, report, color, self.tool_tab == 0),
                    7 => ranked(frame, body, &report.favorites, self.selected, color, true),
                    1..=3 => {
                        let values = match self.tool_tab {
                            1 => &report.tracks,
                            2 => &report.artists,
                            _ => &report.albums,
                        };
                        ranked(frame, body, values, self.selected, color, false);
                    }
                    _ => {
                        let lines: Vec<_> = report
                            .recent
                            .iter()
                            .map(|entry| {
                                format!(
                                    "{}   {}   {} · {}{}",
                                    entry.date,
                                    duration(entry.listened_ms),
                                    entry.title,
                                    entry.artist,
                                    if entry.album.is_empty() {
                                        String::new()
                                    } else {
                                        format!(" · {}", entry.album)
                                    }
                                )
                            })
                            .collect();
                        items(
                            frame,
                            body,
                            &lines,
                            self.selected.min(lines.len().saturating_sub(1)),
                            true,
                            color,
                        );
                    }
                }
            }
            _ => {}
        }
    }
}

fn ranked(
    frame: &mut Frame<'_>,
    area: Rect,
    ranks: &[(String, u64)],
    selected: usize,
    theme: Theme,
    play_counts: bool,
) {
    let max = ranks.first().map_or(1, |(_, value)| (*value).max(1));
    let bars = if area.width >= 36 {
        (area.width / 3).min(34)
    } else {
        0
    };
    let label = area.width.saturating_sub(bars + u16::from(bars > 0) * 2);
    let offset = selected
        .min(ranks.len().saturating_sub(1))
        .saturating_sub(area.height.saturating_sub(1) as usize);
    for (index, (name, time)) in ranks
        .iter()
        .enumerate()
        .skip(offset)
        .take(area.height as usize)
    {
        let y = (index - offset) as u16;
        let line = row(area, y);
        let style = if index == selected {
            ui::chrome::selection(theme)
        } else {
            Style::default().fg(theme.title)
        };
        if index == selected {
            frame.render_widget(ratatui::widgets::Block::new().style(style), line);
        }
        ui::text(
            frame,
            Rect {
                width: label,
                ..line
            },
            &format!(
                "{:02}  {}  {name}",
                index + 1,
                if play_counts {
                    format!("{time} plays")
                } else {
                    duration(*time)
                }
            ),
            style,
            false,
        );
        if bars > 0 {
            let length =
                ((u128::from(*time) * u128::from(bars)).div_ceil(u128::from(max))) as usize;
            ui::text(
                frame,
                Rect::new(line.right() - bars, line.y, bars, 1),
                &"▰".repeat(length),
                Style::default().fg(theme.accent),
                false,
            );
        }
    }
}

fn activity(
    frame: &mut Frame<'_>,
    area: Rect,
    report: &crate::history::Summary,
    theme: Theme,
    overview: bool,
) {
    let mut chart = area;
    if overview && area.width >= 75 {
        let width = area.width / 2;
        let left = Rect { width, ..area };
        ui::chrome::heading(frame, row(left, 0), "TOP ARTISTS", theme);
        ranked(frame, below(left, 2), &report.artists, 0, theme, false);
        chart = Rect::new(
            area.x + width + 3,
            area.y,
            area.width - width - 3,
            area.height,
        );
    }
    ui::chrome::heading(frame, row(chart, 0), "LISTENING BY HOUR", theme);
    if chart.height >= 5 && chart.width >= 12 {
        let plot = Rect {
            height: chart.height.saturating_sub(2).min(4),
            ..below(chart, 1)
        };
        frame.render_widget(
            ratatui::widgets::Sparkline::default()
                .data(report.hours)
                .style(Style::default().fg(theme.accent)),
            plot,
        );
        let clock = format!(
            "00:00{}23:00",
            " ".repeat(chart.width.saturating_sub(10).min(94) as usize)
        );
        ui::text(
            frame,
            row(chart, plot.height + 1),
            &clock,
            Style::default().fg(theme.artist),
            false,
        );
        let calendar = below(chart, plot.height + 4);
        ui::chrome::heading(frame, row(calendar, 0), "ACTIVITY CALENDAR", theme);
        let today = chrono::Local::now().date_naive();
        let max = report
            .activity
            .iter()
            .map(|(_, time)| *time)
            .max()
            .unwrap_or(1)
            .max(1);
        for week in 0..5u16 {
            let Some(start) = today.checked_sub_days(chrono::Days::new(u64::from(34 - week * 7)))
            else {
                continue;
            };
            let mut line = start.format("%d %b  ").to_string();
            for cell in 0..7u64 {
                let day = start
                    .checked_add_days(chrono::Days::new(cell))
                    .unwrap_or(start);
                let value = report
                    .activity
                    .iter()
                    .find(|(date, _)| *date == day)
                    .map_or(0, |(_, time)| *time);
                let bucket = (u128::from(value) * 4).div_ceil(u128::from(max)).min(4) as usize;
                line.push(['·', '░', '▒', '▓', '█'][bucket]);
                line.push(' ');
            }
            ui::text(
                frame,
                row(calendar, week + 1),
                &line,
                Style::default().fg(theme.accent),
                false,
            );
        }
    }
}

fn lyric_rows(text: &str, width: usize) -> impl Iterator<Item = &str> {
    use unicode_segmentation::UnicodeSegmentation;
    use unicode_width::UnicodeWidthStr;

    let mut remaining = Some(text);
    std::iter::from_fn(move || {
        let text = remaining.take()?;
        if width == 0 {
            return Some(text);
        }
        let mut columns = 0;
        let mut end = 0;
        let mut word_end = None;
        for (offset, grapheme) in text.grapheme_indices(true) {
            columns += grapheme.width();
            if offset > 0 && grapheme.trim().is_empty() {
                word_end = Some(offset);
            }
            if columns > width {
                let split = if end == 0 {
                    grapheme.len()
                } else {
                    word_end.unwrap_or(end)
                };
                let (line, rest) = text.split_at(split);
                let rest = rest.trim_start();
                remaining = (!rest.is_empty()).then_some(rest);
                return Some(line.trim_end());
            }
            end = offset + grapheme.len();
        }
        Some(text)
    })
}

fn duration(ms: u64) -> String {
    let sec = ms / 1000;
    if sec >= 3600 {
        format!("{}h {:02}m", sec / 3600, sec / 60 % 60)
    } else {
        format!("{:02}:{:02}", sec / 60, sec % 60)
    }
}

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
    pub recording: bool,
    pub history_writer: bool,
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
        let color = if self.page == Page::History {
            self.history_ink(color, preview.now, cfg.startup)
        } else {
            color
        };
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
                            "{} · {} · {} · {}",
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
                            data.lyrics.offset_label(),
                            lines.source.label()
                        ),
                        _ => format!("LRCLIB search · {}", data.lyrics.offset_label()),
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
                        let position = preview
                            .state
                            .snapshot()
                            .map(|snapshot| data.lyrics.position(snapshot.position(preview.now)));
                        let current = position.and_then(|position| lines.current(position));
                        if matches!(
                            data.lyrics.view,
                            crate::lyrics::View::Karaoke | crate::lyrics::View::Compact
                        ) && lines.synced()
                            && data.lyrics.manual.is_none()
                        {
                            let index = current.unwrap_or(0);
                            let before = usize::from(body.height >= 4);
                            let mut y = body.height.saturating_sub(3) / 3;
                            for i in index.saturating_sub(before)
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
                                let word = (data.lyrics.view == crate::lyrics::View::Karaoke
                                    && current == Some(i))
                                .then(|| position.and_then(|position| lines.word_at(i, position)))
                                .flatten();
                                let limit = if i < index {
                                    1
                                } else {
                                    usize::from(body.height.saturating_sub(y))
                                };
                                for line in lyric_rows(text, usize::from(body.width)).take(limit) {
                                    if y >= body.height {
                                        break;
                                    }
                                    let target = row(body, y);
                                    if let Some(word) = &word {
                                        karaoke_word(
                                            frame,
                                            target,
                                            text,
                                            line,
                                            word,
                                            color,
                                            !data.lyrics.left_aligned,
                                        );
                                    } else {
                                        ui::text(
                                            frame,
                                            target,
                                            line,
                                            style,
                                            !data.lyrics.left_aligned,
                                        );
                                    }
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
                self.remote_history(frame, area, data, cfg, color)
            }
            Page::History => self.local_history(frame, area, data, color),
            _ => {}
        }
    }
}

fn karaoke_word(
    frame: &mut Frame<'_>,
    area: Rect,
    text: &str,
    line: &str,
    word: &std::ops::Range<usize>,
    theme: Theme,
    centered: bool,
) {
    use ratatui::{
        text::{Line, Span},
        widgets::Paragraph,
    };
    if area.is_empty() || line.is_empty() {
        return;
    }
    // Wrapping slices the original string at grapheme boundaries.
    let position = line.as_ptr() as usize - text.as_ptr() as usize;
    let start = word.start.saturating_sub(position).min(line.len());
    let end = word.end.saturating_sub(position).min(line.len());
    let (start, end) =
        if start == end || !line.is_char_boundary(start) || !line.is_char_boundary(end) {
            (0, 0)
        } else {
            (start, end)
        };
    let base = Style::default().fg(theme.title).bold();
    let active = Style::default().fg(theme.lyric_active).bold().underlined();
    let line = Line::from(vec![
        Span::styled(&line[..start], base),
        Span::styled(&line[start..end], active),
        Span::styled(&line[end..], base),
    ]);
    frame.render_widget(
        Paragraph::new(if centered { line.centered() } else { line }),
        area,
    );
}

fn lyric_rows(text: &str, width: usize) -> impl Iterator<Item = &str> {
    text.split('\n')
        .flat_map(move |line| wrap_lyric_line(line, width))
}

fn wrap_lyric_line(text: &str, width: usize) -> impl Iterator<Item = &str> {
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

pub(super) fn duration(ms: u64) -> String {
    let sec = ms / 1000;
    if sec >= 3600 {
        format!("{}h {:02}m", sec / 3600, sec / 60 % 60)
    } else {
        format!("{}m {:02}s", sec / 60, sec % 60)
    }
}

use std::time::Instant;

use ratatui::{
    Frame,
    layout::Rect,
    style::Style,
    text::{Line, Span},
    widgets::{Block, Paragraph, Wrap},
};
use unicode_width::UnicodeWidthStr;

use super::{Launcher, screens::row};
use crate::{
    config::Config,
    theme::{self, Theme},
    ui::{self, chrome},
};

impl Launcher {
    pub(super) fn palette(
        &self,
        frame: &mut Frame<'_>,
        config: &Config,
        colors: Theme,
        query: &str,
        now: Instant,
    ) -> Rect {
        let mut dialog_colors = colors;
        if let Some(start) = self
            .palette_started
            .filter(|_| !config.startup.motion_reduced())
        {
            let phase = (now.saturating_duration_since(start).as_secs_f32() / 0.11).clamp(0.0, 1.0);
            dialog_colors.border = theme::blend_color(colors.surface, colors.border, phase);
        }
        let entries = &self.palette_entries;
        let group = |i: usize| {
            let entry = &entries[i];
            if !query.is_empty() {
                "Search results"
            } else if self.pinned_commands.contains(&entry.target.pin_id()) {
                "Pinned"
            } else if self.recent.contains(&entry.target) {
                "Recently used"
            } else {
                entry.category
            }
        };
        let height = 23;
        let (window, body) = chrome::dialog(
            frame,
            frame.area(),
            74,
            height,
            "Command palette",
            config.appearance.border_style,
            dialog_colors,
        );
        let muted = Style::default().fg(colors.artist);
        let active = Style::default().fg(colors.accent).bold();
        let title = Style::default().fg(colors.title);
        let input = row(body, 2);
        if input.width >= 5 && !input.is_empty() {
            let has_count = input.width >= 32 && !query.is_empty();
            let count = if has_count {
                format!(" {}", entries.len())
            } else {
                String::new()
            };
            let input_width = usize::from(input.width) - count.width();
            let text = if query.is_empty() {
                "Search actions, screens or settings"
            } else {
                query
            };
            let text = ui::ellipsize(text, input_width.saturating_sub(5));
            frame.render_widget(
                Block::new().style(
                    chrome::selection(colors).remove_modifier(ratatui::style::Modifier::BOLD),
                ),
                input,
            );
            let line = Line::from(vec![
                Span::raw(" "),
                Span::styled(text, if query.is_empty() { muted } else { title }),
                Span::styled("▏", active),
            ]);
            frame.render_widget(
                Paragraph::new(line),
                Rect {
                    width: input_width as u16,
                    ..input
                },
            );
            if has_count {
                ui::text(
                    frame,
                    Rect {
                        x: input.x + input_width as u16,
                        width: count.len() as u16,
                        ..input
                    },
                    &count,
                    muted,
                    false,
                );
            }
        }
        let selected = self.palette_row.min(entries.len().saturating_sub(1));
        let selection_theme = self
            .palette_selection_at
            .filter(|_| !config.startup.motion_reduced())
            .map_or(colors, |start| {
                let phase =
                    (now.saturating_duration_since(start).as_secs_f32() / 0.095).clamp(0., 1.);
                Theme {
                    selection: theme::blend_color(colors.title, colors.selection, phase),
                    ..colors
                }
            });
        if body.height >= 12 {
            let detail_y = body.height - 6;
            let slots = usize::from(detail_y.saturating_sub(5));
            let mut start = selected;
            let mut needed = 2usize;
            while start > 0 {
                let rows = 1 + usize::from(group(start) != group(start - 1));
                if needed + rows > slots {
                    break;
                }
                start -= 1;
                needed += rows;
            }
            let mut y = 4;
            let mut previous = "";
            let mut end = start;
            for (i, entry) in entries.iter().enumerate().skip(start) {
                let current_group = group(i);
                if current_group != previous {
                    if usize::from(y - 4) + 1 >= slots {
                        break;
                    }
                    chrome::heading(frame, row(body, y), current_group, colors);
                    y += 1;
                    previous = current_group;
                }
                if usize::from(y - 4) >= slots {
                    break;
                }
                let region = row(body, y);
                let disabled = self.disabled_command(&entry.target).is_some();
                let pinned = self.pinned_commands.contains(&entry.target.pin_id());
                let key = entry.key(&config.keybindings).unwrap_or_default();
                let hint = if disabled {
                    "Unavailable"
                } else {
                    key.as_str()
                };
                let width = if region.width >= 32 { 13 } else { 0 };
                let label = Rect {
                    width: region.width.saturating_sub(width),
                    ..region
                };
                let style = if i == selected {
                    let style = chrome::selection(selection_theme);
                    frame.render_widget(Block::new().style(style), region);
                    style
                } else if disabled {
                    muted
                } else {
                    title
                };
                let suffix = if pinned && !query.is_empty() {
                    " · Pinned"
                } else {
                    ""
                };
                let label_text = format!(
                    "{} {}{suffix}",
                    if i == selected { "›" } else { " " },
                    entry.title
                );
                ui::text(frame, label, &label_text, style, false);
                if width != 0 && !hint.is_empty() {
                    let padding = if disabled { 1 } else { 3 };
                    let hint = ui::ellipsize(hint, usize::from(width) - padding);
                    let value = if disabled {
                        hint.into_owned()
                    } else {
                        format!(" {hint} ")
                    };
                    let cells = value.width() as u16;
                    ui::text(
                        frame,
                        Rect {
                            x: region.right() - cells - 1,
                            width: cells,
                            ..region
                        },
                        &value,
                        if disabled {
                            muted
                        } else {
                            chrome::key_style(colors)
                        },
                        false,
                    );
                }
                end = i + 1;
                y += 1;
            }
            if !entries.is_empty() && (start > 0 || end < entries.len()) {
                let scroll = format!(
                    "{}{}  {} / {}",
                    if start > 0 { "↑" } else { " " },
                    if end < entries.len() { "↓" } else { " " },
                    selected + 1,
                    entries.len()
                );
                frame.render_widget(
                    Paragraph::new(scroll).right_aligned().style(muted),
                    row(body, detail_y - 1),
                );
            }
            chrome::rule(frame, row(body, detail_y), colors);
            if let Some(entry) = entries.get(selected) {
                ui::text(
                    frame,
                    row(body, detail_y + 1),
                    &entry.title,
                    title.bold(),
                    false,
                );
                let detail = self.disabled_command(&entry.target).unwrap_or(entry.detail);
                frame.render_widget(
                    Paragraph::new(detail)
                        .style(muted)
                        .wrap(Wrap { trim: true }),
                    Rect {
                        height: 2,
                        ..row(body, detail_y + 2)
                    },
                );
            } else {
                ui::text(
                    frame,
                    row(body, 4),
                    "No matching commands",
                    title.bold(),
                    false,
                );
                ui::text(
                    frame,
                    row(body, detail_y + 2),
                    "Ctrl+U clears the search",
                    muted,
                    false,
                );
            }
        } else if body.height >= 5 {
            ui::text(
                frame,
                row(body, 3),
                entries
                    .get(selected)
                    .map_or("No matching commands", |entry| entry.title.as_str()),
                active,
                false,
            );
        }
        let mut hints = vec![("↑↓", "Browse"), ("Esc", "Close")];
        if let Some(entry) = entries.get(selected) {
            if self.disabled_command(&entry.target).is_none() {
                hints.insert(1, ("Enter", "Run"));
            }
            hints.push((
                "F2",
                if self.pinned_commands.contains(&entry.target.pin_id()) {
                    "Unpin"
                } else {
                    "Pin"
                },
            ));
        }
        if !query.is_empty() {
            hints.push(("Ctrl+U", "Clear"));
        }
        chrome::dialog_keys(frame, body, &hints, colors);
        window
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::{Terminal, backend::TestBackend};

    #[test]
    fn footer_stays_put_while_search_and_scroll_change() {
        for (w, h) in [(80, 24), (100, 30), (120, 40), (160, 50)] {
            let mut terminal = Terminal::new(TestBackend::new(w, h)).unwrap();
            let mut launcher = Launcher::new(false);
            let mut config = Config::default();
            config.startup.reduced_motion = true;
            launcher.open_palette(std::path::Path::new("."));
            let draw = |terminal: &mut Terminal<TestBackend>, launcher: &Launcher| {
                let mut modal = Rect::default();
                terminal
                    .draw(|frame| {
                        modal = launcher.overlay(
                            frame,
                            &config,
                            theme::default_theme(),
                            None,
                            None,
                            Instant::now(),
                        );
                    })
                    .unwrap();
                let buffer = terminal.backend().buffer();
                let row = (modal.x..modal.right())
                    .map(|x| buffer[(x, modal.bottom() - 2)].symbol())
                    .collect::<String>();
                assert!(row.contains("Esc") && row.contains("Close"));
                modal
            };
            let initial = draw(&mut terminal, &launcher);
            launcher.palette_row = launcher.palette_entries.len() - 1;
            assert_eq!(initial, draw(&mut terminal, &launcher));
            launcher.editing = Some(super::super::Editing::Palette("theme".into()));
            launcher.palette_row = 0;
            launcher.filter_commands();
            assert_eq!(initial, draw(&mut terminal, &launcher));
        }
    }
}

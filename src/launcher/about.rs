use ratatui::{
    Frame,
    layout::Rect,
    style::Style,
    text::{Line, Span},
    widgets::{Block, Paragraph},
};

use super::{
    Launcher,
    screens::{below, row},
};
use crate::{
    theme::Theme,
    ui::{self, branding, chrome},
};

pub(super) const LINKS: [(&str, &str, &str); 5] = [
    (
        "Open repository",
        "Source code and releases",
        env!("CARGO_PKG_REPOSITORY"),
    ),
    (
        "Report an issue",
        "Bugs and suggestions",
        concat!(env!("CARGO_PKG_REPOSITORY"), "/issues/new/choose"),
    ),
    (
        "View contributors",
        "People who build Spotty",
        concat!(env!("CARGO_PKG_REPOSITORY"), "/graphs/contributors"),
    ),
    (
        "View license",
        "MIT license for the code",
        concat!(env!("CARGO_PKG_REPOSITORY"), "/blob/main/LICENSE"),
    ),
    (
        "View documentation",
        "Setup and configuration",
        concat!(env!("CARGO_PKG_REPOSITORY"), "/tree/main/docs"),
    ),
];

impl Launcher {
    pub(super) fn about(&self, frame: &mut Frame<'_>, body: Rect, theme: Theme) {
        let title = Style::default().fg(theme.title).bold();
        let muted = Style::default().fg(theme.artist);
        let version = concat!("v", env!("CARGO_PKG_VERSION"));
        let identity = Line::from(vec![
            Span::styled("Spotty TUI", title),
            Span::raw("  "),
            Span::styled(version, Style::default().fg(theme.accent)),
        ]);
        frame.render_widget(Paragraph::new(identity), row(body, 0));
        ui::text(frame, row(body, 1), branding::TAGLINE, muted, false);
        let description = Paragraph::new("A music companion for Linux desktop players.")
            .style(Style::default().fg(theme.title))
            .wrap(ratatui::widgets::Wrap { trim: true });
        let short = body.height < 14;
        let description_row = if short { 2 } else { 3 };
        let description_height = if body.width >= 44 { 1 } else { 2 };
        if body.height > description_row {
            frame.render_widget(
                description,
                Rect {
                    height: (body.height - description_row).min(description_height),
                    ..row(body, description_row)
                },
            );
        }

        let panel = below(
            body,
            description_row + description_height + u16::from(!short),
        );
        let columns = panel.width >= 84;
        let details_height = if panel.height >= 10 {
            4
        } else if panel.height >= 6 {
            3
        } else {
            0
        };
        let details = if columns {
            Rect {
                width: panel.width / 2 - 8,
                ..panel
            }
        } else {
            Rect {
                height: details_height,
                ..panel
            }
        };
        let links = if columns {
            let offset = details.width + 4;
            Rect {
                x: panel.x + offset,
                width: panel.width - offset,
                ..panel
            }
        } else {
            below(panel, details.height + u16::from(panel.height >= 11))
        };

        if details.height != 0 {
            let technology = "Rust and Ratatui · MPRIS over D-Bus";
            let author = "wintercraxker and contributors";
            if details.height >= 4 {
                chrome::heading(frame, row(details, 0), "Project", theme);
                for (i, text) in [technology, author, "MIT License"].into_iter().enumerate() {
                    ui::text(frame, row(details, i as u16 + 1), text, muted, false);
                }
            } else {
                ui::text(frame, row(details, 0), technology, muted, false);
                ui::text(frame, row(details, 1), author, muted, false);
                ui::text(frame, row(details, 2), "MIT License", muted, false);
            }
        }

        chrome::heading(frame, row(links, 0), "Project links", theme);
        let links = below(links, 1);
        let visible = usize::from(links.height).min(LINKS.len());
        let current = self.selected.min(LINKS.len() - 1);
        let start = current.saturating_sub(visible.saturating_sub(1));
        for (i, &(name, detail, _)) in LINKS.iter().enumerate().skip(start).take(visible) {
            let area = row(links, (i - start) as u16);
            let selected = current == i;
            let style = if selected {
                chrome::selection(theme)
            } else {
                Style::default().fg(theme.title)
            };
            if selected {
                frame.render_widget(Block::new().style(style), area);
            }
            let label = format!("{} {name}", if selected { "›" } else { " " });
            let line = if area.width >= 47 {
                Line::from(vec![
                    Span::styled(format!("{label:<23}"), style),
                    Span::styled(detail, style.fg(theme.artist)),
                ])
            } else {
                Line::styled(label, style)
            };
            frame.render_widget(Paragraph::new(line), area);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::{Terminal, backend::TestBackend};

    #[test]
    fn identity_and_links_fit_in_wide_and_compact_views() {
        for (width, height) in [(28, 12), (80, 24), (100, 30), (120, 40), (160, 50)] {
            let launcher = Launcher::new(false);
            let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
            terminal
                .draw(|frame| launcher.about(frame, frame.area(), crate::theme::default_theme()))
                .unwrap();
            let buffer = terminal.backend().buffer();
            let output: String = buffer.content.iter().map(|cell| cell.symbol()).collect();
            assert!(output.contains("Spotty TUI"));
            assert!(output.contains(env!("CARGO_PKG_VERSION")));
            assert!(output.contains("Open repository"));
            assert!(!output.contains("_____"));
            if width >= 80 {
                assert!(output.contains("MIT License"));
                assert!(output.contains("View documentation"));
            }
            assert!(!output.contains("Cygames") && !output.contains("Agnes"));
        }
    }
}

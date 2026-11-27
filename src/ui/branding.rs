use ratatui::{Frame, layout::Rect, style::Style, text::Line, widgets::Paragraph};

use crate::theme::Theme;

pub const TAGLINE: &str = "Your music, your terminal.";
pub fn line_at(area: Rect, index: u16) -> Rect {
    if index >= area.height {
        return Rect::default();
    }
    Rect::new(area.x, area.y + index, area.width, 1)
}

pub fn fitted(area: Rect, ratio: f32) -> Rect {
    let height = area
        .height
        .min((f32::from(area.width) / ratio).round() as u16);
    let width = area.width.min((f32::from(height) * ratio).round() as u16);
    Rect::new(
        area.x + (area.width - width) / 2,
        area.y + (area.height - height) / 2,
        width,
        height,
    )
}

const TITLE_STEP: std::time::Duration = std::time::Duration::from_millis(105);

pub fn title_deadline(
    start: std::time::Instant,
    now: std::time::Instant,
) -> Option<std::time::Instant> {
    (1..=7)
        .map(|step| start + TITLE_STEP * step)
        .find(|deadline| *deadline > now)
}

pub fn spotty(
    frame: &mut Frame<'_>,
    area: Rect,
    theme: Theme,
    elapsed: Option<std::time::Duration>,
) {
    use ratatui::text::Span;
    if area.width < 6 || area.is_empty() {
        super::chrome::heading(frame, area, "SPOTTY", theme);
        return;
    }
    let step = elapsed.map_or(7, |time| time.as_millis() / TITLE_STEP.as_millis());
    let line = Line::from(
        "SPOTTY"
            .chars()
            .enumerate()
            .map(|(index, letter)| {
                let age = step as i128 - index as i128;
                let (symbol, color) = match age {
                    i128::MIN..=-1 => (' ', theme.heading),
                    0 => (letter, theme.accent),
                    1 => (
                        letter,
                        crate::theme::blend_color(theme.heading, theme.accent, 0.45),
                    ),
                    _ => (letter, theme.heading),
                };
                Span::styled(symbol.to_string(), Style::default().fg(color).bold())
            })
            .collect::<Vec<_>>(),
    );
    frame.render_widget(Paragraph::new(line), area);
}

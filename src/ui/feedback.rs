use std::time::{Duration, Instant};

use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Style},
    text::{Line, Span},
    widgets::Paragraph,
};

use crate::theme::{Theme, blend_color};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Success,
    Error,
    Warning,
    Information,
    Loading,
}

impl Kind {
    pub fn ink(self, theme: Theme) -> Color {
        let marker = match self {
            Self::Success => Color::Rgb(166, 227, 161),
            Self::Error => Color::Rgb(243, 139, 168),
            Self::Warning => Color::Rgb(249, 226, 175),
            Self::Information => return theme.notification,
            Self::Loading => return theme.accent,
        };
        match theme.title {
            Color::Rgb(..) => blend_color(theme.title, marker, 0.72),
            _ => theme.notification,
        }
    }
}

#[derive(Clone)]
pub struct Notice {
    pub kind: Kind,
    pub text: String,
    began: Instant,
}

const STEP: Duration = Duration::from_millis(125);
const SPINNER: [&str; 8] = ["⠋", "⠙", "⠹", "⠸", "⠴", "⠦", "⠧", "⠇"];

impl Notice {
    pub fn new(kind: Kind, text: impl Into<String>) -> Self {
        Self {
            kind,
            text: text.into(),
            began: Instant::now(),
        }
    }

    pub fn deadline(&self, now: Instant, reduced_motion: bool) -> Option<Instant> {
        if self.kind == Kind::Loading {
            if reduced_motion {
                return None;
            }
            let ticks = now.saturating_duration_since(self.began).as_millis() / STEP.as_millis();
            return Some(self.began + STEP * (ticks as u32 + 1));
        }
        Some(
            self.began
                + Duration::from_secs(match self.kind {
                    Kind::Error => 12,
                    Kind::Warning => 8,
                    _ => 5,
                }),
        )
    }

    pub fn visible(&self, now: Instant) -> bool {
        self.kind == Kind::Loading || self.deadline(now, false).is_some_and(|at| now < at)
    }

    pub fn draw(
        &self,
        frame: &mut Frame<'_>,
        area: Rect,
        theme: Theme,
        now: Instant,
        reduced_motion: bool,
    ) {
        if area.is_empty() {
            return;
        }
        let glyph = match self.kind {
            Kind::Success => "✓",
            Kind::Error => "×",
            Kind::Warning => "!",
            Kind::Information => "·",
            Kind::Loading if reduced_motion => "…",
            Kind::Loading => {
                SPINNER[(now.saturating_duration_since(self.began).as_millis() / STEP.as_millis())
                    as usize
                    % SPINNER.len()]
            }
        };
        let text = super::ellipsize(&self.text, usize::from(area.width.saturating_sub(2)));
        let ink = Style::default().fg(self.kind.ink(theme));
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(glyph, ink.bold()),
                Span::raw(" "),
                Span::styled(text, ink),
            ])),
            area,
        );
    }
}

/// The notification row stays reserved even when there is no message.
pub fn regions(screen: Rect) -> (Rect, Rect) {
    if screen.height < 4 {
        return (screen, Rect::default());
    }
    let margin = u16::from(screen.width >= 44) * 2;
    let content = Rect {
        height: screen.height - 1,
        ..screen
    };
    let line = Rect::new(
        screen.x + margin,
        content.bottom(),
        screen.width - margin * 2,
        1,
    );
    (content, line)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_visible_loading_notices_schedule_animation() {
        let now = Instant::now();
        let loading = Notice {
            began: now,
            kind: Kind::Loading,
            text: "Testing".into(),
        };
        assert_eq!(loading.deadline(now, true), None);
        assert_eq!(loading.deadline(now + STEP, false), Some(now + STEP * 2));
        let error = Notice {
            kind: Kind::Error,
            ..loading
        };
        assert!(error.visible(now + Duration::from_secs(8)));
        assert!(!error.visible(now + Duration::from_secs(12)));
    }

    #[test]
    fn feedback_row_does_not_overlap_content_or_displace_compact_windows() {
        let (content, row) = regions(Rect::new(0, 0, 80, 24));
        assert_eq!(row.y, 23);
        assert!(!content.intersects(row));
        assert!(regions(Rect::new(0, 0, 20, 3)).1.is_empty());
    }
}

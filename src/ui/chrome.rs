use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Paragraph},
};
use unicode_width::UnicodeWidthStr;

use crate::theme::{Theme, palette::mix};

pub type Hint<'a> = (&'a str, &'a str);

pub fn selection(theme: Theme) -> Style {
    let style = Style::default().fg(theme.selection).bold();
    match (theme.surface, theme.selection) {
        (Color::Rgb(r, g, b), Color::Rgb(x, y, z)) => {
            style.bg(Color::from(mix([r, g, b], [x, y, z], 0.14)))
        }
        _ => style.add_modifier(Modifier::UNDERLINED),
    }
}

pub fn key_style(theme: Theme) -> Style {
    selection(Theme {
        selection: theme.keycap,
        ..theme
    })
}

pub fn heading(frame: &mut Frame<'_>, area: Rect, text: &str, theme: Theme) {
    super::text(
        frame,
        area,
        text,
        Style::default().fg(theme.heading).bold(),
        false,
    );
}

pub fn page_title(frame: &mut Frame<'_>, area: Rect, title: &str, theme: Theme) {
    let prefix = "SPOTTY  /  ";
    if area.width < prefix.width() as u16 + 14 {
        heading(frame, area, title, theme);
        return;
    }
    let title = super::ellipsize(title, usize::from(area.width) - prefix.width());
    let line = Line::from(vec![
        Span::styled(prefix, Style::default().fg(theme.album)),
        Span::styled(title, Style::default().fg(theme.heading).bold()),
    ]);
    frame.render_widget(Paragraph::new(line), area);
}

pub fn rule(frame: &mut Frame<'_>, area: Rect, theme: Theme) {
    if !area.is_empty() {
        frame.render_widget(
            Paragraph::new("─".repeat(usize::from(area.width)))
                .style(Style::default().fg(theme.progress_empty)),
            area,
        );
    }
}

pub fn notice(frame: &mut Frame<'_>, area: Rect, message: &str, theme: Theme) {
    let style = selection(Theme {
        selection: theme.notification,
        ..theme
    });
    if !area.is_empty() {
        frame.render_widget(Block::new().style(style), area);
        super::text(frame, area, &format!("  {message}"), style, false);
    }
}

/// Places complete key and action pairs in priority order. Return their hit boxes
/// so mouse actions and the rendered label always agree after a resize.
pub fn keycaps<'a, T: Copy>(
    frame: &mut Frame<'_>,
    area: Rect,
    items: impl IntoIterator<Item = (T, Hint<'a>)>,
    theme: Theme,
    centered: bool,
) -> Vec<(Rect, T)> {
    if area.is_empty() {
        return Vec::new();
    }
    let width = usize::from(area.width);
    let mut used = 0;
    let mut spans = Vec::new();
    let mut hits = Vec::new();
    for (action, (key, label)) in items {
        let group = key.width() + label.width() + 3;
        let gap = if spans.is_empty() { 0 } else { 2 };
        if group + gap + used > width {
            continue;
        }
        if gap > 0 {
            spans.push(Span::raw("  "));
        }
        used += gap;
        spans.push(Span::styled(format!(" {key} "), key_style(theme)));
        spans.push(Span::styled(
            format!(" {label}"),
            Style::default().fg(theme.title),
        ));
        hits.push((
            Rect::new(area.x + used as u16, area.y, group as u16, 1),
            action,
        ));
        used += group;
    }
    let mut line = Line::from(spans);
    if centered {
        line = line.centered();
        let offset = ((width - used) / 2) as u16;
        for (rect, _) in &mut hits {
            rect.x += offset;
        }
    }
    frame.render_widget(Paragraph::new(line), area);
    hits
}

pub fn dialog(
    frame: &mut Frame<'_>,
    screen: Rect,
    width: u16,
    height: u16,
    title: &str,
    border: crate::config::Border,
    theme: Theme,
) -> (Rect, Rect) {
    let width = screen.width.min(width);
    let height = screen.height.min(height);
    let window = Rect::new(
        screen.x + (screen.width - width) / 2,
        screen.y + (screen.height - height) / 2,
        width,
        height,
    );
    // Dim the surrounding text without changing its geometry.
    frame
        .buffer_mut()
        .set_style(screen, Style::default().add_modifier(Modifier::DIM));
    frame.render_widget(ratatui::widgets::Clear, window);
    let framed = window.width >= 12 && window.height >= 4;
    super::panel(frame, window, framed, border, theme);
    let inset = u16::from(framed);
    let interior = window.inner(ratatui::layout::Margin::new(inset * 2, inset));
    heading(frame, super::branding::line_at(interior, 0), title, theme);
    (window, interior)
}

pub fn input(frame: &mut Frame<'_>, area: Rect, value: &str, prompt: &str, theme: Theme) {
    if area.is_empty() {
        return;
    }
    let style = Style::default().fg(theme.title).bg(theme.background);
    frame.render_widget(Block::new().style(style), area);
    let prompt = if value.is_empty() { prompt } else { value };
    let line = Line::from(vec![
        Span::styled("  /  ", Style::default().fg(theme.accent).bold()),
        Span::raw(super::ellipsize(
            prompt,
            usize::from(area.width.saturating_sub(6)),
        )),
        Span::styled("▏", Style::default().fg(theme.accent)),
    ]);
    frame.render_widget(Paragraph::new(line).style(style), area);
}

pub fn columns(
    frame: &mut Frame<'_>,
    area: Rect,
    category: &str,
    title: &str,
    key: &str,
    selected: bool,
    theme: Theme,
) {
    if area.is_empty() {
        return;
    }
    let style = if selected {
        selection(theme)
    } else {
        Style::default().fg(theme.title)
    };
    frame.render_widget(Block::new().style(style), area);
    let category_width = if area.width >= 32 { 13 } else { 0 };
    let key_width = if area.width >= 21 && !key.is_empty() {
        (key.width() as u16 + 2).min(16).min(area.width / 3)
    } else {
        0
    };
    let width = area.width.saturating_sub(category_width + key_width);
    let marker = if selected { "▎ " } else { "  " };
    let label = super::ellipsize(title, usize::from(width.saturating_sub(2)));
    super::text(
        frame,
        Rect::new(area.x, area.y, width, 1),
        &format!("{marker}{label}"),
        style,
        false,
    );
    if category_width != 0 {
        super::text(
            frame,
            Rect::new(area.x + width, area.y, category_width, 1),
            category,
            style.fg(theme.album),
            false,
        );
    }
    if key_width != 0 {
        let key_style = Style::default().fg(theme.keycap).bg(theme.background);
        let label = format!(
            " {} ",
            super::ellipsize(key, usize::from(key_width.saturating_sub(2)))
        );
        let key = Rect::new(area.right() - key_width, area.y, key_width, 1);
        super::text(frame, key, &label, key_style, true);
    }
}

pub fn dialog_keys(frame: &mut Frame<'_>, area: Rect, hints: &[Hint<'_>], theme: Theme) {
    if area.height >= 4 {
        keycaps(
            frame,
            super::branding::line_at(area, area.height - 1),
            hints.iter().copied().map(|hint| ((), hint)),
            theme,
            false,
        );
    }
}

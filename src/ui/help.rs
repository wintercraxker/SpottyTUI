use ratatui::{Frame, layout::Rect, style::Style};

use crate::{
    cli::View,
    input::{Action, Bindings},
    player::Command,
    theme::Theme,
};

use super::{chrome, panel, text};
use crate::config::Appearance;

pub fn draw(
    frame: &mut Frame<'_>,
    screen: Rect,
    keys: &Bindings,
    theme: Theme,
    appearance: &Appearance,
    seek_seconds: u16,
    scroll: &mut usize,
) {
    let keys_for = |action| {
        let bindings = keys.keys(action);
        if bindings.is_empty() {
            "Unbound".to_owned()
        } else {
            bindings.join(" / ")
        }
    };
    let entries = [
        (None, "Playback".into()),
        (Some(Action::Player(Command::Toggle)), "Play / Pause".into()),
        (Some(Action::Player(Command::Next)), "Next track".into()),
        (
            Some(Action::Player(Command::Previous)),
            "Previous track".into(),
        ),
        (
            Some(Action::Player(Command::VolumeUp)),
            "Raise volume".into(),
        ),
        (
            Some(Action::Player(Command::VolumeDown)),
            "Lower volume".into(),
        ),
        (
            Some(Action::Player(Command::SeekBackward)),
            format!("Back {seek_seconds}s"),
        ),
        (
            Some(Action::Player(Command::SeekForward)),
            format!("Forward {seek_seconds}s"),
        ),
        (
            Some(Action::Player(Command::Shuffle)),
            "Toggle shuffle".into(),
        ),
        (Some(Action::Player(Command::Repeat)), "Cycle repeat".into()),
        (
            Some(Action::Player(Command::Mute)),
            "Mute / restore volume".into(),
        ),
        (None, "Player views".into()),
        (Some(Action::View(View::Classic)), "Classic".into()),
        (Some(Action::View(View::Mini)), "Mini".into()),
        (Some(Action::View(View::Focus)), "Focus".into()),
        (Some(Action::View(View::Zen)), "Zen".into()),
        (Some(Action::View(View::Spectrum)), "Spectrum".into()),
        (Some(Action::View(View::CompactBar)), "Compact Bar".into()),
        (None, "Application".into()),
        (Some(Action::Menu), "Main menu".into()),
        (Some(Action::Themes), "Theme Studio".into()),
        (Some(Action::Settings), "Settings".into()),
        (Some(Action::Players), "Media players".into()),
        (Some(Action::Lyrics), "Lyrics".into()),
        (Some(Action::Help), "Help".into()),
        (Some(Action::Quit), "Quit".into()),
    ];
    let width = screen.width.min(62);
    let border = appearance.show_borders && screen.height >= 6 && width >= 14;
    let edge = u16::from(border);
    let height = screen.height.min(entries.len() as u16 + 3 + edge * 2);
    let area = Rect::new(
        screen.x + (screen.width - width) / 2,
        screen.y + (screen.height - height) / 2,
        width,
        height,
    );
    panel(frame, area, border, appearance.border_style, theme);
    let inner = area.inner(ratatui::layout::Margin::new(edge, edge));
    let row = |offset| Rect::new(inner.x, inner.y + offset, inner.width, 1);
    if inner.height == 0 {
        return;
    }
    let has_title = u16::from(inner.height >= 4) + u16::from(inner.height >= 10);
    let has_footer = u16::from(inner.height >= 2);
    let entry_count = entries.len();
    let available = usize::from(inner.height - has_title - has_footer);
    *scroll = (*scroll).min(entries.len().saturating_sub(available));
    if has_title > 0 {
        chrome::page_title(frame, row(0), "Keyboard shortcuts", theme);
        if has_title == 2 {
            chrome::rule(frame, row(1), theme);
        }
    }
    for (offset, (action, label)) in entries
        .into_iter()
        .skip(*scroll)
        .take(available)
        .enumerate()
    {
        let area = row(offset as u16 + has_title);
        if let Some(action) = action {
            let shortcut = keys_for(action);
            if chrome::keycaps(
                frame,
                area,
                [((), (shortcut.as_str(), label.as_str()))],
                theme,
                false,
            )
            .is_empty()
            {
                text(
                    frame,
                    area,
                    &format!("{shortcut}  {label}"),
                    Style::default().fg(theme.title),
                    false,
                );
            }
        } else {
            chrome::heading(frame, area, &label, theme);
        }
    }
    if has_footer > 0 {
        let hints = [("Esc", "Close"), ("↑↓", "Scroll")];
        chrome::keycaps(
            frame,
            row(inner.height - 1),
            hints
                .into_iter()
                .take(if available < entry_count { 2 } else { 1 })
                .map(|hint| ((), hint)),
            theme,
            false,
        );
    }
}

pub fn scroll(event: &crossterm::event::Event, offset: &mut usize) -> bool {
    use crossterm::event::{Event, KeyCode, KeyEventKind, KeyModifiers};
    let Event::Key(key) = event else { return false };
    if key.kind != KeyEventKind::Press || key.modifiers != KeyModifiers::NONE {
        return false;
    }
    *offset = match key.code {
        KeyCode::Up => offset.saturating_sub(1),
        KeyCode::Down => offset.saturating_add(1),
        KeyCode::PageUp => offset.saturating_sub(5),
        KeyCode::PageDown => offset.saturating_add(5),
        _ => return false,
    };
    true
}

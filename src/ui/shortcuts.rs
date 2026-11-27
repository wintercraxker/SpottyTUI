use ratatui::{Frame, layout::Rect};

use crate::{
    cli::View,
    input::{Action, Bindings},
    player::{Command, Playback, Snapshot},
    theme::Theme,
};

pub fn bar(
    frame: &mut Frame<'_>,
    area: Rect,
    view: View,
    player: Option<&Snapshot>,
    keys: &Bindings,
    theme: Theme,
) -> Vec<(Rect, Action)> {
    let play = if player.is_some_and(|player| player.playback == Playback::Playing) {
        "Pause"
    } else {
        "Play"
    };
    let items = [
        (Action::Player(Command::Toggle), play),
        (Action::Menu, "Menu"),
        (Action::Help, "Help"),
        (Action::Player(Command::Next), "Next"),
        (Action::Player(Command::Previous), "Previous"),
        (Action::Lyrics, "Lyrics"),
        (Action::Quit, "Quit"),
    ];
    let count = match view {
        View::Focus | View::Zen | View::CompactBar => 3,
        View::Mini => 4,
        _ => 6,
    };
    super::chrome::keycaps(
        frame,
        area,
        items.into_iter().take(count).filter_map(|(action, label)| {
            if let Action::Player(command) = action
                && !player.is_some_and(|player| player.allowed(command))
            {
                return None;
            }
            let key = keys.keys(action).first()?;
            Some((action, (key.as_str(), label)))
        }),
        theme,
        true,
    )
}

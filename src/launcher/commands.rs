use std::collections::VecDeque;

use crate::{
    cli::View,
    input::{Action, Bindings},
    player::Command,
};

use super::{HOME, Page, settings};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    Page(Page),
    View(View),
    Control(Command),
    Theme(String),
    Sleep,
    DiscordTest,
    Setting(usize, usize),
    RecentTracks,
    Track(crate::track_state::Action),
}

pub struct Entry {
    pub target: Target,
    pub category: &'static str,
    pub title: String,
    pub detail: &'static str,
    pub shortcut: Option<Action>,
}

impl Entry {
    pub fn key(&self, bindings: &Bindings) -> Option<String> {
        self.shortcut
            .and_then(|key| bindings.keys(key).first().cloned())
    }
}

pub fn search(query: &str, page: Page, themes: &[String], recent: &VecDeque<Target>) -> Vec<Entry> {
    let pages = HOME
        .iter()
        .copied()
        .chain([
            (Page::Setup, "First-run setup", "Choose startup preferences"),
            (Page::Help, "Keyboard shortcuts", "Browse configurable keys"),
        ])
        .map(|(page, title, detail)| Entry {
            target: Target::Page(page),
            category: "Workspace",
            title: title.into(),
            detail,
            shortcut: match page {
                Page::Themes => Some(Action::Themes),
                Page::Settings => Some(Action::Settings),
                Page::Players => Some(Action::Players),
                Page::Help => Some(Action::Help),
                Page::Lyrics => Some(Action::Lyrics),
                _ => None,
            },
        });

    let views = settings::VIEWS.iter().map(|&(view, title)| Entry {
        target: Target::View(view),
        category: "Views",
        title: format!("{title} view"),
        detail: "Switch the player layout",
        shortcut: Some(Action::View(view)),
    });

    let controls = [
        (Command::Toggle, "Play / pause"),
        (Command::Next, "Next track"),
        (Command::Previous, "Previous track"),
        (Command::SeekForward, "Seek forward"),
        (Command::SeekBackward, "Seek backward"),
        (Command::VolumeUp, "Volume up"),
        (Command::VolumeDown, "Volume down"),
        (Command::Mute, "Mute / unmute"),
        (Command::Shuffle, "Toggle shuffle"),
        (Command::Repeat, "Cycle repeat"),
    ]
    .into_iter()
    .map(|(command, title)| Entry {
        target: Target::Control(command),
        category: "Playback",
        title: title.into(),
        detail: "Control the connected MPRIS player",
        shortcut: Some(Action::Player(command)),
    });

    let picks = themes.iter().map(|name| Entry {
        target: Target::Theme(name.clone()),
        category: "Themes",
        title: name.replace('-', " "),
        detail: "Apply for this session",
        shortcut: None,
    });

    let timer = Entry {
        target: Target::Sleep,
        category: "Playback",
        title: "Sleep timer".into(),
        detail: "Set or cancel automatic pause",
        shortcut: None,
    };
    let query = query.trim().to_lowercase();
    let search_settings = !query.is_empty();
    let preferences = settings::CATEGORIES
        .iter()
        .enumerate()
        .flat_map(|(category, title)| {
            settings::fields(category)
                .iter()
                .enumerate()
                .filter(move |(_, field)| field.binding.is_none() && search_settings)
                .map(move |(row, field)| Entry {
                    target: Target::Setting(category, row),
                    category: "Settings",
                    title: format!("{} · {title}", field.label),
                    detail: field.description(),
                    shortcut: None,
                })
        });
    let discord_test = Entry {
        target: Target::DiscordTest,
        title: "Test Rich Presence".into(),
        category: "Diagnostics",
        detail: "Briefly publish a labelled test activity through the Discord desktop client",
        shortcut: None,
    };
    let local = [
        (
            Target::RecentTracks,
            "Recent tracks",
            "Open recent recordings in local history",
        ),
        (
            Target::Track(crate::track_state::Action::Favorite),
            "Toggle song favorite",
            "Save or remove the current song in your local favorites",
        ),
        (
            Target::Track(crate::track_state::Action::Mark),
            "Save playback marker",
            "Remember the current position for this song",
        ),
        (
            Target::Track(crate::track_state::Action::GoTo),
            "Jump to playback marker",
            "Seek to this song’s marker if the player supports seeking",
        ),
        (
            Target::Track(crate::track_state::Action::Clear),
            "Clear playback marker",
            "Remove this song’s local playback marker",
        ),
    ]
    .into_iter()
    .map(|(target, title, detail)| Entry {
        target,
        title: title.into(),
        detail,
        category: "Local",
        shortcut: None,
    });
    let mut results: Vec<_> = pages
        .chain(views)
        .chain(controls)
        .chain([timer, discord_test])
        .chain(picks)
        .chain(local)
        .chain(preferences)
        .enumerate()
        .filter_map(|(ordinal, entry)| {
            let text = entry.title.to_lowercase();
            let haystack = format!(
                "{} {text} {}",
                entry.category.to_lowercase(),
                entry.detail.to_lowercase()
            );
            let score = if query.is_empty() {
                let recent_rank = recent.iter().position(|target| *target == entry.target);
                recent_rank.map_or(0, |pos| 100 - pos as i32)
                    + i32::from(page == Page::Player && entry.category == "Playback") * 10
            } else if text == query
                || text
                    .split_once(" · ")
                    .is_some_and(|(label, _)| label == query)
            {
                300
            } else if text.starts_with(&query) {
                230
            } else if text.contains(&query) {
                180
            } else if haystack.contains(&query) {
                130
            } else if query.contains(' ')
                && query.split_whitespace().all(|word| haystack.contains(word))
            {
                110
            } else {
                fuzzy(&text, &query).or_else(|| fuzzy(&haystack, &query).map(|score| score - 15))?
            };
            Some((score, ordinal, entry))
        })
        .collect();
    results.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    results.into_iter().map(|(_, _, entry)| entry).collect()
}

fn fuzzy(haystack: &str, query: &str) -> Option<i32> {
    let mut cursor = haystack.chars().enumerate();
    let mut previous = None;
    let mut score = 90;
    for letter in query.chars().filter(|letter| !letter.is_whitespace()) {
        let (index, _) = cursor.find(|(_, value)| *value == letter)?;
        score += previous.map_or(-(index as i32), |old| 3 - (index - old) as i32);
        previous = Some(index);
    }
    previous.map(|_| score)
}

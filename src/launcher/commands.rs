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
    Tracking(crate::history::Tracking),
    LyricsOffset(Option<i64>),
    SaveLyricsOffset,
    Track(crate::track_state::Action),
}

impl Target {
    pub fn pin_id(&self) -> String {
        match self {
            Self::Page(page) => format!("page:{page:?}"),
            Self::View(view) => format!("view:{view:?}"),
            Self::Control(action) => format!("control:{action:?}"),
            Self::Theme(name) => format!("theme:{name}"),
            Self::Setting(category, row) => format!(
                "setting:{}:{}",
                settings::CATEGORIES[*category],
                settings::fields(*category)[*row].label
            ),
            Self::Track(action) => format!("track:{action:?}"),
            Self::Tracking(mode) => format!("tracking:{mode:?}"),
            Self::LyricsOffset(value) => format!("lyrics:{value:?}"),
            Self::SaveLyricsOffset => "lyrics:save".into(),
            Self::RecentTracks => "history:recent".into(),
            Self::DiscordTest => "system:discord-test".into(),
            Self::Sleep => "playback:sleep".into(),
        }
    }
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

pub fn search(
    query: &str,
    page: Page,
    themes: &[String],
    recent: &VecDeque<Target>,
    pinned: &[String],
) -> Vec<Entry> {
    let query = query.trim().to_lowercase();
    let pin_ids: std::collections::BTreeMap<_, _> = pinned
        .iter()
        .enumerate()
        .map(|(i, id)| (id.as_str(), i))
        .collect();
    let pages = HOME
        .iter()
        .copied()
        .chain([
            (Page::Setup, "First-run setup", "Choose startup preferences"),
            (Page::Help, "Keyboard shortcuts", "Browse configurable keys"),
        ])
        .map(|(page, title, detail)| Entry {
            target: Target::Page(page),
            category: match page {
                Page::Player => "Playback",
                Page::Themes | Page::Layout | Page::Keys | Page::Settings => "Customize",
                Page::Lyrics | Page::Visualizer => "Music",
                Page::History => "Statistics",
                _ => "System",
            },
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
        category: "Playback",
        title: if view == View::Mini {
            "Spotty Mini".into()
        } else {
            format!("{title} view")
        },
        detail: if view == View::Mini {
            "Open the compact Mini player view"
        } else {
            "Switch the player layout"
        },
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
        category: "Customize",
        title: crate::theme::presets::collection_label(name)
            .map_or_else(|| name.replace('-', " "), str::to_owned),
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

    let preferences = settings::CATEGORIES
        .iter()
        .enumerate()
        .flat_map(|(category, title)| {
            settings::fields(category)
                .iter()
                .enumerate()
                .filter(|(_, field)| field.binding.is_none())
                .map(move |(row, field)| Entry {
                    target: Target::Setting(category, row),
                    category: "Customize",
                    title: format!("{} · {title}", field.label),
                    detail: field.description(),
                    shortcut: None,
                })
        });
    let discord_test = Entry {
        target: Target::DiscordTest,
        title: "Test Rich Presence".into(),
        category: "System",
        detail: "Briefly publish a labelled test activity through the Discord desktop client",
        shortcut: None,
    };
    let lyrics = [
        (
            Target::LyricsOffset(Some(100)),
            "Lyrics earlier",
            "Advance lyrics sync by 100 ms",
        ),
        (
            Target::LyricsOffset(Some(-100)),
            "Lyrics later",
            "Delay lyrics sync by 100 ms",
        ),
        (
            Target::LyricsOffset(None),
            "Reset lyrics offset",
            "Restore the global lyrics sync offset",
        ),
        (
            Target::SaveLyricsOffset,
            "Save lyrics offset for track",
            "Keep the timing adjustment for this song",
        ),
    ]
    .into_iter()
    .map(|(target, title, detail)| Entry {
        target,
        title: title.into(),
        category: "Music",
        detail,
        shortcut: None,
    });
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
        category: "Statistics",
        shortcut: None,
    });
    let tracking = [
        (crate::history::Tracking::Automatic, "Tracking automatic"),
        (crate::history::Tracking::Manual, "Tracking manual"),
        (crate::history::Tracking::Disabled, "Tracking disabled"),
    ]
    .map(|(mode, title)| Entry {
        target: Target::Tracking(mode),
        category: "Statistics",
        title: title.into(),
        detail: "Save the local listening history recording mode",
        shortcut: None,
    });
    let mut results: Vec<_> = pages
        .chain(views)
        .chain(controls)
        .chain([timer, discord_test])
        .chain(picks)
        .chain(local)
        .chain(tracking)
        .chain(lyrics)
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
                let pinned_rank = (!pin_ids.is_empty())
                    .then(|| pin_ids.get(entry.target.pin_id().as_str()).copied())
                    .flatten();
                let recent_rank = recent.iter().position(|target| *target == entry.target);
                if let Some(index) = pinned_rank {
                    300 - index as i32
                } else if let Some(index) = recent_rank {
                    200 - index as i32
                } else {
                    if matches!(entry.target, Target::Setting(..) | Target::Theme(_)) {
                        return None;
                    }
                    let groups = if page == Page::Lyrics {
                        ["Music", "Playback", "Customize", "Statistics", "System"]
                    } else {
                        ["Playback", "Music", "Customize", "Statistics", "System"]
                    };
                    100 - groups
                        .iter()
                        .position(|group| *group == entry.category)
                        .unwrap_or(4) as i32
                }
            } else if text == query
                || (query == "mini" && entry.target == Target::View(View::Mini))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn searches_context_aliases_and_dynamic_shortcuts() {
        let recent = VecDeque::new();
        let mini = Target::View(View::Mini);
        assert_eq!(
            search("mini", Page::Player, &[], &recent, &[])[0].target,
            mini
        );
        assert_eq!(
            search("", Page::Player, &[], &recent, &[mini.pin_id()])[0].target,
            mini
        );
        assert!(
            search("lyrics sync", Page::Home, &[], &recent, &[])
                .iter()
                .any(|entry| {
                    entry.target == Target::LyricsOffset(Some(100)) && entry.category == "Music"
                })
        );
        assert!(search("qzxqzxqzxqzx", Page::Home, &[], &recent, &[]).is_empty());
        let next = search("next track", Page::Player, &[], &recent, &[]);
        assert_eq!(
            next[0].key(&Bindings::default()),
            Bindings::default()
                .keys(Action::Player(Command::Next))
                .first()
                .cloned()
        );
    }
}

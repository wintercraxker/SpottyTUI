use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use serde::{Deserialize, Serialize};

use crate::{cli::View, player::Command};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Player(Command),
    View(View),
    Help,
    CloseHelp,
    Menu,
    Lyrics,
    Themes,
    Settings,
    Players,
    Resize,
    Quit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum HistoryAction {
    LastFm,
    Local,
    Period,
    NextSection,
    PreviousSection,
    TrackingMode,
    ToggleTracking,
    Export,
    Delete,
    PreviousPage,
    NextPage,
    RefreshActivity,
    LastFmSettings,
}

impl HistoryAction {
    const DEFAULTS: [(Self, &'static str); 13] = [
        (Self::LastFm, "f"),
        (Self::Local, "l"),
        (Self::Period, "w"),
        (Self::NextSection, "tab"),
        (Self::PreviousSection, "shift+tab"),
        (Self::TrackingMode, "m"),
        (Self::ToggleTracking, "t"),
        (Self::Export, "e"),
        (Self::Delete, "d"),
        (Self::PreviousPage, "["),
        (Self::NextPage, "]"),
        (Self::RefreshActivity, "r"),
        (Self::LastFmSettings, "s"),
    ];
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
struct Key(KeyCode, KeyModifiers);

#[derive(Clone, Deserialize, Serialize)]
#[serde(try_from = "RawBindings", into = "RawBindings")]
pub struct Bindings {
    by_key: HashMap<Key, Action>,
    labels: Vec<(Action, Vec<String>)>,
    raw: RawBindings,
    history: Vec<(Key, HistoryAction, String)>,
}

macro_rules! bindings {
    ($( $name:ident : $action:expr => [$($key:literal),+] ),+ $(,)?) => {
        #[derive(Clone, Deserialize, Serialize)]
        #[serde(default, deny_unknown_fields)]
        struct RawBindings {
            $( $name: Vec<String>, )+
            zen: Option<Vec<String>>,
            spectrum: Option<Vec<String>>,
            compact_bar: Option<Vec<String>>,
            lyrics: Option<Vec<String>>,
            menu: Option<Vec<String>>,
            themes: Option<Vec<String>>,
            settings: Option<Vec<String>>,
            players: Option<Vec<String>>,
            shuffle: Option<Vec<String>>,
            repeat: Option<Vec<String>>,
            mute: Option<Vec<String>>,
            #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
            history: std::collections::BTreeMap<HistoryAction, String>,
        }

        impl Default for RawBindings {
            fn default() -> Self {
                Self { $( $name: vec![$($key.into()),+], )+ zen: None, spectrum: None, compact_bar: None, lyrics: None, menu: None, themes: None, settings: None, players: None, shuffle: None, repeat: None, mute: None, history: Default::default() }
            }
        }

        impl TryFrom<RawBindings> for Bindings {
            type Error = String;

            fn try_from(mut raw: RawBindings) -> Result<Self, String> {
                let mut by_key = HashMap::new();
                let mut labels = Vec::new();
                let mut register = |action, inputs: &[String], field: &str| {
                    let mut group = Vec::new();
                    for value in inputs {
                        let (key, label) = parse(value).map_err(|error| format!("{field}: {error}"))?;
                        if let Some(previous) = by_key.insert(key, action) {
                            return Err(format!("Duplicate key binding {value:?}, already assigned to {previous:?}"));
                        }
                        group.push(label);
                    }
                    labels.push((action, group));
                    Ok(())
                };
                $(register($action, &raw.$name, stringify!($name))?;)+
                let menus = [
                    (Action::View(View::Zen), &mut raw.zen, "zen", "4"),
                    (Action::View(View::Spectrum), &mut raw.spectrum, "spectrum", "5"),
                    (Action::View(View::CompactBar), &mut raw.compact_bar, "compact_bar", "6"),
                    (Action::Lyrics, &mut raw.lyrics, "lyrics", "l"),
                    (Action::Menu, &mut raw.menu, "menu", "m"),
                    (Action::Themes, &mut raw.themes, "themes", "t"),
                    (Action::Settings, &mut raw.settings, "settings", ","),
                    (Action::Players, &mut raw.players, "players", "g"),
                    (Action::Player(Command::Shuffle), &mut raw.shuffle, "shuffle", "z"),
                    (Action::Player(Command::Repeat), &mut raw.repeat, "repeat", "r"),
                    (Action::Player(Command::Mute), &mut raw.mute, "mute", "u"),
                ];
                for (action, inputs, field, _) in &menus {
                    if let Some(inputs) = inputs {
                        register(*action, inputs, field)?;
                    }
                }
                // Older files can already use an implicit menu key for playback.
                for (action, inputs, _, default) in menus {
                    if inputs.is_none() {
                        let (key, label) = parse(default)?;
                        if let std::collections::hash_map::Entry::Vacant(entry) = by_key.entry(key) {
                            entry.insert(action);
                            labels.push((action, vec![label]));
                            *inputs = Some(vec![default.into()]);
                        } else {
                            *inputs = Some(Vec::new());
                        }
                    }
                }
                let mut history = Vec::with_capacity(HistoryAction::DEFAULTS.len());
                for (action, default) in HistoryAction::DEFAULTS {
                    let value = raw.history.get(&action).map_or(default, String::as_str);
                    let (key, label) = parse(value).map_err(|error| format!("history {action:?}: {error}"))?;
                    if matches!(key.0, KeyCode::Up | KeyCode::Down | KeyCode::Left | KeyCode::Right | KeyCode::Enter)
                        || key == Key(KeyCode::Char('c'), KeyModifiers::CONTROL)
                        || history.iter().any(|(other, _, _)| *other == key)
                    {
                        return Err(format!("Reserved or duplicate history shortcut {value:?}"));
                    }
                    history.push((key, action, label));
                }
                Ok(Self { by_key, labels, raw, history })
            }
        }

        impl Bindings {
            fn bindings_mut(raw: &mut RawBindings, action: Action) -> Option<&mut Vec<String>> {
                $(if action == $action { return Some(&mut raw.$name); })+
                match action {
                    Action::View(View::Zen) => raw.zen.as_mut(),
                    Action::View(View::Spectrum) => raw.spectrum.as_mut(),
                    Action::View(View::CompactBar) => raw.compact_bar.as_mut(),
                    Action::Lyrics => raw.lyrics.as_mut(),
                    Action::Menu => raw.menu.as_mut(),
                    Action::Themes => raw.themes.as_mut(),
                    Action::Settings => raw.settings.as_mut(),
                    Action::Players => raw.players.as_mut(),
                    Action::Player(Command::Shuffle) => raw.shuffle.as_mut(),
                    Action::Player(Command::Repeat) => raw.repeat.as_mut(),
                    Action::Player(Command::Mute) => raw.mute.as_mut(),
                    _ => None,
                }
            }
        }
    };
}

impl From<Bindings> for RawBindings {
    fn from(value: Bindings) -> Self {
        value.raw
    }
}

bindings! {
    play_pause: Action::Player(Command::Toggle) => ["space", "p"],
    next: Action::Player(Command::Next) => ["n", "right"],
    previous: Action::Player(Command::Previous) => ["b", "left"],
    volume_up: Action::Player(Command::VolumeUp) => ["+"],
    volume_down: Action::Player(Command::VolumeDown) => ["-"],
    seek_backward: Action::Player(Command::SeekBackward) => ["shift+left"],
    seek_forward: Action::Player(Command::SeekForward) => ["shift+right"],
    classic: Action::View(View::Classic) => ["1"],
    mini: Action::View(View::Mini) => ["2"],
    focus: Action::View(View::Focus) => ["3"],
    help: Action::Help => ["?"],
    quit: Action::Quit => ["q", "ctrl+c"],
}

impl Default for Bindings {
    fn default() -> Self {
        RawBindings::default()
            .try_into()
            .expect("built-in keybindings must be valid")
    }
}

impl Bindings {
    pub fn keys(&self, action: Action) -> &[String] {
        self.labels
            .iter()
            .find(|(current, _)| *current == action)
            .map_or(&[], |(_, keys)| keys)
    }

    pub fn edit(
        &mut self,
        action: Action,
        key: Option<KeyEvent>,
        append: bool,
    ) -> Result<(), String> {
        let mut raw = self.raw.clone();
        let group = Self::bindings_mut(&mut raw, action).ok_or("That action cannot be edited")?;
        if let Some(key) = key {
            let value = key_token(key).ok_or("Unsupported key")?;
            if append || group.is_empty() {
                group.push(value);
            } else {
                group[0] = value;
            }
        } else {
            group.pop();
        }
        *self = raw.try_into()?;
        Ok(())
    }

    pub fn reset_action(&mut self, action: Action) -> Result<(), String> {
        let mut raw = self.raw.clone();
        let defaults = Self::default();
        let target = Self::bindings_mut(&mut raw, action).ok_or("That action cannot be edited")?;
        *target = defaults.keys(action).to_vec();
        *self = raw.try_into()?;
        Ok(())
    }

    pub fn history_key(&self, action: HistoryAction) -> &str {
        self.history
            .iter()
            .find(|(_, candidate, _)| *candidate == action)
            .map_or("", |(_, _, label)| label)
    }

    pub fn history_action(&self, mut event: KeyEvent) -> Option<HistoryAction> {
        if event.code == KeyCode::BackTab
            || (event.code == KeyCode::Tab && event.modifiers == KeyModifiers::SHIFT)
        {
            event.code = KeyCode::BackTab;
            event.modifiers.insert(KeyModifiers::SHIFT);
        }
        let token = key_token(event)?;
        let (key, _) = parse(&token).ok()?;
        let match_key = |wanted| {
            self.history
                .iter()
                .find(|(defined, _, _)| *defined == wanted)
                .map(|(_, action, _)| *action)
        };
        match_key(key).or_else(|| {
            if matches!(key.0, KeyCode::Char(_)) && key.1 == KeyModifiers::SHIFT {
                match_key(Key(key.0, KeyModifiers::NONE))
            } else {
                None
            }
        })
    }

    pub fn assigned(&self, key: KeyEvent) -> Option<Action> {
        self.action(key.code, key.modifiers)
    }

    fn action(&self, mut code: KeyCode, mut modifiers: KeyModifiers) -> Option<Action> {
        if let KeyCode::Char(c) = code
            && c.is_ascii_uppercase()
        {
            code = KeyCode::Char(c.to_ascii_lowercase());
            modifiers.insert(KeyModifiers::SHIFT);
        }
        let exact = self.by_key.get(&Key(code, modifiers)).copied();
        if exact.is_some() || !matches!(code, KeyCode::Char(_)) || modifiers != KeyModifiers::SHIFT
        {
            return exact;
        }
        self.by_key.get(&Key(code, KeyModifiers::NONE)).copied()
    }
}

fn key_token(event: KeyEvent) -> Option<String> {
    let mut modifiers = event.modifiers;
    let key = match event.code {
        KeyCode::Char(' ') => "space".into(),
        KeyCode::Char(c) if !c.is_control() && !c.is_whitespace() => {
            if c.is_ascii_uppercase() {
                modifiers.insert(KeyModifiers::SHIFT);
            } else if !c.is_ascii_alphabetic() {
                modifiers.remove(KeyModifiers::SHIFT);
            }
            c.to_ascii_lowercase().to_string()
        }
        KeyCode::Enter => "enter".into(),
        KeyCode::Left => "left".into(),
        KeyCode::Right => "right".into(),
        KeyCode::Up => "up".into(),
        KeyCode::Down => "down".into(),
        KeyCode::Tab => "tab".into(),
        KeyCode::BackTab => {
            modifiers.insert(KeyModifiers::SHIFT);
            "tab".into()
        }
        _ => return None,
    };
    let mut value = String::new();
    for (flag, part) in [
        (KeyModifiers::CONTROL, "ctrl+"),
        (KeyModifiers::ALT, "alt+"),
        (KeyModifiers::SHIFT, "shift+"),
    ] {
        if modifiers.contains(flag) {
            modifiers.remove(flag);
            value.push_str(part);
        }
    }
    if !modifiers.is_empty() {
        return None;
    }
    value.push_str(&key);
    Some(value)
}

fn parse(input: &str) -> Result<(Key, String), String> {
    let invalid = || format!("Invalid or reserved key {input:?}");
    let mut key = input.trim();
    let mut modifiers = KeyModifiers::NONE;
    let mut label = String::new();
    while key != "+" {
        let Some((prefix, rest)) = key.split_once('+') else {
            break;
        };
        let (flag, part) = match prefix.to_ascii_lowercase().as_str() {
            "ctrl" => (KeyModifiers::CONTROL, "Ctrl+"),
            "alt" => (KeyModifiers::ALT, "Alt+"),
            "shift" => (KeyModifiers::SHIFT, "Shift+"),
            _ => return Err(invalid()),
        };
        if modifiers.contains(flag) {
            return Err(invalid());
        }
        modifiers.insert(flag);
        label.push_str(part);
        key = rest;
    }
    let lower = key.to_ascii_lowercase();
    let (code, name) = match lower.as_str() {
        "space" => (KeyCode::Char(' '), "Space".into()),
        "left" => (KeyCode::Left, "←".into()),
        "right" => (KeyCode::Right, "→".into()),
        "up" => (KeyCode::Up, "↑".into()),
        "down" => (KeyCode::Down, "↓".into()),
        "enter" => (KeyCode::Enter, "Enter".into()),
        "tab" if modifiers.contains(KeyModifiers::SHIFT) => {
            modifiers.remove(KeyModifiers::SHIFT);
            (KeyCode::BackTab, "Tab".into())
        }
        "tab" => (KeyCode::Tab, "Tab".into()),
        _ => {
            let mut chars = lower.chars();
            let c = chars
                .next()
                .filter(|c| !c.is_control() && !c.is_whitespace())
                .filter(|_| chars.next().is_none())
                .ok_or_else(invalid)?;
            // Terminals report the resulting glyph for shifted punctuation. Bind the glyph directly.
            if modifiers.contains(KeyModifiers::SHIFT) && !c.is_ascii_alphabetic() {
                return Err(invalid());
            }
            (KeyCode::Char(c), c.to_ascii_uppercase().to_string())
        }
    };
    label.push_str(&name);
    Ok((Key(code, modifiers), label))
}

#[derive(Default)]
pub struct Input {
    bindings: Bindings,
    last: Option<(Command, Instant)>,
}

impl Input {
    pub fn new(bindings: Bindings) -> Self {
        Self {
            bindings,
            last: None,
        }
    }

    pub fn replace(&mut self, bindings: Bindings) {
        self.bindings = bindings;
        self.last = None;
    }

    pub fn handle(&mut self, event: Event, now: Instant) -> Option<Action> {
        let Event::Key(key) = event else {
            return matches!(event, Event::Resize(..)).then_some(Action::Resize);
        };
        if key.kind != KeyEventKind::Press {
            return None;
        }
        let action = if key.code == KeyCode::Esc && key.modifiers.is_empty() {
            Action::CloseHelp
        } else {
            self.bindings.action(key.code, key.modifiers)?
        };
        if let Action::Player(command) = action {
            let duplicate = self.last.is_some_and(|(prior, time)| {
                prior == command && now.saturating_duration_since(time) < Duration::from_millis(75)
            });
            self.last = Some((command, now));
            if duplicate {
                return None;
            }
        }
        Some(action)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::{KeyEvent, MouseEvent, MouseEventKind};

    #[test]
    fn ignores_wheel_paste_repeat_and_unbound_modifiers() {
        let mut input = Input::default();
        let now = Instant::now();
        assert_eq!(
            input.handle(
                Event::Mouse(MouseEvent {
                    kind: MouseEventKind::ScrollUp,
                    column: 0,
                    row: 0,
                    modifiers: KeyModifiers::NONE,
                }),
                now
            ),
            None
        );
        assert_eq!(input.handle(Event::Paste("q".into()), now), None);
        assert_eq!(
            input.handle(
                Event::Key(KeyEvent::new_with_kind(
                    KeyCode::Right,
                    KeyModifiers::NONE,
                    KeyEventKind::Repeat
                )),
                now
            ),
            None
        );
        assert_eq!(
            input.handle(
                Event::Key(KeyEvent::new(KeyCode::Char('n'), KeyModifiers::ALT)),
                now
            ),
            None
        );
        assert_eq!(
            input.handle(
                Event::Key(KeyEvent::new(KeyCode::Right, KeyModifiers::SHIFT)),
                now
            ),
            Some(Action::Player(Command::SeekForward))
        );
    }

    #[test]
    fn history_shortcuts_and_icon_preferences_round_trip_without_rebinding_playback() {
        let config = crate::config::Config::parse(
            "[appearance]\nicon_set = 'ascii'\n[keybindings.history]\nlast_fm = 'alt+f'",
        )
        .unwrap();
        let serialized = toml::to_string_pretty(&config).unwrap();
        let config = crate::config::Config::parse(&serialized).unwrap();
        assert_eq!(config.appearance.icon_set, crate::ui::icons::IconSet::Ascii);
        assert_eq!(
            config.keybindings.history_key(HistoryAction::LastFm),
            "Alt+F"
        );
        assert_eq!(
            config
                .keybindings
                .history_action(KeyEvent::new(KeyCode::Char('f'), KeyModifiers::ALT)),
            Some(HistoryAction::LastFm)
        );
        assert!(toml::from_str::<Bindings>("[history]\nlast_fm = 'w'").is_err());
    }

    #[test]
    fn custom_bindings_drive_the_same_labels_as_input() {
        let keys: Bindings = toml::from_str("next = ['j', 'alt+right']\nprevious = []").unwrap();
        assert_eq!(keys.keys(Action::Player(Command::Next)), ["J", "Alt+→"]);
        assert!(keys.keys(Action::Player(Command::Previous)).is_empty());
        let mut input = Input::new(keys);
        let now = Instant::now();
        assert_eq!(
            input.handle(
                Event::Key(KeyEvent::new(KeyCode::Char('n'), KeyModifiers::NONE)),
                now
            ),
            None
        );
        assert_eq!(
            input.handle(
                Event::Key(KeyEvent::new(KeyCode::Char('J'), KeyModifiers::SHIFT)),
                now
            ),
            Some(Action::Player(Command::Next))
        );
        assert!(toml::from_str::<Bindings>("next = ['q']").is_err());
        assert!(
            toml::from_str::<Bindings>("quit = []")
                .unwrap()
                .keys(Action::Quit)
                .is_empty()
        );
        assert!(toml::from_str::<Bindings>("help = ['escape']").is_err());
    }
}

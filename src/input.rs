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

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
struct Key(KeyCode, KeyModifiers);

#[derive(Clone, Deserialize, Serialize)]
#[serde(try_from = "RawBindings", into = "RawBindings")]
pub struct Bindings {
    by_key: HashMap<Key, Action>,
    labels: Vec<(Action, Vec<String>)>,
    raw: RawBindings,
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
        }

        impl Default for RawBindings {
            fn default() -> Self {
                Self { $( $name: vec![$($key.into()),+], )+ zen: None, spectrum: None, compact_bar: None, lyrics: None, menu: None, themes: None, settings: None, players: None, shuffle: None, repeat: None, mute: None }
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
                Ok(Self { by_key, labels, raw })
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

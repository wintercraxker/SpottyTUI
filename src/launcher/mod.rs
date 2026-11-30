mod about;
mod analytics;
mod commands;
mod insights;
mod navigation;
mod palette;
pub(crate) mod preview;
mod screens;
mod settings;
mod studio;
mod tools;

use std::path::Path;

use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use crate::{
    cli::View,
    config::{Config, ViewOptions},
    music::lastfm::{AccountAction, SecretField, Storage},
    theme::Selection,
};

use settings::{Field, VIEWS};

pub use preview::{Graphic, Placement, PlayerContent, Preview};
pub use studio::{FileAction, FileResult, file_action};
pub use tools::{ToolView, Tools};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Player,
    Home,
    Themes,
    Layout,
    Settings,
    Keys,
    Help,
    About,
    Visualizer,
    Lyrics,
    History,
    Players,
    Diagnostics,
    Setup,
}

const HOME: &[(Page, &str, &str)] = &[
    (
        Page::Player,
        "Start Player",
        "Open the current track and its playback controls",
    ),
    (
        Page::Themes,
        "Theme Studio",
        "Preview, edit and save your palette",
    ),
    (
        Page::Layout,
        "Layout Studio",
        "Arrange views and reuse layout profiles",
    ),
    (
        Page::Keys,
        "Keybinding Studio",
        "Search and manage shortcut profiles",
    ),
    (
        Page::Settings,
        "Settings",
        "Search and edit application preferences",
    ),
    (
        Page::Lyrics,
        "Lyrics",
        "Follow the current track with synced lyrics",
    ),
    (
        Page::Visualizer,
        "Audio Visualizer",
        "Inspect the live audio output",
    ),
    (
        Page::History,
        "Listening History",
        "Review and manage local listening activity",
    ),
    (
        Page::Players,
        "Media Players",
        "Choose a player on the session bus",
    ),
    (
        Page::Diagnostics,
        "Diagnostics",
        "Check connection, rendering and audio",
    ),
    (Page::About, "About", "Version, technologies and license"),
    (
        Page::Home,
        "Exit",
        "Close Spotty TUI and restore the terminal",
    ),
];

pub enum Effect {
    None,
    Start,
    OpenPage(Page),
    OpenSetting(usize, usize),
    OpenRecent,
    PaletteView(View),
    PaletteTheme(String),
    PaletteControl(crate::player::Command),
    SleepTimer(u16),
    Track(crate::track_state::Action),
    Exit,
    Commit { save: bool },
    Notice(&'static str),
    PickPlayer(usize),
    ForgetPlayer,
    TestDiscord,
    CheckUpdates,
    LastFm(AccountAction, Storage),
    Audio(AudioAdjust),
    RefreshTools,
    ScrollLyrics(isize),
    FollowLyrics,
    RefreshLyrics,
    ViewLyrics,
    AlignLyrics,
    SaveLyricSettings,
    ToggleLyricsEditor,
    StampLyric,
    EditLyric(String),
    ExportLyrics(std::path::PathBuf),
    OffsetLyrics(Option<i64>),
    ImportLyrics(std::path::PathBuf),
    SearchLyrics(String),
    PickLyrics(usize),
    ClearHistory,
    ExportHistory,
    FetchLastFm(bool),
    LastFmPage(i8),
    LastFmWeekly,
    ToggleHistory,
    SetHistoryMode(crate::history::Tracking),
    PinCommand(String),
    OpenUrl(&'static str),
    ThemeFile(studio::FileAction),
}

#[derive(Clone, Copy)]
pub enum AudioAdjust {
    Design,
    Sensitivity(i8),
    Bands(i8),
    Height(i8),
    Color,
}

impl AudioAdjust {
    pub fn apply(self, config: &mut Config, theme: crate::theme::Theme) {
        let audio = &mut config.visualizer;
        match self {
            Self::Design => {
                if let Some(adjust) = settings::AUDIO_DESIGN_FIELD.adjust {
                    adjust(config, View::Spectrum, 1);
                }
            }
            Self::Sensitivity(delta) => {
                audio.sensitivity = audio
                    .sensitivity
                    .saturating_add_signed(i16::from(delta))
                    .clamp(25, 300)
            }
            Self::Bands(delta) => {
                audio.bars = audio
                    .bars
                    .saturating_add_signed(i16::from(delta))
                    .clamp(8, 128)
            }
            Self::Height(delta) => {
                audio.height = audio
                    .height
                    .saturating_add_signed(i16::from(delta))
                    .clamp(2, 24)
            }
            Self::Color => {
                let alternate = crate::theme::hex(theme.progress);
                audio.color = if audio.color.is_some() || !alternate.starts_with('#') {
                    None
                } else {
                    Some(alternate)
                };
            }
        }
    }
}

pub struct Launcher {
    pub page: Page,
    origin: Page,
    visited_player: bool,
    home: usize,
    pub(crate) selected: usize,
    row: usize,
    fields_focused: bool,
    pub help_scroll: usize,
    pub draft: Option<Draft>,
    theme_names: Vec<String>,
    theme_preview: Option<Selection>,
    editing: Option<Editing>,
    pub(crate) tool_tab: usize,
    pub(crate) history_period: crate::history::Period,
    pub(crate) lastfm_period: crate::music::lastfm::ChartPeriod,
    pub(crate) lastfm_tab: usize,
    pub(crate) history_hour: usize,
    history_motion_at: Option<std::time::Instant>,
    period_opened_at: Option<std::time::Instant>,
    pub(crate) tool_rows: usize,
    lyric_options: bool,
    pub(crate) first_run: bool,
    studio: studio::Studio,
    dirty: bool,
    painted_home: Vec<(ratatui::layout::Rect, usize)>,
    context_help: bool,
    recent: std::collections::VecDeque<commands::Target>,
    command_themes: Vec<String>,
    palette_entries: Vec<commands::Entry>,
    pinned_commands: Vec<String>,
    has_player: bool,
    has_track: bool,
    palette_started: Option<std::time::Instant>,
    palette_selection_at: Option<std::time::Instant>,
    closing_palette: Option<(String, std::time::Instant)>,
    palette_row: usize,
    pub(crate) selection_started: Option<std::time::Instant>,
    pub(crate) title_started: Option<std::time::Instant>,
}

pub struct Draft {
    pub config: Config,
    pub revision: u64,
}

enum Editing {
    Text(Field, String),
    Secret(SecretField, String),
    DisconnectLastFm,
    ResetView(View),
    Key(crate::input::Action, bool),
    Reset(bool),
    ClearHistory,
    HistoryPeriod(usize),
    Discard,
    Palette(String),
    Sleep(String),
    Studio(studio::Prompt),
}

impl Launcher {
    pub fn new(direct: bool) -> Self {
        Self {
            page: if direct { Page::Player } else { Page::Home },
            origin: Page::Home,
            visited_player: direct,
            home: 0,
            selected: 0,
            row: 0,
            fields_focused: false,
            help_scroll: 0,
            draft: None,
            theme_names: Vec::new(),
            theme_preview: None,
            editing: None,
            tool_tab: 0,
            history_period: crate::history::Period::All,
            lastfm_period: Default::default(),
            lastfm_tab: 0,
            history_hour: 0,
            history_motion_at: None,
            period_opened_at: None,
            tool_rows: 0,
            lyric_options: false,
            first_run: false,
            studio: studio::Studio::default(),
            dirty: false,
            painted_home: Vec::new(),
            context_help: false,
            recent: std::collections::VecDeque::new(),
            command_themes: Vec::new(),
            palette_entries: Vec::new(),
            pinned_commands: Vec::new(),
            has_player: false,
            has_track: false,
            palette_started: None,
            palette_selection_at: None,
            closing_palette: None,
            palette_row: 0,
            selection_started: None,
            title_started: None,
        }
    }

    pub fn open(&mut self, page: Page, config: &Config, revision: u64, themes: &Path) {
        self.origin = if self.page == Page::Player {
            Page::Player
        } else {
            Page::Home
        };
        self.page = page;
        self.closing_palette = None;
        self.context_help = false;
        self.row = 0;
        self.selected = 0;
        self.fields_focused = false;
        self.help_scroll = 0;
        self.editing = None;
        self.theme_preview = None;
        self.studio = studio::Studio::default();
        self.dirty = false;
        self.tool_rows = 0;
        self.tool_tab = 0;
        self.draft = matches!(
            page,
            Page::Themes | Page::Layout | Page::Settings | Page::Keys | Page::Setup
        )
        .then(|| Draft {
            config: config.clone(),
            revision,
        });
        if page == Page::Themes {
            self.theme_names = crate::theme::list(themes);
            self.studio.names.clone_from(&self.theme_names);
            self.mark_external_themes(themes);
            self.selected = self
                .theme_names
                .iter()
                .position(|name| name == Selection::name(&config.appearance))
                .unwrap_or(0);
            self.select_theme(themes);
        } else if page == Page::Setup {
            self.studio.names = crate::theme::list(themes);
            self.studio.setup_original = Some(config.clone());
            self.theme_preview = Some(Selection::load(
                &config.appearance,
                &config.dynamic_theme,
                themes,
                None,
            ));
        } else if page == Page::Layout {
            self.selected = VIEWS
                .iter()
                .position(|&(view, _)| view == config.general.default_view)
                .unwrap_or(0);
        }
    }

    pub fn focus_setting(&mut self, category: usize, row: usize) {
        self.selected = category;
        self.row = row;
        self.fields_focused = true;
    }

    pub fn preselect_theme(&mut self, name: &str, directory: &Path) {
        if self.page == Page::Themes
            && let Some(index) = self
                .theme_names
                .iter()
                .position(|candidate| candidate == name)
        {
            self.selected = index;
            self.select_theme(directory);
        }
    }

    pub fn close(&mut self) {
        self.page = self.origin;
        self.closing_palette = None;
        self.draft = None;
        self.editing = None;
        self.theme_preview = None;
    }

    fn select_theme(&mut self, themes: &Path) {
        if let Some(draft) = &mut self.draft {
            let Some(name) = self.theme_names.get(self.selected) else {
                return;
            };
            Selection::apply_name(&mut draft.config.appearance, name);
            self.theme_preview = Some(Selection::load(
                &draft.config.appearance,
                &draft.config.dynamic_theme,
                themes,
                None,
            ));
        }
    }

    pub fn choice(&self) -> View {
        VIEWS[self.selected.min(VIEWS.len() - 1)].0
    }

    pub fn content_visible(&self) -> bool {
        !self.context_help && self.editing.is_none()
    }

    pub fn command_context(&mut self, config: &Config, player: Option<&crate::player::Snapshot>) {
        self.has_player = player.is_some();
        self.has_track = player.is_some_and(|player| !player.track.title.is_empty());
        if self.pinned_commands != config.general.pinned_commands {
            self.pinned_commands
                .clone_from(&config.general.pinned_commands);
            self.filter_commands();
        }
    }

    fn disabled_command(&self, target: &commands::Target) -> Option<&'static str> {
        match target {
            commands::Target::Control(_) if !self.has_player => {
                Some("Connect an MPRIS player to use playback controls")
            }
            commands::Target::Track(_)
            | commands::Target::LyricsOffset(_)
            | commands::Target::SaveLyricsOffset
                if !self.has_track =>
            {
                Some("Select a track first")
            }
            _ => None,
        }
    }

    pub fn open_palette(&mut self, themes: &Path) {
        self.palette_row = 0;
        self.closing_palette = None;
        self.command_themes = crate::theme::list(themes);
        self.editing = Some(Editing::Palette(String::new()));
        self.palette_started = Some(std::time::Instant::now());
        self.palette_selection_at = self.palette_started;
        self.filter_commands();
    }

    fn filter_commands(&mut self) {
        if let Some(Editing::Palette(query)) = &self.editing {
            self.palette_entries = commands::search(
                query,
                self.page,
                &self.command_themes,
                &self.recent,
                &self.pinned_commands,
            );
        }
    }

    pub fn palette_deadline(
        &self,
        now: std::time::Instant,
        options: crate::startup::Options,
    ) -> Option<std::time::Instant> {
        if options.motion_reduced() || self.context_help {
            return None;
        }
        let end = match (&self.editing, &self.closing_palette) {
            (Some(Editing::Palette(_)), _) => {
                let open = self.palette_started?;
                let selection = self.palette_selection_at.unwrap_or(open);
                (open + std::time::Duration::from_millis(110))
                    .max(selection + std::time::Duration::from_millis(95))
            }
            (None, Some((_, start))) => *start + std::time::Duration::from_millis(85),
            _ => return None,
        };
        (now < end).then(|| (now + options.frame_interval()).min(end))
    }

    pub fn history_motion(&mut self) {
        if self.page == Page::History {
            self.history_motion_at = Some(std::time::Instant::now());
        }
    }

    pub fn history_deadline(
        &self,
        now: std::time::Instant,
        options: crate::startup::Options,
    ) -> Option<std::time::Instant> {
        if self.page != Page::History || options.motion_reduced() {
            return None;
        }
        let started = if matches!(self.editing, Some(Editing::HistoryPeriod(_))) {
            self.period_opened_at
        } else if self.content_visible() {
            self.history_motion_at
        } else {
            None
        }?;
        let end = started + std::time::Duration::from_millis(120);
        (now < end).then(|| (now + options.frame_interval()).min(end))
    }

    fn history_ink(
        &self,
        theme: crate::theme::Theme,
        now: std::time::Instant,
        options: crate::startup::Options,
    ) -> crate::theme::Theme {
        if options.motion_reduced() {
            return theme;
        }
        let Some(start) = self.history_motion_at else {
            return theme;
        };
        let amount = (now.saturating_duration_since(start).as_secs_f32() / 0.12).min(1.);
        if amount >= 1. {
            return theme;
        }
        crate::theme::Theme {
            selection: crate::theme::blend_color(theme.title, theme.selection, amount),
            visualizer: crate::theme::blend_color(theme.title, theme.visualizer, amount),
            ..theme
        }
    }

    pub fn toggle_context(&mut self) {
        self.context_help = !self.context_help;
        self.help_scroll = 0;
    }

    pub fn start_player(&mut self) {
        self.close();
        self.page = Page::Player;
        self.visited_player = true;
    }

    pub fn has_overlay(&self) -> bool {
        !self.content_visible()
    }

    pub fn lastfm_preferences_saved(&mut self, saved: &Config, revision: u64) {
        if let Some(draft) = &mut self.draft {
            draft.config.lastfm = saved.lastfm;
            draft.revision = revision;
            self.dirty =
                toml::Value::try_from(&draft.config).ok() != toml::Value::try_from(saved).ok();
        }
    }

    pub fn home_selection(&self) -> usize {
        self.home
    }

    pub fn selection_deadline(&self, now: std::time::Instant) -> Option<std::time::Instant> {
        let start = self.selection_started?;
        [38, 75, 112, 150]
            .into_iter()
            .map(|ms| start + std::time::Duration::from_millis(ms))
            .find(|at| *at > now)
    }

    pub fn settings_is_lastfm(&self) -> bool {
        self.page == Page::Settings && self.selected == settings::LASTFM_CATEGORY
    }

    pub fn handle(
        &mut self,
        event: &Event,
        config: &Config,
        revision: u64,
        themes: &Path,
    ) -> Effect {
        if let Event::Paste(text) = event {
            if let Some(Editing::Secret(field, buffer)) = &mut self.editing {
                let length = text
                    .chars()
                    .filter(|character| !character.is_whitespace())
                    .count();
                if length + buffer.len() > 32
                    || !text
                        .chars()
                        .all(|character| character.is_ascii_hexdigit() || character.is_whitespace())
                {
                    return Effect::Notice(field.invalid_label());
                }
                buffer.extend(text.chars().filter(char::is_ascii_hexdigit));
                return Effect::None;
            }
            let (buffer, limit) = match &mut self.editing {
                Some(Editing::Studio(prompt)) => (&mut prompt.text, 512),
                Some(
                    Editing::Text(_, buffer) | Editing::Palette(buffer) | Editing::Sleep(buffer),
                ) => (buffer, 120),
                _ => return Effect::None,
            };
            for character in text.chars().filter(|c| !c.is_control()) {
                if buffer.len() + character.len_utf8() > limit {
                    break;
                }
                buffer.push(character);
            }
            self.palette_row = 0;
            self.filter_commands();
            return Effect::None;
        }
        let translated;
        let event = if let Event::Mouse(mouse) = event
            && config.general.mouse
        {
            use crossterm::event::{MouseButton, MouseEventKind};
            let code = match mouse.kind {
                MouseEventKind::ScrollUp => KeyCode::Up,
                MouseEventKind::ScrollDown => KeyCode::Down,
                MouseEventKind::Down(MouseButton::Left)
                    if self.page == Page::Home && !self.has_overlay() =>
                {
                    let point = ratatui::layout::Position::new(mouse.column, mouse.row);
                    let Some((_, index)) = self
                        .painted_home
                        .iter()
                        .find(|(area, _)| area.contains(point))
                    else {
                        return Effect::None;
                    };
                    self.home = *index;
                    KeyCode::Enter
                }
                _ => return Effect::None,
            };
            translated = Event::Key(KeyEvent::new(code, KeyModifiers::NONE));
            &translated
        } else {
            event
        };
        let Event::Key(key) = event else {
            return Effect::None;
        };
        if key.kind != KeyEventKind::Press {
            return Effect::None;
        }
        if key.code == KeyCode::F(1) || (self.context_help && key.code == KeyCode::Esc) {
            self.toggle_context();
            return Effect::None;
        }
        if self.context_help {
            let count = if self.page == Page::Player {
                13
            } else if self.page == Page::History {
                self.history_hints(config, true).len()
            } else {
                navigation::primary(self.page).len() + navigation::secondary(self.page).len()
            };
            navigate(&mut self.help_scroll, count, key.code);
            return Effect::None;
        }
        if self.editing.is_some() {
            return self.edit_key(*key, themes);
        }
        if key.code == KeyCode::F(3) {
            self.open_palette(themes);
            return Effect::None;
        }
        if key.code == KeyCode::Char('c') && key.modifiers == KeyModifiers::CONTROL {
            return Effect::Exit;
        }
        if self.page == Page::History {
            if let Some(action) = config.keybindings.history_action(*key) {
                return self.history_navigation(action, config.history.tracking());
            }
            if matches!(key.code, KeyCode::Left | KeyCode::Right) && key.modifiers.is_empty() {
                let previous = key.code == KeyCode::Left;
                if self.tool_tab == 6 {
                    use crate::input::HistoryAction;
                    return self.history_navigation(
                        if previous {
                            HistoryAction::PreviousSection
                        } else {
                            HistoryAction::NextSection
                        },
                        config.history.tracking(),
                    );
                }
                if self.tool_tab == 4 {
                    self.history_hour = (self.history_hour + if previous { 23 } else { 1 }) % 24;
                    return Effect::None;
                }
            }
        }
        if self.page == Page::Help
            && config.keybindings.assigned(*key) == Some(crate::input::Action::Help)
        {
            self.close();
            return Effect::None;
        }
        if self.page == Page::Themes
            && key.modifiers == KeyModifiers::CONTROL
            && matches!(key.code, KeyCode::Char('z' | 'y'))
        {
            return self.theme_key(*key, themes);
        }
        if key.modifiers.intersects(
            KeyModifiers::CONTROL
                | KeyModifiers::ALT
                | KeyModifiers::SUPER
                | KeyModifiers::HYPER
                | KeyModifiers::META,
        ) {
            return Effect::None;
        }
        if key.code == KeyCode::Esc {
            if self.page == Page::Home {
                if self.visited_player {
                    self.page = Page::Player;
                    return Effect::None;
                }
                return Effect::Exit;
            }
            if self.page == Page::Settings && self.fields_focused {
                self.fields_focused = false;
            } else if self.dirty && self.draft.is_some() {
                self.editing = Some(Editing::Discard);
            } else {
                self.close();
            }
            return Effect::None;
        }

        match self.page {
            Page::Home => {
                if key.code == KeyCode::Char('/') {
                    self.open_palette(themes);
                } else if config.keybindings.assigned(*key) == Some(crate::input::Action::Players) {
                    self.open(Page::Players, config, revision, themes);
                } else if key.code == KeyCode::F(2) {
                    self.open(Page::Setup, config, revision, themes);
                } else if config.keybindings.assigned(*key) == Some(crate::input::Action::Help) {
                    self.open(Page::Help, config, revision, themes);
                } else if key.code == KeyCode::Enter {
                    match HOME[self.home].0 {
                        Page::Home => return Effect::Exit,
                        Page::Player => {
                            self.page = Page::Player;
                            self.visited_player = true;
                            return Effect::Start;
                        }
                        page => self.open(page, config, revision, themes),
                    }
                } else {
                    navigate(&mut self.home, HOME.len(), key.code);
                }
            }
            Page::Visualizer => {
                return match key.code {
                    KeyCode::Tab => Effect::Audio(AudioAdjust::Design),
                    KeyCode::Char('+') => Effect::Audio(AudioAdjust::Sensitivity(10)),
                    KeyCode::Char('-') => Effect::Audio(AudioAdjust::Sensitivity(-10)),
                    KeyCode::Char(']') => Effect::Audio(AudioAdjust::Bands(4)),
                    KeyCode::Char('[') => Effect::Audio(AudioAdjust::Bands(-4)),
                    KeyCode::Up => Effect::Audio(AudioAdjust::Height(1)),
                    KeyCode::Down => Effect::Audio(AudioAdjust::Height(-1)),
                    KeyCode::Char('c' | 'C') => Effect::Audio(AudioAdjust::Color),
                    KeyCode::Char(' ') => Effect::PaletteControl(crate::player::Command::Toggle),
                    _ => Effect::None,
                };
            }
            Page::Lyrics => {
                if self.tool_rows != 0 {
                    if key.code == KeyCode::Enter {
                        return Effect::PickLyrics(self.selected);
                    }
                    if navigate(&mut self.selected, self.tool_rows, key.code) {
                        return Effect::None;
                    }
                }
                return match key.code {
                    KeyCode::Up => Effect::ScrollLyrics(-1),
                    KeyCode::Down => Effect::ScrollLyrics(1),
                    KeyCode::PageUp => Effect::ScrollLyrics(-10),
                    KeyCode::PageDown => Effect::ScrollLyrics(10),
                    KeyCode::Home | KeyCode::Char('f' | 'F') => Effect::FollowLyrics,
                    KeyCode::Char('r' | 'R') => Effect::RefreshLyrics,
                    KeyCode::Char('p' | 'P') => {
                        self.lyric_options = !self.lyric_options;
                        Effect::None
                    }
                    KeyCode::Char('v' | 'V') => Effect::ViewLyrics,
                    KeyCode::Char('a' | 'A') => Effect::AlignLyrics,
                    KeyCode::Char('o' | 'O') => Effect::SaveLyricSettings,
                    KeyCode::Char('e' | 'E') => Effect::ToggleLyricsEditor,
                    KeyCode::Enter => Effect::StampLyric,
                    KeyCode::Char('x' | 'X' | 't' | 'T') => {
                        let kind = if matches!(key.code, KeyCode::Char('x' | 'X')) {
                            studio::InputKind::ExportLyrics
                        } else {
                            studio::InputKind::EditLyric
                        };
                        self.editing = Some(Editing::Studio(studio::Prompt::new(kind)));
                        Effect::None
                    }
                    KeyCode::Char('+') => Effect::OffsetLyrics(Some(100)),
                    KeyCode::Char('-') => Effect::OffsetLyrics(Some(-100)),
                    KeyCode::Char('0') => Effect::OffsetLyrics(None),
                    KeyCode::Char('s' | 'S') => {
                        self.selected = 0;
                        self.editing = Some(Editing::Studio(studio::Prompt::new(
                            studio::InputKind::SearchLyrics,
                        )));
                        Effect::None
                    }
                    KeyCode::Char('i' | 'I') => {
                        self.editing = Some(Editing::Studio(studio::Prompt::new(
                            studio::InputKind::ImportLyrics,
                        )));
                        Effect::None
                    }
                    _ => Effect::None,
                };
            }
            Page::Themes => return self.theme_key(*key, themes),
            Page::Setup => return self.setup_key(*key, themes),
            Page::Players | Page::Diagnostics | Page::History => match key.code {
                KeyCode::Char('t' | 'T') if self.page == Page::Diagnostics => {
                    return Effect::TestDiscord;
                }
                KeyCode::Char('a' | 'A') if self.page == Page::Players => {
                    return Effect::ForgetPlayer;
                }
                KeyCode::Char('r' | 'R') if self.page != Page::History => {
                    return Effect::RefreshTools;
                }
                KeyCode::Enter if self.page == Page::Players && self.tool_rows > 0 => {
                    return Effect::PickPlayer(self.selected.min(self.tool_rows - 1));
                }
                code => {
                    navigate(&mut self.selected, self.tool_rows, code);
                }
            },
            Page::Layout => {
                if let Some(effect) = self.layout_key(*key) {
                    return effect;
                }
                if matches!(key.code, KeyCode::Char('s' | 'S'))
                    || (key.code == KeyCode::Enter && !self.fields_focused)
                {
                    let view = self.choice();
                    if let Some(draft) = &mut self.draft {
                        draft.config.general.default_view = view;
                    }
                    return Effect::Commit {
                        save: key.code != KeyCode::Enter,
                    };
                }
                if matches!(key.code, KeyCode::Char('r' | 'R')) {
                    self.editing = Some(Editing::ResetView(self.choice()));
                    return Effect::None;
                }
                if matches!(key.code, KeyCode::Tab | KeyCode::BackTab) {
                    self.fields_focused = !self.fields_focused;
                } else if self.fields_focused {
                    if self.studio.layout_tab == 5 {
                        return self.component_key(*key);
                    }
                    let fields = self.layout_options();
                    return self.change_field(*key, &fields, self.choice());
                } else if navigate(&mut self.selected, VIEWS.len(), key.code) {
                    self.row = 0;
                }
            }
            Page::Keys => {
                let input = match key.code {
                    KeyCode::Char('/') => Some(studio::InputKind::KeySearch),
                    KeyCode::Char('p' | 'P') => Some(studio::InputKind::SaveKeys),
                    KeyCode::Char('l' | 'L') => Some(studio::InputKind::LoadKeys),
                    KeyCode::Char('i' | 'I') => Some(studio::InputKind::ImportKeys),
                    KeyCode::Char('x' | 'X') => Some(studio::InputKind::ExportKeys),
                    _ => None,
                };
                if let Some(input) = input {
                    self.editing = Some(Editing::Studio(studio::Prompt::new(input)));
                    return Effect::None;
                }
                let fields = self.key_fields();
                match key.code {
                    KeyCode::Char('s' | 'S') => return Effect::Commit { save: true },
                    KeyCode::Char('r' | 'R') => {
                        self.selected = 5;
                        self.editing = Some(Editing::Reset(false));
                    }
                    KeyCode::F(2) => {
                        if let Some(action) = fields.get(self.row).and_then(|field| field.binding)
                            && let Some(draft) = &mut self.draft
                        {
                            if draft.config.keybindings.reset_action(action).is_err() {
                                return Effect::Notice(
                                    "Default shortcut conflicts with a customized action",
                                );
                            }
                            self.dirty = true;
                        }
                    }
                    _ => return self.change_field(*key, &fields, View::Classic),
                }
            }
            Page::Settings => {
                if matches!(key.code, KeyCode::Char('s' | 'S')) {
                    return Effect::Commit { save: true };
                }
                if key.code == KeyCode::Char('/') {
                    self.editing = Some(Editing::Studio(studio::Prompt::new(
                        studio::InputKind::SettingSearch,
                    )));
                } else if matches!(key.code, KeyCode::Char('r' | 'R')) {
                    self.editing = Some(Editing::Reset(key.code == KeyCode::Char('R')));
                } else if matches!(key.code, KeyCode::Tab | KeyCode::BackTab) {
                    self.fields_focused = !self.fields_focused;
                } else if self.fields_focused {
                    return self.change_field(*key, settings::fields(self.selected), View::Classic);
                } else if matches!(key.code, KeyCode::Enter | KeyCode::Right) {
                    self.fields_focused = true;
                } else if navigate(&mut self.selected, settings::CATEGORIES.len(), key.code) {
                    self.row = 0;
                }
            }
            Page::Help => {
                crate::ui::help::scroll(event, &mut self.help_scroll);
            }
            Page::About => {
                if key.code == KeyCode::Enter {
                    return Effect::OpenUrl(
                        about::LINKS[self.selected.min(about::LINKS.len() - 1)].2,
                    );
                }
                navigate(&mut self.selected, about::LINKS.len(), key.code);
            }
            _ => {}
        }
        Effect::None
    }

    fn key_fields(&self) -> Vec<Field> {
        let mut fields: Vec<_> = settings::KEYBINDINGS
            .iter()
            .copied()
            .filter(|field| {
                field.label.to_lowercase().contains(&self.studio.query)
                    || key_group(field).to_lowercase().contains(&self.studio.query)
            })
            .collect();
        fields.sort_by_key(|field| match key_group(field) {
            "Playback" => 0,
            "Views" => 1,
            _ => 2,
        });
        fields
    }

    fn change_field(&mut self, key: KeyEvent, fields: &[Field], view: View) -> Effect {
        if navigate(&mut self.row, fields.len(), key.code) {
            return Effect::None;
        }
        if fields.is_empty() {
            return Effect::None;
        }
        self.row = self.row.min(fields.len() - 1);
        let field = fields[self.row];
        if self.page == Page::Settings
            && self.selected == settings::DISCORD_CATEGORY
            && key.code == KeyCode::Enter
            && field.label == "Test connection"
        {
            return Effect::TestDiscord;
        }
        if self.page == Page::Settings
            && field.label == "Check for updates"
            && key.code == KeyCode::Enter
        {
            return Effect::CheckUpdates;
        }
        if self.settings_is_lastfm() {
            let action = match (field.label, key.code) {
                ("API Key" | "API Shared Secret", KeyCode::Enter) => {
                    let secret = if field.label == "API Key" {
                        SecretField::Key
                    } else {
                        SecretField::SharedSecret
                    };
                    self.editing = Some(Editing::Secret(secret, String::new()));
                    return Effect::None;
                }
                ("Disconnect Account", KeyCode::Enter) => {
                    self.editing = Some(Editing::DisconnectLastFm);
                    return Effect::None;
                }
                ("Authorize Account", KeyCode::Enter) => Some(AccountAction::Authorize),
                ("Authorize Account", KeyCode::Delete) => Some(AccountAction::Cancel),
                ("Test Connection", KeyCode::Enter) => Some(AccountAction::Test),
                ("Import from Secret Service", KeyCode::Enter) => Some(AccountAction::Migrate),
                ("Create a Last.fm application", KeyCode::Enter) => {
                    Some(AccountAction::OpenApplications)
                }
                _ => None,
            };
            if let Some(action) = action {
                return self.lastfm_effect(action);
            }
        }
        let Some(draft) = &mut self.draft else {
            return Effect::None;
        };
        if self.page == Page::Layout
            && key.code == KeyCode::Delete
            && settings::reset_layout_field(&mut draft.config, view, field.label)
        {
            self.dirty = true;
            return Effect::None;
        }
        if let Some(action) = field.binding {
            match key.code {
                KeyCode::Enter => self.editing = Some(Editing::Key(action, false)),
                KeyCode::Char('+') => self.editing = Some(Editing::Key(action, true)),
                KeyCode::Delete => {
                    self.dirty |= draft.config.keybindings.edit(action, None, false).is_ok();
                }
                _ => {}
            }
        } else if key.code == KeyCode::Enter && field.edit.is_some() {
            self.editing = Some(Editing::Text(field, String::new()));
        } else if let Some(adjust) = field.adjust {
            let step = match key.code {
                KeyCode::Left => -1,
                KeyCode::Right | KeyCode::Enter => 1,
                _ => return Effect::None,
            };
            adjust(&mut draft.config, view, step);
            self.dirty = true;
        }
        Effect::None
    }

    fn lastfm_effect(&self, action: AccountAction) -> Effect {
        self.draft.as_ref().map_or(Effect::None, |draft| {
            Effect::LastFm(action, draft.config.lastfm.storage)
        })
    }

    fn history_navigation(
        &mut self,
        action: crate::input::HistoryAction,
        tracking: crate::history::Tracking,
    ) -> Effect {
        use crate::input::HistoryAction::*;
        let remote = self.tool_tab == 6;
        match action {
            NextSection | PreviousSection => {
                self.history_motion();
                self.selected = 0;
                let backward = action == PreviousSection;
                if remote {
                    self.lastfm_tab = (self.lastfm_tab + if backward { 5 } else { 1 }) % 6;
                    if self.lastfm_tab == 4 {
                        return Effect::LastFmWeekly;
                    }
                } else {
                    const LOCAL: [usize; 8] = [0, 1, 2, 3, 4, 5, 7, 8];
                    let current = self.tool_tab - usize::from(self.tool_tab >= 7);
                    self.tool_tab = LOCAL[(current + if backward { 7 } else { 1 }) % LOCAL.len()];
                }
            }
            LastFm => {
                self.tool_tab = 6;
                if !remote {
                    self.history_motion();
                    self.selected = 0;
                }
                return Effect::FetchLastFm(remote);
            }
            Local if remote => {
                self.history_motion();
                self.tool_tab = 0;
                self.selected = 0;
            }
            Period => {
                self.period_opened_at = Some(std::time::Instant::now());
                self.editing = Some(Editing::HistoryPeriod(if remote {
                    self.lastfm_period as usize
                } else {
                    self.history_period as usize
                }))
            }
            TrackingMode if !remote => return Effect::SetHistoryMode(tracking.next()),
            ToggleTracking if !remote => return Effect::ToggleHistory,
            Export if !remote => return Effect::ExportHistory,
            Delete if !remote => self.editing = Some(Editing::ClearHistory),
            PreviousPage | NextPage if remote && matches!(self.lastfm_tab, 1..=3 | 5) => {
                self.selected = 0;
                return Effect::LastFmPage(if action == PreviousPage { -1 } else { 1 });
            }
            RefreshActivity if remote && self.lastfm_tab == 4 => return Effect::LastFmWeekly,
            LastFmSettings if remote => return Effect::OpenSetting(settings::LASTFM_CATEGORY, 0),
            _ => {}
        }
        Effect::None
    }

    fn edit_key(&mut self, key: KeyEvent, themes: &Path) -> Effect {
        if key.code == KeyCode::Esc {
            if let Some(Editing::Palette(query)) = self.editing.take() {
                self.closing_palette = Some((query, std::time::Instant::now()));
            }
            return Effect::None;
        }
        if let Some(Editing::HistoryPeriod(choice)) = &mut self.editing {
            if key.code == KeyCode::Enter {
                let choice = *choice;
                self.editing = None;
                self.selected = 0;
                self.history_motion();
                if self.tool_tab == 6 {
                    let period = crate::music::lastfm::ChartPeriod::PERIODS[choice].0;
                    if period != self.lastfm_period {
                        self.lastfm_period = period;
                        return Effect::FetchLastFm(false);
                    }
                } else {
                    self.history_period = crate::history::Period::ALL[choice];
                }
            } else {
                navigate(choice, crate::history::Period::ALL.len(), key.code);
            }
            return Effect::None;
        }
        if let Some(Editing::ResetView(view)) = self.editing {
            if key.code == KeyCode::Enter
                && let Some(draft) = &mut self.draft
            {
                *draft.config.views.get_mut(view) = ViewOptions::default();
                self.dirty = true;
                self.editing = None;
                return Effect::Notice("View defaults restored in draft · S saves");
            }
            return Effect::None;
        }
        if matches!(self.editing, Some(Editing::DisconnectLastFm)) {
            if key.code == KeyCode::Enter {
                self.editing = None;
                return self.lastfm_effect(AccountAction::Disconnect);
            }
            return Effect::None;
        }
        if let Some(Editing::Secret(field, text)) = &mut self.editing {
            match key.code {
                KeyCode::Enter if text.len() == 32 => {
                    let action = AccountAction::Save(*field, std::mem::take(text));
                    self.editing = None;
                    return self.lastfm_effect(action);
                }
                KeyCode::Enter => return Effect::Notice(field.invalid_label()),
                KeyCode::Backspace => {
                    text.pop();
                }
                KeyCode::Char(character) if character.is_ascii_hexdigit() && text.len() < 32 => {
                    text.push(character);
                }
                _ => {}
            }
            return Effect::None;
        }
        if matches!(self.editing, Some(Editing::Discard)) {
            if key.code == KeyCode::Enter {
                self.close();
            }
            return Effect::None;
        }
        if let Some(Editing::Sleep(text)) = &mut self.editing {
            match key.code {
                KeyCode::Enter => {
                    let Ok(minutes) = text.trim().parse::<u16>() else {
                        return Effect::Notice("Enter minutes from 0 to 720");
                    };
                    if minutes > 720 {
                        return Effect::Notice("Enter minutes from 0 to 720");
                    }
                    self.editing = None;
                    return Effect::SleepTimer(minutes);
                }
                KeyCode::Backspace => {
                    text.pop();
                }
                KeyCode::Char(c) if c.is_ascii_digit() && text.len() < 3 => text.push(c),
                _ => {}
            }
            return Effect::None;
        }
        if let Some(Editing::Palette(query)) = &mut self.editing {
            let previous_row = self.palette_row;
            let matches = &self.palette_entries;
            match key.code {
                KeyCode::F(2) => {
                    if let Some(entry) = matches.get(self.palette_row) {
                        return Effect::PinCommand(entry.target.pin_id());
                    }
                }
                KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    query.clear();
                    self.palette_row = 0;
                    self.filter_commands();
                }
                KeyCode::Enter => {
                    let Some(entry) = matches.get(self.palette_row) else {
                        return Effect::None;
                    };
                    let target = entry.target.clone();
                    if let Some(reason) = self.disabled_command(&target) {
                        return Effect::Notice(reason);
                    }
                    if self.dirty
                        && self.draft.is_some()
                        && (matches!(
                            target,
                            commands::Target::Page(_)
                                | commands::Target::View(_)
                                | commands::Target::RecentTracks
                                | commands::Target::LyricsOffset(_)
                                | commands::Target::SaveLyricsOffset
                        ) || (matches!(target, commands::Target::Setting(_, _))
                            && self.page != Page::Settings))
                    {
                        self.editing = None;
                        return Effect::Notice(
                            "Save or discard your draft before switching screens",
                        );
                    }
                    self.recent.retain(|previous| *previous != target);
                    self.recent.push_front(target.clone());
                    self.recent.truncate(6);
                    self.editing = None;
                    return match target {
                        commands::Target::Page(Page::Player) => {
                            self.start_player();
                            Effect::Start
                        }
                        commands::Target::Page(Page::Home) => Effect::Exit,
                        commands::Target::Page(page) => Effect::OpenPage(page),
                        commands::Target::View(view) => Effect::PaletteView(view),
                        commands::Target::Theme(name) => Effect::PaletteTheme(name),
                        commands::Target::Control(command) => Effect::PaletteControl(command),
                        commands::Target::Setting(category, row) => {
                            if self.page != Page::Settings {
                                return Effect::OpenSetting(category, row);
                            }
                            self.focus_setting(category, row);
                            Effect::None
                        }
                        commands::Target::RecentTracks => Effect::OpenRecent,
                        commands::Target::Tracking(mode) => Effect::SetHistoryMode(mode),
                        commands::Target::Track(action) => Effect::Track(action),
                        commands::Target::LyricsOffset(delta) => Effect::OffsetLyrics(delta),
                        commands::Target::SaveLyricsOffset => Effect::SaveLyricSettings,
                        commands::Target::DiscordTest => Effect::TestDiscord,
                        commands::Target::Sleep => {
                            self.editing = Some(Editing::Sleep(String::new()));
                            Effect::None
                        }
                    };
                }
                KeyCode::Backspace => {
                    query.pop();
                    self.palette_row = 0;
                    self.filter_commands();
                }
                KeyCode::Char(value)
                    if !value.is_control()
                        && query.len() < 120
                        && !key
                            .modifiers
                            .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
                {
                    query.push(value);
                    self.palette_row = 0;
                    self.filter_commands();
                }
                _ => {
                    navigate(&mut self.palette_row, matches.len(), key.code);
                }
            }
            if self.palette_row != previous_row
                || matches!(key.code, KeyCode::Backspace | KeyCode::Char(_))
            {
                self.palette_selection_at = Some(std::time::Instant::now());
            }
            return Effect::None;
        }
        if let Some(Editing::Studio(prompt)) = &mut self.editing {
            if key.code == KeyCode::Enter {
                let prompt = prompt.clone();
                self.editing = None;
                return self.submit(prompt, themes);
            }
            prompt.key(key);
            return Effect::None;
        }
        if matches!(self.editing, Some(Editing::ClearHistory)) {
            if key.code == KeyCode::Enter {
                self.editing = None;
                return Effect::ClearHistory;
            }
            return Effect::None;
        }
        let Some(draft) = &mut self.draft else {
            return Effect::None;
        };
        match &mut self.editing {
            Some(Editing::Reset(all)) if key.code == KeyCode::Enter => {
                if *all {
                    let profiles = std::mem::take(&mut draft.config.profiles);
                    let completed = draft.config.general.setup_completed;
                    draft.config = Config::default();
                    draft.config.profiles = profiles;
                    draft.config.general.setup_completed = completed;
                } else {
                    settings::reset(&mut draft.config, self.selected);
                }
                self.dirty = true;
                self.editing = None;
                Effect::Notice("Defaults restored in draft · S saves")
            }
            Some(Editing::Key(action, append)) => {
                let result = draft.config.keybindings.edit(*action, Some(key), *append);
                if result.is_ok() {
                    self.dirty = true;
                    self.editing = None;
                    Effect::Notice("Shortcut updated in draft")
                } else {
                    Effect::Notice("Key already assigned or unsupported")
                }
            }
            Some(Editing::Text(field, buffer)) => {
                match key.code {
                    KeyCode::Char(c)
                        if !key
                            .modifiers
                            .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
                            && !c.is_control()
                            && buffer.len() < 120 =>
                    {
                        buffer.push(c)
                    }
                    KeyCode::Backspace => {
                        buffer.pop();
                    }
                    KeyCode::Enter => {
                        let mut updated = draft.config.clone();
                        if let Some(edit) = field.edit {
                            edit(&mut updated, buffer.clone());
                        }
                        if updated.validate().is_err() {
                            return Effect::Notice("Invalid value · check the field requirements");
                        }
                        draft.config = updated;
                        self.dirty = true;
                        self.editing = None;
                    }
                    _ => {}
                }
                Effect::None
            }
            _ => Effect::None,
        }
    }
}

fn key_group(field: &Field) -> &'static str {
    match field.binding {
        Some(crate::input::Action::Player(_)) => "Playback",
        Some(crate::input::Action::View(_)) => "Views",
        _ => "Workspace",
    }
}

fn navigate(index: &mut usize, length: usize, code: KeyCode) -> bool {
    if length == 0 {
        return false;
    }
    *index = match code {
        KeyCode::Up => {
            if *index == 0 {
                length - 1
            } else {
                *index - 1
            }
        }
        KeyCode::Down => (*index + 1) % length,
        KeyCode::Home => 0,
        KeyCode::End => length - 1,
        KeyCode::PageUp => index.saturating_sub(5),
        KeyCode::PageDown => (*index + 5).min(length - 1),
        _ => return false,
    };
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::Action;

    fn press(launcher: &mut Launcher, config: &Config, code: KeyCode) -> Effect {
        launcher.handle(
            &Event::Key(KeyEvent::new(code, KeyModifiers::NONE)),
            config,
            3,
            Path::new("."),
        )
    }

    #[test]
    fn lastfm_paste_normalizes_whitespace_and_rejects_invalid_characters() {
        let config = Config::default();
        let mut launcher = Launcher::new(false);
        launcher.open(Page::Settings, &config, 3, Path::new("."));
        launcher.focus_setting(settings::LASTFM_CATEGORY, 1);
        press(&mut launcher, &config, KeyCode::Enter);
        for (input, valid) in [
            ("not a key", false),
            (" \tabcdef0123456789\r\nABCDEF0123456789\u{a0}", true),
        ] {
            let effect = launcher.handle(&Event::Paste(input.into()), &config, 3, Path::new("."));
            assert_eq!(matches!(effect, Effect::None), valid);
        }
        assert!(matches!(press(&mut launcher, &config, KeyCode::Enter),
            Effect::LastFm(AccountAction::Save(SecretField::Key, value), Storage::Local)
                if value == "abcdef0123456789ABCDEF0123456789"));
    }

    #[test]
    fn saving_lastfm_preferences_preserves_other_unsaved_settings() {
        let config = Config::default();
        let mut launcher = Launcher::new(false);
        launcher.open(Page::Settings, &config, 3, Path::new("."));
        launcher.focus_setting(settings::LASTFM_CATEGORY, 4);
        let draft = launcher.draft.as_mut().unwrap();
        draft.config.lastfm.enabled = true;
        draft.config.general.mouse = !config.general.mouse;
        let mut saved = config.clone();
        saved.lastfm = draft.config.lastfm;
        launcher.lastfm_preferences_saved(&saved, 4);
        let draft = launcher.draft.as_ref().unwrap();
        assert!(draft.config.lastfm.enabled && launcher.dirty);
        assert_ne!(draft.config.general.mouse, config.general.mouse);
        assert_eq!(draft.revision, 4);
        assert!(launcher.settings_is_lastfm());
    }

    #[test]
    fn gallery_previews_do_not_mutate_active_config_before_commit() {
        let config = Config::default();
        let mut launcher = Launcher::new(false);
        assert_eq!(launcher.page, Page::Home);
        press(&mut launcher, &config, KeyCode::Down);
        press(&mut launcher, &config, KeyCode::Enter);
        assert_eq!(launcher.page, Page::Themes);
        press(&mut launcher, &config, KeyCode::Down);
        let draft = launcher.draft.as_ref().unwrap();
        assert_eq!(draft.revision, 3);
        assert_ne!(
            Selection::name(&draft.config.appearance),
            Selection::name(&config.appearance)
        );
        assert!(matches!(
            press(&mut launcher, &config, KeyCode::Enter),
            Effect::Commit { save: false }
        ));
        press(&mut launcher, &config, KeyCode::Esc);
        assert!(matches!(launcher.editing, Some(Editing::Discard)));
        press(&mut launcher, &config, KeyCode::Enter);
        assert_eq!(launcher.page, Page::Home);
        assert!(launcher.draft.is_none());
        assert_eq!(Selection::name(&config.appearance), "catppuccin-mocha");
    }

    #[test]
    fn layout_changes_only_the_previewed_view() {
        let config = Config::default();
        let mut launcher = Launcher::new(true);
        launcher.open(Page::Layout, &config, 3, Path::new("."));
        press(&mut launcher, &config, KeyCode::Down);
        assert_eq!(launcher.choice(), View::Mini);
        press(&mut launcher, &config, KeyCode::Tab);
        press(&mut launcher, &config, KeyCode::Left);
        let edited = &launcher.draft.as_ref().unwrap().config;
        assert_eq!(edited.views.get(View::Mini).max_width, Some(44));
        assert!(edited.views.get(View::Classic).max_width.is_none());
        assert!(matches!(
            press(&mut launcher, &config, KeyCode::Char('s')),
            Effect::Commit { save: true }
        ));
        assert_eq!(
            launcher.draft.as_ref().unwrap().config.general.default_view,
            View::Mini
        );
    }

    #[test]
    fn palette_navigation_keeps_unsaved_studio_changes() {
        let config = Config::default();
        let mut launcher = Launcher::new(false);
        launcher.open(Page::Layout, &config, 3, Path::new("."));
        press(&mut launcher, &config, KeyCode::Tab);
        press(&mut launcher, &config, KeyCode::Left);
        press(&mut launcher, &config, KeyCode::F(3));
        assert!(matches!(
            press(&mut launcher, &config, KeyCode::Enter),
            Effect::Notice(_)
        ));
        assert_eq!(launcher.page, Page::Layout);
        assert!(launcher.editing.is_none() && launcher.dirty);
        assert!(
            launcher
                .draft
                .as_ref()
                .unwrap()
                .config
                .views
                .get(View::Classic)
                .max_width
                .is_some()
        );
    }

    #[test]
    fn key_capture_validates_conflicts_and_never_routes_playback() {
        let config = Config::default();
        let mut launcher = Launcher::new(true);
        launcher.open(Page::Settings, &config, 3, Path::new("."));
        for _ in 0..settings::CATEGORIES
            .iter()
            .position(|name| *name == "Keybindings")
            .unwrap()
        {
            press(&mut launcher, &config, KeyCode::Down);
        }
        press(&mut launcher, &config, KeyCode::Tab);
        press(&mut launcher, &config, KeyCode::Enter);
        assert!(matches!(
            press(&mut launcher, &config, KeyCode::Char('n')),
            Effect::Notice(_)
        ));
        assert!(launcher.editing.is_some());
        press(&mut launcher, &config, KeyCode::Char('j'));
        press(&mut launcher, &config, KeyCode::Esc);
        assert_eq!(launcher.page, Page::Settings);
        let keys = &launcher.draft.as_ref().unwrap().config.keybindings;
        assert_eq!(
            keys.assigned(KeyEvent::new(KeyCode::Char('j'), KeyModifiers::NONE)),
            Some(Action::Player(crate::player::Command::Toggle))
        );
        press(&mut launcher, &config, KeyCode::Esc);
        assert!(matches!(launcher.editing, Some(Editing::Discard)));
        press(&mut launcher, &config, KeyCode::Enter);
        assert_eq!(launcher.page, Page::Player);
    }
}

#[cfg(test)]
mod history_navigation_tests {
    use super::*;

    #[test]
    fn customized_switches_period_confirmation_and_reverse_sections_use_the_same_bindings() {
        use crate::history::Period;
        let mut launcher = Launcher::new(false);
        let config =
            Config::parse("[keybindings.history]\nnext_section = 'alt+j'\nperiod = 'alt+w'")
                .unwrap();
        let root = Path::new(".");
        launcher.open(Page::History, &config, 0, root);
        let send = |launcher: &mut Launcher, code, modifiers| {
            launcher.handle(
                &Event::Key(KeyEvent::new(code, modifiers)),
                &config,
                0,
                root,
            )
        };
        let _ = send(&mut launcher, KeyCode::BackTab, KeyModifiers::SHIFT);
        assert_eq!(launcher.tool_tab, 8);
        let _ = send(&mut launcher, KeyCode::Char('j'), KeyModifiers::ALT);
        assert_eq!(launcher.tool_tab, 0);
        let _ = send(&mut launcher, KeyCode::Char('w'), KeyModifiers::NONE);
        assert!(launcher.editing.is_none());
        let _ = send(&mut launcher, KeyCode::Char('w'), KeyModifiers::ALT);
        let _ = send(&mut launcher, KeyCode::Down, KeyModifiers::NONE);
        let _ = send(&mut launcher, KeyCode::Esc, KeyModifiers::NONE);
        assert_eq!(launcher.history_period, Period::All);
        let _ = send(&mut launcher, KeyCode::Char('w'), KeyModifiers::ALT);
        let _ = send(&mut launcher, KeyCode::Down, KeyModifiers::NONE);
        let _ = send(&mut launcher, KeyCode::Enter, KeyModifiers::NONE);
        assert_eq!(launcher.history_period, Period::Today);
        assert!(matches!(
            send(&mut launcher, KeyCode::Char('f'), KeyModifiers::NONE),
            Effect::FetchLastFm(false)
        ));
        let _ = send(&mut launcher, KeyCode::BackTab, KeyModifiers::SHIFT);
        assert_eq!(launcher.lastfm_tab, 5);
    }
}

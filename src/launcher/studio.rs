use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::{
    cli::View,
    config::LayoutProfile,
    theme::{self, Selection, Theme, custom},
};

use super::{Editing, Effect, Launcher, Page, navigate, settings};

#[derive(Default)]
pub struct Studio {
    pub names: Vec<String>,
    pub query: String,
    pub view: View,
    pub colors: Option<Theme>,
    pub shown: Option<Theme>,
    pub source: Option<Theme>,
    pub external: Vec<String>,
    pub display_names: std::collections::BTreeMap<String, String>,
    undo: Vec<Option<Theme>>,
    redo: Vec<Option<Theme>>,
    pub favorites_only: bool,
    pub album_controls: bool,
    pub color_row: usize,
    pub layout_tab: usize,
    pub setup_original: Option<crate::config::Config>,
}

#[derive(Clone)]
pub struct Prompt {
    pub kind: InputKind,
    pub text: String,
}

#[derive(Clone)]
pub enum InputKind {
    ThemeSearch,
    SettingSearch,
    KeySearch,
    SaveKeys,
    LoadKeys,
    ImportKeys,
    ExportKeys,
    Color(usize),
    Duplicate,
    RenameTheme,
    RenameProfile,
    DuplicateProfile,
    ImportProfile,
    ExportProfile,
    Import,
    ImportLyrics,
    SearchLyrics,
    ExportLyrics,
    EditLyric,
    Export,
    ReplaceTheme(String),
    SaveProfile,
    LoadProfile,
}

impl Prompt {
    pub fn new(kind: InputKind) -> Self {
        Self {
            kind,
            text: String::new(),
        }
    }

    pub fn key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Backspace => {
                self.text.pop();
            }
            KeyCode::Char(c)
                if !c.is_control()
                    && self.text.len() < 512
                    && !key
                        .modifiers
                        .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
            {
                self.text.push(c)
            }
            _ => {}
        }
    }

    pub fn label(&self) -> &'static str {
        match self.kind {
            InputKind::ThemeSearch => "Filter themes",
            InputKind::KeySearch => "Filter shortcut actions",
            InputKind::SaveKeys => "Save shortcut profile by name",
            InputKind::LoadKeys => "Load shortcut profile by name",
            InputKind::ImportKeys => "Import shortcut profile TOML",
            InputKind::ExportKeys => "Export shortcuts to a new TOML file",
            InputKind::SettingSearch => "Find an option across categories",
            InputKind::Color(_) => "New color (#RRGGBB)",
            InputKind::Duplicate => "New custom theme ID",
            InputKind::RenameTheme => "Theme display name",
            InputKind::RenameProfile => "Rename profile (old = new)",
            InputKind::DuplicateProfile => "Duplicate profile (source = copy)",
            InputKind::ImportProfile => "Layout profile TOML path",
            InputKind::ExportProfile => "Export current layout to a new TOML file",
            InputKind::ExportLyrics => "Write editor timestamps to a new LRC file",
            InputKind::EditLyric => "Replacement text for the selected lyric",
            InputKind::SearchLyrics => "Search LRCLIB by title, artist, or album",
            InputKind::ImportLyrics => "Path of a local .lrc file for this track",
            InputKind::Import => "Path of Spotty TOML or Wallust / Pywal JSON",
            InputKind::Export => "New TOML file path for export",
            InputKind::ReplaceTheme(_) => {
                "Replace existing custom theme? Enter Confirm · Esc Cancel"
            }
            InputKind::SaveProfile => "Profile name (new or existing)",
            InputKind::LoadProfile => "Name of saved profile",
        }
    }
}

#[derive(Clone)]
pub enum FileAction {
    Save {
        name: String,
        theme: Theme,
        replace: bool,
    },
    Import(PathBuf),
    Rename {
        id: String,
        display: String,
        theme: Theme,
    },
    Export {
        destination: PathBuf,
        name: String,
        theme: Theme,
    },
}

pub struct FileResult {
    pub active: Option<String>,
    pub names: Vec<String>,
    pub notice: String,
}

pub fn file_action(directory: &Path, action: FileAction) -> Result<FileResult> {
    let (active, notice) = match action {
        FileAction::Save {
            name,
            theme,
            replace,
        } => {
            custom::writable_name(&name)?;
            std::fs::create_dir_all(directory)?;
            custom::write_theme(
                &directory.join(format!("{name}.toml")),
                &name,
                theme,
                replace,
            )?;
            (Some(name), "Custom theme saved · Enter applies it".into())
        }
        FileAction::Rename { id, display, theme } => {
            custom::writable_name(&id)?;
            anyhow::ensure!(
                !display.trim().is_empty() && display.chars().count() <= 80,
                "Use a display name of 1–80 characters"
            );
            let path = directory.join(format!("{id}.toml"));
            anyhow::ensure!(path.is_file(), "Choose an existing custom theme");
            custom::write_theme(&path, &display, theme, true)?;
            (Some(id), "Theme display name updated".into())
        }
        FileAction::Import(path) => {
            let name = path
                .file_stem()
                .and_then(|name| name.to_str())
                .context("Use a valid theme filename")?;
            custom::writable_name(name)?;
            let theme = if path
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("json"))
            {
                custom::read_palette(&path)?
            } else {
                custom::read_file(&path, theme::default_theme())?
            };
            std::fs::create_dir_all(directory)?;
            custom::write_import(&directory.join(format!("{name}.toml")), name, theme)?;
            (
                Some(name.into()),
                "Theme imported · Enter applies it".into(),
            )
        }
        FileAction::Export {
            destination,
            name,
            theme,
        } => {
            custom::write_theme(&destination, &name, theme, false)?;
            (None, format!("Exported to {}", destination.display()))
        }
    };
    Ok(FileResult {
        active,
        names: theme::list(directory),
        notice,
    })
}

pub fn album_fields() -> Vec<settings::Field> {
    settings::fields(1)
        .iter()
        .copied()
        .filter(|field| {
            [
                "Album color mode",
                "Color intensity (%)",
                "Saturation (%)",
                "Minimum contrast",
            ]
            .contains(&field.label)
        })
        .collect()
}

impl Studio {
    fn record(&mut self) {
        if self.undo.len() == 40 {
            self.undo.remove(0);
        }
        self.undo.push(self.colors);
        self.redo.clear();
    }

    fn navigate_history(&mut self, redo: bool) {
        let (from, to) = if redo {
            (&mut self.redo, &mut self.undo)
        } else {
            (&mut self.undo, &mut self.redo)
        };
        if let Some(previous) = from.pop() {
            to.push(self.colors);
            self.colors = previous;
        }
    }
}

impl Launcher {
    pub(super) fn mark_external_themes(&mut self, directory: &Path) {
        self.studio.display_names = self
            .studio
            .names
            .iter()
            .filter_map(|id| {
                let name = theme::presets::collection_label(id)
                    .map(str::to_owned)
                    .or_else(|| custom::display_name(directory, id));
                name.map(|name| (id.clone(), name))
            })
            .collect();
        self.studio.external = self
            .studio
            .names
            .iter()
            .filter(|name| custom::external(&directory.join(format!("{name}.toml"))))
            .cloned()
            .collect();
    }

    fn filter_themes(&mut self, directory: &Path) {
        let query = self.studio.query.to_lowercase();
        let favorites = self
            .draft
            .as_ref()
            .map(|draft| &draft.config.appearance.favorite_themes);
        self.theme_names = self
            .studio
            .names
            .iter()
            .filter(|name| {
                let favorite = favorites.is_some_and(|names| names.contains(name));
                let scope = match query.as_str() {
                    "@favorite" => favorite,
                    "@external" => self.studio.external.contains(name),
                    "@custom" => {
                        custom::writable_name(name).is_ok() && !self.studio.external.contains(name)
                    }
                    "@built-in" => theme::presets::NAMES.contains(&name.as_str()),
                    "@collection" => theme::presets::collection_label(name).is_some(),
                    "@dynamic" => name.as_str() == "album",
                    _ => {
                        name.to_lowercase().replace('-', " ").contains(&query)
                            || self
                                .studio
                                .display_names
                                .get(*name)
                                .is_some_and(|label| label.to_lowercase().contains(&query))
                    }
                };
                scope && (!self.studio.favorites_only || favorite)
            })
            .cloned()
            .collect();
        self.selected = 0;
        self.studio.colors = None;
        self.select_theme(directory);
    }

    pub fn use_file_result(&mut self, result: &FileResult, directory: &Path) {
        if self.page == Page::Themes {
            self.studio.names.clone_from(&result.names);
            self.mark_external_themes(directory);
            if let Some(name) = &result.active {
                self.studio.query.clear();
                self.studio.favorites_only = false;
                self.theme_names.clone_from(&self.studio.names);
                self.studio.colors = None;
                self.fields_focused = false;
                self.preselect_theme(name, directory);
            }
        }
    }

    pub fn theme_key(&mut self, key: KeyEvent, directory: &Path) -> Effect {
        let mut prompt = |kind| self.editing = Some(Editing::Studio(Prompt::new(kind)));
        match key.code {
            KeyCode::Char('z') if key.modifiers == KeyModifiers::CONTROL => {
                self.studio.navigate_history(false);
            }
            KeyCode::Char('y') if key.modifiers == KeyModifiers::CONTROL => {
                self.studio.navigate_history(true);
            }
            KeyCode::F(2) => prompt(InputKind::RenameTheme),
            KeyCode::Char('/') if self.studio.colors.is_none() => prompt(InputKind::ThemeSearch),
            KeyCode::Char('f' | 'F') => {
                if let (Some(name), Some(draft)) =
                    (self.theme_names.get(self.selected), &mut self.draft)
                {
                    let names = &mut draft.config.appearance.favorite_themes;
                    if let Some(pos) = names.iter().position(|value| value == name) {
                        names.remove(pos);
                    } else if names.len() < 128 {
                        names.push(name.clone());
                    }
                    self.dirty = true;
                    if self.studio.favorites_only {
                        self.filter_themes(directory);
                    }
                }
            }
            KeyCode::Char('*') if self.studio.colors.is_none() => {
                self.studio.favorites_only = !self.studio.favorites_only;
                self.filter_themes(directory);
            }
            KeyCode::Delete if self.fields_focused => {
                if let (Some(source), Some(mut colors)) = (self.studio.source, self.studio.colors) {
                    self.studio.record();
                    colors.set_color(self.studio.color_row, source.color(self.studio.color_row));
                    self.studio.colors = (colors != source).then_some(colors);
                    self.dirty = true;
                }
            }
            KeyCode::Char('a' | 'A') => {
                self.studio.album_controls = !self.studio.album_controls;
                self.fields_focused = false;
                self.row = 0;
            }
            KeyCode::Char('n' | 'N') => prompt(InputKind::Duplicate),
            KeyCode::Char('i' | 'I') => prompt(InputKind::Import),
            KeyCode::Char('x' | 'X') => prompt(InputKind::Export),
            KeyCode::Char('c' | 'C') => {
                self.fields_focused = !self.fields_focused;
                self.studio.album_controls = false;
                self.studio.color_row = 0;
            }
            KeyCode::Tab | KeyCode::BackTab => {
                self.studio.view = settings::cycle(
                    self.studio.view,
                    if key.code == KeyCode::BackTab { -1 } else { 1 },
                    settings::VIEWS,
                );
            }
            KeyCode::Char('r' | 'R') => {
                self.studio.record();
                self.studio.colors = None;
                return Effect::Notice("Palette restored from its source");
            }
            KeyCode::Enter if self.fields_focused => {
                prompt(InputKind::Color(self.studio.color_row))
            }
            KeyCode::Enter if self.studio.colors.is_some() => {
                return Effect::Notice("Save or duplicate your edited palette first");
            }
            KeyCode::Enter if !self.theme_names.is_empty() => {
                return Effect::Commit { save: false };
            }
            KeyCode::Char('s' | 'S') if self.studio.colors.is_some() => {
                let name = self
                    .theme_names
                    .get(self.selected)
                    .cloned()
                    .unwrap_or_default();
                if custom::writable_name(&name).is_ok() {
                    prompt(InputKind::ReplaceTheme(name));
                } else {
                    prompt(InputKind::Duplicate);
                }
            }
            KeyCode::Char('s' | 'S') if !self.theme_names.is_empty() => {
                return Effect::Commit { save: true };
            }
            code if self.fields_focused => {
                navigate(&mut self.studio.color_row, theme::COLOR_FIELDS.len(), code);
            }
            code => {
                if self.studio.colors.is_some() {
                    return Effect::Notice("Save the edited palette or press R to restore it");
                }
                let old = self.selected;
                if navigate(&mut self.selected, self.theme_names.len(), code)
                    && self.selected != old
                {
                    self.studio.colors = None;
                    self.studio.undo.clear();
                    self.studio.redo.clear();
                    self.select_theme(directory);
                    self.dirty = true;
                }
            }
        }
        Effect::None
    }

    fn source_colors(&self) -> Theme {
        self.studio
            .colors
            .or(self.studio.shown)
            .or_else(|| self.theme_preview.as_ref().map(|source| source.theme(None)))
            .unwrap_or_else(theme::default_theme)
    }

    pub fn layout_options(&self) -> Vec<settings::Field> {
        if self.studio.layout_tab == 5 {
            return Vec::new();
        }
        if self.studio.layout_tab == 4 {
            return if matches!(
                self.choice(),
                crate::cli::View::Zen | crate::cli::View::CompactBar
            ) {
                Vec::new()
            } else {
                vec![settings::VIEW_CHART_POSITION, settings::AUDIO_DESIGN_FIELD]
            };
        }
        if self.studio.layout_tab == 3 {
            return settings::PROGRESS_FIELDS.to_vec();
        }
        if self.studio.layout_tab == 0 {
            let mut geometry: Vec<_> = settings::layout_fields(self.choice())
                .into_iter()
                .filter(|field| {
                    [
                        "Panel width",
                        "Panel height",
                        "Horizontal padding",
                        "Vertical padding",
                        "Borders",
                        "Border style",
                        "Alignment",
                    ]
                    .contains(&field.label)
                })
                .collect();
            geometry.extend(settings::fields(1).iter().copied().take(2));
            return geometry;
        }
        settings::layout_fields(self.choice())
            .into_iter()
            .filter(|field| {
                let artwork = field.label.starts_with("Cover") || field.label == "Orientation";
                let geometry = [
                    "Panel width",
                    "Panel height",
                    "Horizontal padding",
                    "Vertical padding",
                    "Borders",
                    "Border style",
                    "Alignment",
                ]
                .contains(&field.label);
                match self.studio.layout_tab {
                    0 => geometry,
                    1 => artwork,
                    _ => !geometry && !artwork,
                }
            })
            .collect()
    }

    pub(super) fn component_labels(&self, config: &crate::config::Config) -> Vec<String> {
        use crate::config::Component;
        let view = self.choice();
        let order = config.views.get(view).component_order(config, view);
        let mut labels: Vec<_> = order
            .iter()
            .enumerate()
            .map(|(i, component)| format!("{:02}  {}", i + 1, component.label()))
            .collect();
        labels.extend(
            Component::ALL
                .into_iter()
                .filter(|component| !order.contains(component))
                .map(|component| format!(" –  {}", component.label())),
        );
        labels
    }

    pub(super) fn component_key(&mut self, key: KeyEvent) -> Effect {
        use crate::config::Component;
        if super::navigate(&mut self.row, Component::ALL.len(), key.code) {
            return Effect::None;
        }
        let view = self.choice();
        let Some(draft) = &mut self.draft else {
            return Effect::None;
        };
        if key.code == KeyCode::Delete {
            draft.config.views.get_mut(view).components = None;
            self.dirty = true;
            return Effect::None;
        }
        let mut order = draft
            .config
            .views
            .get(view)
            .component_order(&draft.config, view);
        let shown = order.get(self.row).copied().or_else(|| {
            Component::ALL
                .into_iter()
                .filter(|component| !order.contains(component))
                .nth(self.row.saturating_sub(order.len()))
        });
        let Some(component) = shown else {
            return Effect::None;
        };
        match key.code {
            KeyCode::Char(' ') | KeyCode::Enter => {
                if let Some(index) = order.iter().position(|value| *value == component) {
                    order.remove(index);
                    let hidden = Component::ALL
                        .into_iter()
                        .filter(|value| !order.contains(value));
                    self.row = order.len()
                        + hidden
                            .into_iter()
                            .position(|value| value == component)
                            .unwrap_or_default();
                } else {
                    self.row = order.len();
                    order.push(component);
                }
            }
            KeyCode::Left | KeyCode::Right => {
                let Some(index) = order.iter().position(|value| *value == component) else {
                    return Effect::None;
                };
                let next = if key.code == KeyCode::Left {
                    index.saturating_sub(1)
                } else {
                    (index + 1).min(order.len() - 1)
                };
                order.swap(index, next);
                self.row = next;
            }
            _ => return Effect::None,
        }
        draft.config.views.get_mut(view).components = Some(order);
        self.dirty = true;
        Effect::None
    }

    pub fn layout_key(&mut self, key: KeyEvent) -> Option<Effect> {
        match key.code {
            KeyCode::Char('[') => {
                self.studio.layout_tab = (self.studio.layout_tab + 5) % 6;
                self.row = 0;
            }
            KeyCode::Char(']') => {
                self.studio.layout_tab = (self.studio.layout_tab + 1) % 6;
                self.row = 0;
            }
            KeyCode::F(2) => {
                self.editing = Some(Editing::Studio(Prompt::new(InputKind::RenameProfile)))
            }
            KeyCode::Char('d' | 'D') => {
                self.editing = Some(Editing::Studio(Prompt::new(InputKind::DuplicateProfile)))
            }
            KeyCode::Char('i' | 'I') => {
                self.editing = Some(Editing::Studio(Prompt::new(InputKind::ImportProfile)))
            }
            KeyCode::Char('x' | 'X') => {
                self.editing = Some(Editing::Studio(Prompt::new(InputKind::ExportProfile)))
            }
            KeyCode::Char('p' | 'P') => {
                self.editing = Some(Editing::Studio(Prompt::new(InputKind::SaveProfile)))
            }
            KeyCode::Char('l' | 'L') => {
                self.editing = Some(Editing::Studio(Prompt::new(InputKind::LoadProfile)))
            }
            _ => return None,
        }
        Some(Effect::None)
    }

    pub fn setup_key(&mut self, key: KeyEvent, directory: &Path) -> Effect {
        let Some(draft) = &mut self.draft else {
            return Effect::None;
        };
        match key.code {
            KeyCode::Char('s' | 'S') | KeyCode::Enter => {
                draft.config.general.setup_completed = true;
                return Effect::Commit { save: true };
            }
            KeyCode::Char('x' | 'X') => {
                if let Some(original) = self.studio.setup_original.take() {
                    draft.config = original;
                }
                draft.config.general.setup_completed = true;
                return Effect::Commit { save: true };
            }
            KeyCode::Left | KeyCode::Right => {
                let step = if key.code == KeyCode::Left { -1 } else { 1 };
                match self.selected {
                    0 => {
                        let names = &self.studio.names;
                        let current = names
                            .iter()
                            .position(|name| name == Selection::name(&draft.config.appearance))
                            .unwrap_or(0);
                        let index = (current as isize + isize::from(step))
                            .rem_euclid(names.len() as isize)
                            as usize;
                        let name = &names[index];
                        Selection::apply_name(&mut draft.config.appearance, name);
                        self.theme_preview = Some(Selection::load(
                            &draft.config.appearance,
                            &draft.config.dynamic_theme,
                            directory,
                            None,
                        ));
                    }
                    1 => {
                        draft.config.general.default_view = settings::cycle(
                            draft.config.general.default_view,
                            step,
                            settings::VIEWS,
                        )
                    }
                    2 => draft.config.general.mouse = !draft.config.general.mouse,
                    3 => draft.config.general.remember_view = !draft.config.general.remember_view,
                    4 => {
                        use crate::history::Tracking;
                        let mode = if draft.config.history.tracking() == Tracking::Automatic {
                            Tracking::Disabled
                        } else {
                            Tracking::Automatic
                        };
                        draft.config.history.set_tracking(mode);
                    }
                    _ => {}
                }
                self.dirty = true;
            }
            code => {
                navigate(&mut self.selected, 5, code);
            }
        }
        Effect::None
    }

    pub fn submit(&mut self, prompt: Prompt, directory: &Path) -> Effect {
        let text = prompt.text.trim();
        match prompt.kind {
            InputKind::ThemeSearch => {
                self.studio.query = text.to_lowercase();
                self.filter_themes(directory);
                return Effect::None;
            }
            InputKind::KeySearch => {
                self.studio.query = text.to_lowercase();
                self.row = 0;
            }
            InputKind::SaveKeys
            | InputKind::LoadKeys
            | InputKind::ImportKeys
            | InputKind::ExportKeys => {
                if text.is_empty() {
                    return Effect::Notice("Enter a profile name or path");
                }
                if let Some(draft) = &mut self.draft {
                    if matches!(prompt.kind, InputKind::ExportKeys) {
                        return if export_toml(&user_path(text), &draft.config.keybindings).is_ok() {
                            Effect::Notice("Shortcuts exported")
                        } else {
                            Effect::Notice("Could not export shortcuts · use a new path")
                        };
                    }
                    if matches!(prompt.kind, InputKind::SaveKeys) {
                        if text.len() > 64
                            || (draft.config.key_profiles.len() >= 64
                                && !draft.config.key_profiles.contains_key(text))
                        {
                            return Effect::Notice(
                                "Use up to 64 profile names of at most 64 bytes",
                            );
                        }
                        draft
                            .config
                            .key_profiles
                            .insert(text.into(), draft.config.keybindings.clone());
                    } else {
                        let keys = if matches!(prompt.kind, InputKind::LoadKeys) {
                            draft.config.key_profiles.get(text).cloned()
                        } else {
                            import_toml::<crate::input::Bindings>(&user_path(text)).ok()
                        };
                        let Some(keys) = keys else {
                            return Effect::Notice("Profile is missing or has invalid shortcuts");
                        };
                        draft.config.keybindings = keys;
                    }
                    self.dirty = true;
                    return Effect::Notice("Shortcut profile staged · S saves");
                }
            }
            InputKind::SettingSearch => {
                let text = text.to_lowercase();
                for (category, _) in settings::CATEGORIES.iter().enumerate() {
                    if let Some(row) = settings::fields(category).iter().position(|field| {
                        field.label.to_lowercase().contains(&text)
                            || field.description().to_lowercase().contains(&text)
                    }) {
                        self.selected = category;
                        self.row = row;
                        self.fields_focused = true;
                        return Effect::None;
                    }
                }
                return Effect::Notice("No matching setting");
            }
            InputKind::Color(index) => {
                let Ok(color) = theme::parse_hex(text) else {
                    self.editing = Some(Editing::Studio(prompt));
                    return Effect::Notice("Enter a six-digit HEX color such as #CBA6F7");
                };
                let mut palette = self.source_colors();
                self.studio.record();
                palette.set_color(index, color);
                self.studio.colors = Some(palette);
                self.dirty = true;
            }
            InputKind::RenameTheme => {
                if let Some(id) = self.theme_names.get(self.selected) {
                    return Effect::ThemeFile(FileAction::Rename {
                        id: id.clone(),
                        display: text.into(),
                        theme: self.source_colors(),
                    });
                }
            }
            InputKind::Duplicate => {
                return Effect::ThemeFile(FileAction::Save {
                    name: text.into(),
                    theme: self.source_colors(),
                    replace: false,
                });
            }
            InputKind::ReplaceTheme(name) => {
                return Effect::ThemeFile(FileAction::Save {
                    name,
                    theme: self.source_colors(),
                    replace: true,
                });
            }
            InputKind::ExportLyrics if !text.is_empty() => {
                return Effect::ExportLyrics(user_path(text));
            }
            InputKind::EditLyric if !text.is_empty() => return Effect::EditLyric(text.into()),
            InputKind::SearchLyrics if !text.is_empty() => {
                return Effect::SearchLyrics(text.into());
            }
            InputKind::ImportLyrics if !text.is_empty() => {
                return Effect::ImportLyrics(user_path(text));
            }
            InputKind::Import if !text.is_empty() => {
                return Effect::ThemeFile(FileAction::Import(user_path(text)));
            }
            InputKind::Export if !text.is_empty() => {
                return Effect::ThemeFile(FileAction::Export {
                    destination: user_path(text),
                    name: self
                        .theme_names
                        .get(self.selected)
                        .cloned()
                        .unwrap_or_else(|| "Spotty theme".into()),
                    theme: self.source_colors(),
                });
            }
            InputKind::RenameProfile | InputKind::DuplicateProfile => {
                let Some((old, new)) = text.split_once('=').map(|(a, b)| (a.trim(), b.trim()))
                else {
                    return Effect::Notice("Enter a source and destination separated by =");
                };
                if let Some(draft) = &mut self.draft {
                    let profiles = &mut draft.config.profiles;
                    if new.is_empty() || new.len() > 64 || profiles.contains_key(new) {
                        return Effect::Notice("Choose a new profile name of up to 64 bytes");
                    }
                    if let Some(profile) = profiles.get(old).cloned() {
                        profiles.insert(new.into(), profile);
                        if matches!(prompt.kind, InputKind::RenameProfile) {
                            profiles.remove(old);
                        }
                        self.dirty = true;
                        return Effect::Notice("Profile change staged · S saves");
                    }
                }
                return Effect::Notice("Profile not found");
            }
            InputKind::ImportProfile | InputKind::ExportProfile if !text.is_empty() => {
                if let Some(draft) = &mut self.draft {
                    let path = user_path(text);
                    if matches!(prompt.kind, InputKind::ExportProfile) {
                        let data = LayoutProfile {
                            layout: Some(draft.config.layout.clone()),
                            views: draft.config.views.clone(),
                            progress: draft.config.progress.clone(),
                        };
                        return if export_toml(&path, &data).is_ok() {
                            Effect::Notice("Layout profile exported")
                        } else {
                            Effect::Notice("Could not export layout · choose a new writable path")
                        };
                    }
                    if let Ok(data) = import_toml::<LayoutProfile>(&path) {
                        let mut updated = draft.config.clone();
                        if let Some(layout) = data.layout {
                            updated.layout = layout;
                        }
                        updated.views = data.views;
                        updated.progress = data.progress;
                        if updated.validate().is_ok() {
                            draft.config = updated;
                            self.dirty = true;
                            return Effect::Notice("Imported into the layout draft · S saves");
                        }
                    }
                }
                return Effect::Notice("Invalid layout profile TOML");
            }
            InputKind::SaveProfile if !text.is_empty() => {
                if let Some(draft) = &mut self.draft {
                    draft.config.profiles.insert(
                        text.into(),
                        LayoutProfile {
                            layout: Some(draft.config.layout.clone()),
                            views: draft.config.views.clone(),
                            progress: draft.config.progress.clone(),
                        },
                    );
                    self.dirty = true;
                }
                return Effect::Notice("Profile staged · S saves the draft");
            }
            InputKind::LoadProfile if !text.is_empty() => {
                if let Some(draft) = &mut self.draft
                    && let Some(profile) = draft.config.profiles.get(text)
                {
                    if let Some(layout) = &profile.layout {
                        draft.config.layout = layout.clone();
                    }
                    draft.config.views = profile.views.clone();
                    draft.config.progress = profile.progress.clone();
                    self.dirty = true;
                    return Effect::Notice("Profile loaded in preview · S saves");
                }
                return Effect::Notice("No profile with that name");
            }
            _ => {}
        }
        Effect::None
    }
}

fn user_path(input: &str) -> PathBuf {
    if let Some(relative) = input.strip_prefix("~/")
        && let Some(home) = std::env::var_os("HOME")
    {
        PathBuf::from(home).join(relative)
    } else {
        input.into()
    }
}

pub(super) fn import_toml<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T> {
    use std::io::Read;
    anyhow::ensure!(path.metadata()?.is_file(), "Choose a regular file");
    let file = std::fs::File::open(path)?;
    let mut text = String::new();
    file.take(128 * 1024 + 1).read_to_string(&mut text)?;
    anyhow::ensure!(text.len() <= 128 * 1024, "File exceeds 128 KiB");
    Ok(toml::from_str(&text)?)
}

pub(super) fn export_toml(path: &Path, data: &impl serde::Serialize) -> Result<()> {
    use std::io::Write;
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut file = tempfile::NamedTempFile::new_in(parent)?;
    file.write_all(toml::to_string_pretty(data)?.as_bytes())?;
    file.as_file().sync_all()?;
    file.persist_noclobber(path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_history_restores_the_previous_draft() {
        let mut studio = Studio::default();
        let mut palette = theme::default_theme();
        palette.heading = ratatui::style::Color::Rgb(20, 30, 40);
        studio.record();
        studio.colors = Some(palette);
        studio.navigate_history(false);
        assert!(studio.colors.is_none());
        studio.navigate_history(true);
        assert_eq!(studio.colors, Some(palette));
    }

    #[test]
    fn export_refuses_to_overwrite_a_profile() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("layout.toml");
        export_toml(&path, &LayoutProfile::default()).unwrap();
        assert!(export_toml(&path, &LayoutProfile::default()).is_err());
        assert!(
            import_toml::<LayoutProfile>(&path)
                .unwrap()
                .layout
                .is_none()
        );
    }
}

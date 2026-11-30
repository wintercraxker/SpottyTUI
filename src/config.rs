pub mod store;

use std::{env, path::PathBuf};

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

use crate::{cli::View, input::Bindings};

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Config {
    pub general: General,
    pub appearance: Appearance,
    pub artwork: Artwork,
    pub controls: Controls,
    pub layout: Layout,
    pub startup: crate::startup::Options,
    pub progress: Progress,
    pub dynamic_theme: DynamicTheme,
    pub keybindings: Bindings,
    pub key_profiles: std::collections::BTreeMap<String, Bindings>,
    pub views: Views,
    pub visualizer: crate::visualizer::Options,
    pub lyrics: crate::lyrics::Options,
    pub history: crate::history::Options,
    pub lastfm: crate::music::lastfm::Options,
    pub discord: crate::music::discord::Options,
    pub notifications: crate::notifications::Options,
    pub profiles: std::collections::BTreeMap<String, LayoutProfile>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct General {
    pub default_view: View,
    pub mini_layout: crate::layout::MiniLayout,
    pub pinned_commands: Vec<String>,
    pub preferred_player: String,
    pub player_selection: SelectionMode,
    pub remember_player: bool,
    pub excluded_players: Vec<String>,
    pub refresh_interval_ms: u64,
    pub setup_completed: bool,
    pub remember_view: bool,
    pub mouse: bool,
    pub check_updates: bool,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum SelectionMode {
    #[default]
    Automatic,
    Manual,
}

#[derive(Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum ThemeMode {
    #[default]
    Album,
    Terminal,
    Custom,
    Preset,
}

#[derive(Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Border {
    #[default]
    Rounded,
    Plain,
    Double,
    Thick,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct Appearance {
    pub theme_mode: Option<ThemeMode>,
    pub theme: String,
    pub favorite_themes: Vec<String>,
    pub respect_terminal_background: bool,
    pub show_borders: bool,
    pub border_style: Border,
    pub show_icons: bool,
    pub icon_set: crate::ui::icons::IconSet,
    pub show_album: bool,
    pub show_status: bool,
    pub show_volume: bool,
    pub show_shortcuts: bool,
    pub show_now_playing: bool,
    pub show_artist: bool,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Orientation {
    #[default]
    Auto,
    Horizontal,
    Vertical,
}

#[derive(Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Alignment {
    #[default]
    Center,
    Left,
    Right,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(untagged)]
pub enum ArtworkSize {
    Auto(AutoSize),
    Columns(u16),
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum AutoSize {
    Auto,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Density {
    Compact,
    #[default]
    Balanced,
    Spacious,
}

impl Density {
    pub fn padding(self) -> u16 {
        match self {
            Self::Compact => 1,
            Self::Balanced => 2,
            Self::Spacious => 4,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Distribution {
    Centered,
    #[default]
    Adaptive,
    Expanded,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct Layout {
    pub density: Density,
    pub distribution: Distribution,
    pub orientation: Orientation,
    pub alignment: Alignment,
    pub max_width: u16,
    pub padding_horizontal: u16,
    pub padding_vertical: u16,
    pub artwork_size: ArtworkSize,
    pub artwork_max_width: u16,
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            density: Density::Balanced,
            distribution: Distribution::Adaptive,
            orientation: Orientation::Auto,
            alignment: Alignment::Center,
            max_width: 72,
            padding_horizontal: 2,
            padding_vertical: 1,
            artwork_size: ArtworkSize::Auto(AutoSize::Auto),
            artwork_max_width: 24,
        }
    }
}

#[derive(Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ProgressStyle {
    #[default]
    #[serde(alias = "classic")]
    Solid,
    #[serde(alias = "minimal")]
    Thin,
    #[serde(alias = "block")]
    Blocks,
    #[serde(alias = "slider")]
    Line,
    Segmented,
    Dotted,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct Progress {
    pub show_remaining: bool,
    pub show_percent: bool,
    pub color: Option<String>,
    pub alignment: Alignment,
    pub width_percent: u8,
    pub weight: u8,
    pub style: ProgressStyle,
    pub show_elapsed: bool,
    pub show_duration: bool,
    pub filled: Option<String>,
    pub empty: Option<String>,
    pub marker: Option<String>,
}

impl Default for Progress {
    fn default() -> Self {
        Self {
            style: ProgressStyle::Solid,
            show_remaining: false,
            show_percent: false,
            color: None,
            alignment: Alignment::Center,
            width_percent: 100,
            weight: 1,
            show_elapsed: true,
            show_duration: true,
            filled: None,
            empty: None,
            marker: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum AlbumColor {
    #[default]
    Auto,
    Dominant,
    Vibrant,
    Muted,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct DynamicTheme {
    pub enabled: bool,
    pub fallback_theme: String,
    pub minimum_contrast: f32,
    pub cache_palette: bool,
    pub color_mode: AlbumColor,
    pub intensity: u8,
    pub saturation: u8,
    pub transition_ms: u16,
}

impl Default for DynamicTheme {
    fn default() -> Self {
        Self {
            enabled: true,
            fallback_theme: "catppuccin-mocha".into(),
            minimum_contrast: 4.5,
            cache_palette: true,
            color_mode: AlbumColor::Auto,
            intensity: 70,
            saturation: 100,
            transition_ms: 300,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct Artwork {
    pub enabled: bool,
    pub cache_enabled: bool,
    pub max_cache_mb: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct Controls {
    pub volume_step: u8,
    pub seek_step_seconds: u16,
}

impl Default for General {
    fn default() -> Self {
        Self {
            default_view: View::Classic,
            mini_layout: crate::layout::MiniLayout::Auto,
            pinned_commands: Vec::new(),
            preferred_player: "spotify".into(),
            player_selection: SelectionMode::Automatic,
            remember_player: true,
            excluded_players: Vec::new(),
            refresh_interval_ms: 250,
            setup_completed: false,
            remember_view: false,
            mouse: false,
            check_updates: false,
        }
    }
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            theme_mode: None,
            theme: "catppuccin-mocha".into(),
            favorite_themes: Vec::new(),
            respect_terminal_background: false,
            show_borders: true,
            border_style: Border::Rounded,
            show_icons: true,
            icon_set: Default::default(),
            show_album: true,
            show_status: true,
            show_volume: true,
            show_shortcuts: true,
            show_now_playing: true,
            show_artist: true,
        }
    }
}

impl Default for Artwork {
    fn default() -> Self {
        Self {
            enabled: true,
            cache_enabled: true,
            max_cache_mb: 200,
        }
    }
}

impl Default for Controls {
    fn default() -> Self {
        Self {
            volume_step: 5,
            seek_step_seconds: 5,
        }
    }
}

pub struct Paths {
    pub config: PathBuf,
    pub credentials: PathBuf,
    pub cache: PathBuf,
    pub state: PathBuf,
    pub themes: PathBuf,
}

impl Paths {
    pub fn new() -> Result<Self> {
        let home = env::var_os("HOME").map(PathBuf::from);
        let resolve = |key, fallback| {
            env::var_os(key)
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
                .or_else(|| {
                    home.as_ref()
                        .filter(|path| path.is_absolute())
                        .map(|path| path.join(fallback))
                })
                .map(|path| path.join("spotty-tui"))
                .with_context(|| format!("Set {key} or HOME to an absolute path"))
        };
        let configuration = resolve("XDG_CONFIG_HOME", ".config")?;
        Ok(Self {
            themes: configuration.join("themes"),
            config: configuration.join("config.toml"),
            credentials: configuration.join("credentials.toml"),
            cache: resolve("XDG_CACHE_HOME", ".cache")?,
            state: resolve("XDG_STATE_HOME", ".local/state")?,
        })
    }
}

impl Config {
    pub fn parse(data: &str) -> Result<Self> {
        let table: toml::Table = toml::from_str(data)?;
        let reserved = [
            "api_key",
            "api_shared_secret",
            "session_key",
            "session_api_key_id",
        ];
        ensure!(
            reserved.iter().all(|key| {
                !table.contains_key(*key)
                    && table
                        .get("lastfm")
                        .and_then(toml::Value::as_table)
                        .is_none_or(|lastfm| !lastfm.contains_key(*key))
            }),
            "Last.fm credentials belong in the private credential store"
        );
        let config: Self = table.try_into()?;
        config.validate()?;
        Ok(config)
    }

    pub fn validate(&self) -> Result<()> {
        let config = self;
        ensure!(
            (100..=2_000).contains(&config.general.refresh_interval_ms),
            "refresh_interval_ms must be between 100 and 2000"
        );
        ensure!(
            (1..=100).contains(&config.controls.volume_step),
            "volume_step must be between 1 and 100"
        );
        ensure!(
            !config.general.preferred_player.trim().is_empty(),
            "preferred_player must not be empty"
        );
        ensure!(
            config.general.excluded_players.len() <= 64
                && config.general.excluded_players.iter().all(|name| {
                    let suffix = name.strip_prefix("org.mpris.MediaPlayer2.").unwrap_or(name);
                    !suffix.is_empty()
                        && suffix.len() <= 200
                        && suffix
                            .bytes()
                            .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
                }),
            "Use up to 64 valid short or full MPRIS exclusion names"
        );
        ensure!(
            (1..=600).contains(&config.controls.seek_step_seconds),
            "seek_step_seconds must be between 1 and 600"
        );
        ensure!(
            config.visualizer.pulse_source.len() <= 255
                && config
                    .visualizer
                    .pulse_source
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"@._-".contains(&c)),
            "Pulse source must be a valid source or monitor name"
        );
        validate_layout(&config.layout)?;
        ensure!(
            config.key_profiles.len() <= 64
                && config
                    .key_profiles
                    .keys()
                    .all(|name| !name.trim().is_empty() && name.len() <= 64),
            "Use up to 64 named shortcut profiles"
        );
        ensure!(
            config.startup.minimum_ms <= 5000,
            "Startup duration must be 0–5000 ms"
        );
        for view in View::ALL {
            config.views.get(view).validate_components()?;
            let effective = config.views.get(view).layout(&config.layout, view);
            validate_layout(&effective)?;
            if let Some(height) = config.views.get(view).max_height {
                ensure!(
                    (4..=100).contains(&height),
                    "Panel height must be between 4 and 100 rows"
                );
            }
        }
        for glyph in [
            &config.progress.filled,
            &config.progress.empty,
            &config.progress.marker,
        ]
        .into_iter()
        .flatten()
        {
            ensure!(
                valid_glyph(glyph),
                "Progress glyphs must occupy one terminal cell"
            );
        }
        ensure!(
            config.dynamic_theme.intensity <= 100,
            "Intensity must be between 0 and 100"
        );
        ensure!(
            (1.0..=21.0).contains(&config.dynamic_theme.minimum_contrast),
            "minimum_contrast must be between 1 and 21"
        );
        ensure!(
            config.dynamic_theme.saturation <= 200,
            "Saturation must be between 0 and 200"
        );
        ensure!(
            config.dynamic_theme.transition_ms <= 3_000,
            "transition_ms must be between 0 and 3000"
        );
        ensure!(
            config.progress.weight <= 2,
            "Progress weight must be 0, 1 or 2"
        );
        ensure!(
            (10..=100).contains(&config.progress.width_percent),
            "Progress width must be between 10 and 100 percent"
        );
        if let Some(color) = &config.progress.color {
            crate::theme::parse_hex(color)?;
        }
        config.visualizer.validate()?;
        ensure!(
            config.general.pinned_commands.len() <= 12
                && config
                    .general
                    .pinned_commands
                    .iter()
                    .all(|id| id.len() <= 180 && !id.chars().any(char::is_control)),
            "Use at most 12 valid command pins"
        );
        config.lyrics.validate()?;
        config.discord.validate()?;
        ensure!(
            config.appearance.favorite_themes.len() <= 128
                && config
                    .appearance
                    .favorite_themes
                    .iter()
                    .all(|name| name.len() <= 80),
            "Too many favorite themes or an invalid theme name"
        );
        for profile in config.profiles.values() {
            let base = profile.layout.as_ref().unwrap_or(&config.layout);
            validate_layout(base)?;
            for view in View::ALL {
                profile.views.get(view).validate_components()?;
                validate_layout(&profile.views.get(view).layout(base, view))?;
                if let Some(height) = profile.views.get(view).max_height {
                    ensure!(
                        (4..=100).contains(&height),
                        "Profile panel height must be between 4 and 100 rows"
                    );
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn example_loads_and_partial_configs_use_defaults() {
        let example = Config::parse(include_str!("../config/example.toml")).unwrap();
        assert_eq!(example.general.default_view, View::Classic);
        let partial = Config::parse("[general]\ndefault_view = 'focus'").unwrap();
        assert_eq!(partial.general.default_view, View::Focus);
        assert_eq!(partial.controls.volume_step, 5);
        assert!(Config::parse("[controls]\nvolume_step = 0").is_err());
    }
    #[test]
    fn validates_new_settings_and_keeps_legacy_theme_names() {
        let legacy = Config::parse("[appearance]\ntheme = 'mono'\nshow_borders = false").unwrap();
        assert_eq!(legacy.appearance.theme, "mono");
        assert!(!legacy.appearance.show_borders);
        for input in [
            "[appearance]\ntheme_mode = 'wallpaper'",
            "[layout]\nmax_width = 0",
            "[layout]\nartwork_size = 'unknown'",
            "[progress]\nstyle = 'dot'",
            "[dynamic_theme]\nminimum_contrast = 30",
            "[controls]\nseek_step_seconds = 0",
            "[keybindings]\nnext = ['q']",
        ] {
            assert!(Config::parse(input).is_err(), "{input}");
        }
    }
}

pub fn valid_glyph(glyph: &str) -> bool {
    glyph.graphemes(true).count() == 1 && glyph.width() == 1 && !glyph.chars().any(char::is_control)
}

fn validate_layout(layout: &Layout) -> Result<()> {
    ensure!(
        (12..=240).contains(&layout.max_width),
        "max_width must be between 12 and 240"
    );
    ensure!(
        layout.padding_horizontal <= 12 && layout.padding_vertical <= 8,
        "layout padding exceeds 12 columns or 8 rows"
    );
    ensure!(
        (4..=120).contains(&layout.artwork_max_width),
        "artwork_max_width must be between 4 and 120"
    );
    if let ArtworkSize::Columns(width) = layout.artwork_size {
        ensure!(
            (4..=120).contains(&width),
            "artwork_size must be auto or between 4 and 120 columns"
        );
    }
    Ok(())
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Views {
    classic: ViewOptions,
    mini: ViewOptions,
    focus: ViewOptions,
    zen: ViewOptions,
    spectrum: ViewOptions,
    compact_bar: ViewOptions,
}

impl Views {
    pub fn get(&self, view: View) -> &ViewOptions {
        match view {
            View::Classic => &self.classic,
            View::Mini => &self.mini,
            View::Focus => &self.focus,
            View::Zen => &self.zen,
            View::Spectrum => &self.spectrum,
            View::CompactBar => &self.compact_bar,
        }
    }

    pub fn get_mut(&mut self, view: View) -> &mut ViewOptions {
        match view {
            View::Classic => &mut self.classic,
            View::Mini => &mut self.mini,
            View::Focus => &mut self.focus,
            View::Zen => &mut self.zen,
            View::Spectrum => &mut self.spectrum,
            View::CompactBar => &mut self.compact_bar,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Component {
    Artwork,
    Title,
    Artist,
    Album,
    Status,
    Progress,
    Controls,
    Volume,
    Lyrics,
    Visualizer,
    Player,
}

impl Component {
    pub const ALL: [Self; 11] = [
        Self::Artwork,
        Self::Title,
        Self::Artist,
        Self::Album,
        Self::Status,
        Self::Progress,
        Self::Controls,
        Self::Volume,
        Self::Lyrics,
        Self::Visualizer,
        Self::Player,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Artwork => "Album artwork",
            Self::Title => "Track title",
            Self::Artist => "Artist",
            Self::Album => "Album",
            Self::Status => "Playback status",
            Self::Progress => "Progress",
            Self::Controls => "Playback controls",
            Self::Volume => "Volume",
            Self::Lyrics => "Lyrics",
            Self::Visualizer => "Audio visualizer",
            Self::Player => "Player information",
        }
    }
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct ViewOptions {
    pub components: Option<Vec<Component>>,
    pub max_width: Option<u16>,
    pub max_height: Option<u16>,
    pub padding_horizontal: Option<u16>,
    pub padding_vertical: Option<u16>,
    pub artwork_size: Option<ArtworkSize>,
    pub artwork_max_width: Option<u16>,
    pub orientation: Option<Orientation>,
    pub alignment: Option<Alignment>,
    pub show_borders: Option<bool>,
    pub border_style: Option<Border>,
    pub show_album: Option<bool>,
    pub show_artist: Option<bool>,
    pub show_status: Option<bool>,
    pub show_volume: Option<bool>,
    pub show_now_playing: Option<bool>,
    pub show_shortcuts: Option<bool>,
    pub show_icons: Option<bool>,
    pub show_progress: Option<bool>,
    pub cover_right: Option<bool>,
    pub chart_position: Option<crate::visualizer::Position>,
}

impl ViewOptions {
    fn validate_components(&self) -> Result<()> {
        if let Some(components) = &self.components {
            ensure!(
                components.len() <= Component::ALL.len()
                    && components
                        .iter()
                        .enumerate()
                        .all(|(i, value)| !components[..i].contains(value)),
                "A layout component can appear only once"
            );
        }
        Ok(())
    }

    pub fn component(&self, component: Component, legacy: bool) -> bool {
        self.components
            .as_ref()
            .map_or(legacy, |ordered| ordered.contains(&component))
    }

    pub fn component_order(&self, cfg: &Config, view: View) -> Vec<Component> {
        if let Some(components) = &self.components {
            return components.clone();
        }
        let appearance = self.appearance(&cfg.appearance, view);
        [
            (Component::Artwork, view.has_cover()),
            (Component::Title, true),
            (Component::Artist, appearance.show_artist),
            (Component::Album, appearance.show_album),
            (Component::Status, appearance.show_status),
            (
                Component::Volume,
                appearance.show_volume && appearance.show_status,
            ),
            (Component::Player, appearance.show_status),
            (Component::Progress, self.show_progress.unwrap_or(true)),
            (Component::Controls, appearance.show_shortcuts),
            (
                Component::Visualizer,
                view == View::Spectrum
                    || (cfg.visualizer.in_player && !matches!(view, View::Zen | View::CompactBar)),
            ),
        ]
        .into_iter()
        .filter_map(|(component, shown)| shown.then_some(component))
        .collect()
    }

    pub fn layout(&self, base: &Layout, view: View) -> Layout {
        let artwork_max_width = self.artwork_max_width.unwrap_or(base.artwork_max_width);
        let default_width = match view {
            View::Classic | View::Spectrum | View::CompactBar => base.max_width,
            View::Zen => base.max_width.min(54),
            View::Mini => base.max_width.min(46),
            View::Focus => base
                .max_width
                .min(artwork_max_width.saturating_add(12).max(44)),
        };
        Layout {
            density: base.density,
            distribution: if self.max_width.is_some() {
                Distribution::Centered
            } else {
                base.distribution
            },
            max_width: self.max_width.unwrap_or(default_width),
            artwork_max_width,
            padding_horizontal: self.padding_horizontal.unwrap_or(base.padding_horizontal),
            padding_vertical: self.padding_vertical.unwrap_or(base.padding_vertical),
            artwork_size: self.artwork_size.unwrap_or(base.artwork_size),
            orientation: self.orientation.unwrap_or(base.orientation),
            alignment: self.alignment.unwrap_or(base.alignment),
        }
    }

    pub fn appearance(&self, base: &Appearance, view: View) -> Appearance {
        Appearance {
            show_artist: self.show_artist.unwrap_or(base.show_artist),
            show_icons: self.show_icons.unwrap_or(base.show_icons),
            show_borders: self
                .show_borders
                .unwrap_or(base.show_borders && !matches!(view, View::Zen | View::CompactBar)),
            border_style: self.border_style.unwrap_or(base.border_style),
            show_album: self
                .show_album
                .unwrap_or(base.show_album && matches!(view, View::Classic | View::Spectrum)),
            show_status: self.show_status.unwrap_or(
                base.show_status && !matches!(view, View::Focus | View::Zen | View::CompactBar),
            ),
            show_volume: self.show_volume.unwrap_or(
                base.show_volume && !matches!(view, View::Focus | View::Zen | View::CompactBar),
            ),
            show_now_playing: self
                .show_now_playing
                .unwrap_or(base.show_now_playing && matches!(view, View::Classic | View::Spectrum)),
            show_shortcuts: self
                .show_shortcuts
                .unwrap_or(base.show_shortcuts && !matches!(view, View::Zen | View::CompactBar)),
            ..base.clone()
        }
    }
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct LayoutProfile {
    pub layout: Option<Layout>,
    pub views: Views,
    pub progress: Progress,
}

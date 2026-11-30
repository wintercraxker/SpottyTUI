use crate::{
    cli::View,
    config::{
        AlbumColor, Alignment, ArtworkSize, AutoSize, Border, Config, Orientation, ProgressStyle,
    },
    input::Action,
    player::Command,
};

pub const CATEGORIES: &[&str] = &[
    "General",
    "Appearance",
    "Startup",
    "Playback",
    "Artwork",
    "Lyrics",
    "Audio Visualizer",
    "Listening History",
    "Last.fm",
    "Discord",
    "Keybindings",
    "Progress Bar",
    "Cache",
    "Performance",
    "Advanced",
];

type Read = fn(&Config, View) -> String;
type Adjust = fn(&mut Config, View, i8);
type Edit = fn(&mut Config, String);

#[derive(Clone, Copy)]
pub struct Field {
    pub label: &'static str,
    pub value: Read,
    pub adjust: Option<Adjust>,
    pub edit: Option<Edit>,
    pub binding: Option<Action>,
}

macro_rules! adjust {
    ($label:literal, $group:ident.$field:ident, $get:expr, $change:expr) => {
        Field {
            label: $label,
            value: |c, _| ($get)(c.$group.$field),
            adjust: Some(|c, _, step| c.$group.$field = ($change)(c.$group.$field, step)),
            edit: None,
            binding: None,
        }
    };
}

macro_rules! toggle {
    ($label:literal, $group:ident.$field:ident) => {
        adjust!($label, $group.$field, flag, |value: bool, _| !value)
    };
}

macro_rules! number {
    ($label:literal, $group:ident.$field:ident, $min:expr, $max:expr, $step:expr) => {
        adjust!($label, $group.$field, display, |value, step| {
            (value as i128 + i128::from(step) * $step).clamp($min, $max) as _
        })
    };
}

macro_rules! choice {
    ($label:literal, $group:ident.$field:ident, $options:expr) => {
        adjust!(
            $label,
            $group.$field,
            |value| format!("‹ {} ›", name(value, $options)),
            |value, step| cycle(value, step, $options)
        )
    };
}

macro_rules! glyph {
    ($label:literal, $field:ident) => {
        Field {
            label: $label,
            value: |c, _| glyph_text(c.progress.$field.as_deref()),
            adjust: None,
            edit: Some(|c, value| c.progress.$field = (!value.is_empty()).then_some(value)),
            binding: None,
        }
    };
}

macro_rules! layout_field {
    ($label:literal, $field:ident, $get:expr, $change:expr) => {
        Field {
            label: $label,
            value: |c, view| ($get)(c.views.get(view).layout(&c.layout, view).$field),
            adjust: Some(|c, view, step| {
                let value = c.views.get(view).layout(&c.layout, view).$field;
                c.views.get_mut(view).$field = Some(($change)(value, step));
            }),
            edit: None,
            binding: None,
        }
    };
}

macro_rules! visibility {
    ($label:literal, $field:ident) => {
        Field {
            label: $label,
            value: |c, view| flag(c.views.get(view).appearance(&c.appearance, view).$field),
            adjust: Some(|c, view, _| {
                let value = c.views.get(view).appearance(&c.appearance, view).$field;
                c.views.get_mut(view).$field = Some(!value);
            }),
            edit: None,
            binding: None,
        }
    };
}

macro_rules! binding {
    ($label:literal, $action:expr) => {
        Field {
            label: $label,
            value: |c, _| {
                let keys = c.keybindings.keys($action);
                if keys.is_empty() {
                    "Unbound".into()
                } else {
                    keys.join(" / ")
                }
            },
            adjust: None,
            edit: None,
            binding: Some($action),
        }
    };
}

pub const VIEWS: &[(View, &str)] = &[
    (View::Classic, "Classic"),
    (View::Mini, "Mini"),
    (View::Focus, "Focus"),
    (View::Zen, "Zen"),
    (View::Spectrum, "Spectrum"),
    (View::CompactBar, "Compact Bar"),
];
const STYLES: &[(ProgressStyle, &str)] = &[
    (ProgressStyle::Solid, "Classic"),
    (ProgressStyle::Thin, "Minimal"),
    (ProgressStyle::Blocks, "Block"),
    (ProgressStyle::Line, "Slider"),
    (ProgressStyle::Dotted, "Dotted"),
    (ProgressStyle::Segmented, "Segmented"),
];
pub const COLORS: &[(AlbumColor, &str)] = &[
    (AlbumColor::Auto, "Auto"),
    (AlbumColor::Dominant, "Dominant"),
    (AlbumColor::Vibrant, "Vibrant"),
    (AlbumColor::Muted, "Muted"),
];
const BORDERS: &[(Border, &str)] = &[
    (Border::Rounded, "Rounded"),
    (Border::Plain, "Plain"),
    (Border::Double, "Double"),
    (Border::Thick, "Thick"),
];
const ORIENTATIONS: &[(Orientation, &str)] = &[
    (Orientation::Auto, "Auto"),
    (Orientation::Horizontal, "Horizontal"),
    (Orientation::Vertical, "Vertical"),
];
const ALIGNMENTS: &[(Alignment, &str)] = &[
    (Alignment::Center, "Center"),
    (Alignment::Left, "Left"),
    (Alignment::Right, "Right"),
];

const DENSITIES: &[(crate::config::Density, &str)] = &[
    (crate::config::Density::Compact, "Compact"),
    (crate::config::Density::Balanced, "Balanced"),
    (crate::config::Density::Spacious, "Spacious"),
];
const DISTRIBUTIONS: &[(crate::config::Distribution, &str)] = &[
    (crate::config::Distribution::Centered, "Centered"),
    (crate::config::Distribution::Adaptive, "Adaptive"),
    (crate::config::Distribution::Expanded, "Expanded"),
];
const MASCOTS: &[(crate::startup::Mascot, &str)] = &[
    (crate::startup::Mascot::Auto, "Auto"),
    (crate::startup::Mascot::Ascii, "ASCII"),
    (crate::startup::Mascot::Braille, "Braille"),
    (crate::startup::Mascot::Png, "PNG (Kitty)"),
    (crate::startup::Mascot::Minimal, "Minimal"),
];
const STARTUP_STYLES: &[(crate::startup::StyleMode, &str)] = &[
    (crate::startup::StyleMode::Portrait, "Portrait"),
    (crate::startup::StyleMode::Compact, "Compact"),
];
pub const LASTFM_CATEGORY: usize = 8;
pub const DISCORD_CATEGORY: usize = 9;

const fn account_field(label: &'static str) -> Field {
    Field {
        label,
        value: |_, _| String::new(),
        edit: None,
        adjust: None,
        binding: None,
    }
}

const LASTFM_STORAGE: &[(crate::music::lastfm::Storage, &str)] = &[
    (crate::music::lastfm::Storage::Local, "Local file"),
    (
        crate::music::lastfm::Storage::SecretService,
        "Secret Service",
    ),
];
const LASTFM: &[Field] = &[
    toggle!("Enable Last.fm", lastfm.enabled),
    account_field("API Key"),
    account_field("API Shared Secret"),
    choice!("Storage Method", lastfm.storage, LASTFM_STORAGE),
    account_field("Authorize Account"),
    account_field("Account"),
    account_field("Connection Status"),
    toggle!("Now Playing", lastfm.now_playing),
    toggle!("Scrobbling", lastfm.scrobbling),
    account_field("Test Connection"),
    account_field("Disconnect Account"),
    account_field("Import from Secret Service"),
    account_field("Create a Last.fm application"),
    account_field("Pending scrobbles"),
    account_field("Last confirmed scrobble"),
    toggle!("Persistent scrobble queue", lastfm.persistent_queue),
];
const DISCORD: &[Field] = &[
    toggle!("Enable Rich Presence", discord.enabled),
    Field {
        label: "Application ID",
        value: |cfg, _| {
            if cfg.discord.application_id.is_empty() {
                "From environment".into()
            } else {
                cfg.discord.application_id.clone()
            }
        },
        edit: Some(|cfg, value| cfg.discord.application_id = value.trim().into()),
        adjust: None,
        binding: None,
    },
    toggle!("Show album artwork", discord.show_cover),
    toggle!("Show album name", discord.show_album),
    toggle!("Show playback progress", discord.show_timing),
    toggle!("Show when paused", discord.show_when_paused),
    account_field("Connection status"),
    account_field("Test connection"),
    toggle!("Skip Spotify tracks", discord.skip_spotify),
    toggle!("Show track title", discord.show_title),
    toggle!("Show artist", discord.show_artist),
    toggle!("Show playback state", discord.show_state),
    Field {
        label: "Discord branding asset",
        value: |c, _| c.discord.brand_asset.clone(),
        edit: Some(|c, value| c.discord.brand_asset = value.trim().into()),
        adjust: None,
        binding: None,
    },
];
const MOTION_PROFILES: &[(crate::startup::MotionProfile, &str)] = &[
    (crate::startup::MotionProfile::Full, "Full"),
    (crate::startup::MotionProfile::Balanced, "Balanced"),
    (crate::startup::MotionProfile::Minimal, "Minimal"),
];

const STARTUP: &[Field] = &[
    toggle!("Show splash", startup.enabled),
    toggle!("Quick startup", startup.quick),
    toggle!("Animate splash", startup.animate),
    choice!("Animation profile", startup.motion_profile, MOTION_PROFILES),
    toggle!("Reduced motion", startup.reduced_motion),
    number!("Minimum display (ms)", startup.minimum_ms, 0, 5000, 100),
    choice!("Mascot rendering", startup.mascot, MASCOTS),
    choice!("Splash style", startup.style, STARTUP_STYLES),
];

const PLAYER_SELECTION: &[(crate::config::SelectionMode, &str)] = &[
    (crate::config::SelectionMode::Automatic, "Automatic"),
    (crate::config::SelectionMode::Manual, "Manual"),
];
const MINI_LAYOUTS: &[(crate::layout::MiniLayout, &str)] = &[
    (crate::layout::MiniLayout::Auto, "Automatic"),
    (crate::layout::MiniLayout::Horizontal, "Horizontal"),
    (crate::layout::MiniLayout::Compact, "Compact"),
    (crate::layout::MiniLayout::Lyrics, "Lyrics"),
];

const GENERAL: &[Field] = &[
    choice!("Default view", general.default_view, VIEWS),
    choice!("Spotty Mini layout", general.mini_layout, MINI_LAYOUTS),
    choice!(
        "Player selection",
        general.player_selection,
        PLAYER_SELECTION
    ),
    toggle!("Remember chosen player", general.remember_player),
    Field {
        label: "Excluded players",
        value: |cfg, _| {
            if cfg.general.excluded_players.is_empty() {
                "None".into()
            } else {
                cfg.general.excluded_players.join(", ")
            }
        },
        edit: Some(|cfg, value| {
            cfg.general.excluded_players = value
                .split(',')
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .map(str::to_owned)
                .collect();
        }),
        adjust: None,
        binding: None,
    },
    Field {
        label: "Preferred player",
        value: |c, _| c.general.preferred_player.clone(),
        adjust: None,
        edit: Some(|c, value| c.general.preferred_player = value.trim().into()),
        binding: None,
    },
    toggle!("Remember last view", general.remember_view),
];
const APPEARANCE: &[Field] = &[
    choice!("Density", layout.density, DENSITIES),
    choice!("Distribution", layout.distribution, DISTRIBUTIONS),
    toggle!(
        "Respect terminal background",
        appearance.respect_terminal_background
    ),
    toggle!("Musical icons", appearance.show_icons),
    toggle!("Borders", appearance.show_borders),
    choice!("Border style", appearance.border_style, BORDERS),
    toggle!("Album colors", dynamic_theme.enabled),
    choice!("Album color mode", dynamic_theme.color_mode, COLORS),
    number!("Color intensity (%)", dynamic_theme.intensity, 0, 100, 5),
    number!("Saturation (%)", dynamic_theme.saturation, 0, 200, 5),
    number!(
        "Theme transition (ms)",
        dynamic_theme.transition_ms,
        0,
        3000,
        25
    ),
    adjust!(
        "Minimum contrast",
        dynamic_theme.minimum_contrast,
        |v: f32| format!("{v:.1}"),
        |v: f32, step| (v + f32::from(step) * 0.5).clamp(1., 21.)
    ),
    Field {
        label: "Fallback preset",
        value: |c, _| c.dynamic_theme.fallback_theme.clone(),
        adjust: Some(|c, _, step| {
            let presets = crate::theme::presets::NAMES;
            let current = presets
                .iter()
                .position(|name| *name == c.dynamic_theme.fallback_theme)
                .unwrap_or(0);
            let index = offset(current, step, presets.len());
            c.dynamic_theme.fallback_theme = presets[index].into();
        }),
        edit: None,
        binding: None,
    },
];
const ARTWORK: &[Field] = &[
    toggle!("Load artwork", artwork.enabled),
    number!("Maximum cover width", layout.artwork_max_width, 4, 120, 2),
];
const PROGRESS: &[Field] = &[
    choice!("Progress style", progress.style, STYLES),
    toggle!("Show elapsed", progress.show_elapsed),
    toggle!("Show duration", progress.show_duration),
    toggle!("Show remaining", progress.show_remaining),
    toggle!("Show percentage", progress.show_percent),
    choice!("Progress alignment", progress.alignment, ALIGNMENTS),
    number!("Progress width (%)", progress.width_percent, 10, 100, 5),
    number!("Classic weight", progress.weight, 0, 2, 1),
    Field {
        label: "Progress color",
        value: |cfg, _| cfg.progress.color.clone().unwrap_or_else(|| "Theme".into()),
        edit: Some(|cfg, value| cfg.progress.color = (!value.is_empty()).then_some(value)),
        adjust: None,
        binding: None,
    },
    glyph!("Filled glyph", filled),
    glyph!("Empty glyph", empty),
    glyph!("Marker glyph", marker),
];
const PLAYBACK: &[Field] = &[
    number!("Volume step (%)", controls.volume_step, 1, 100, 1),
    number!("Seek step (seconds)", controls.seek_step_seconds, 1, 600, 1),
    toggle!("Track notifications", notifications.track_changes),
];
pub const KEYBINDINGS: &[Field] = &[
    binding!("Play / Pause", Action::Player(Command::Toggle)),
    binding!("Next track", Action::Player(Command::Next)),
    binding!("Previous track", Action::Player(Command::Previous)),
    binding!("Volume up", Action::Player(Command::VolumeUp)),
    binding!("Volume down", Action::Player(Command::VolumeDown)),
    binding!("Seek backward", Action::Player(Command::SeekBackward)),
    binding!("Seek forward", Action::Player(Command::SeekForward)),
    binding!("Classic", Action::View(View::Classic)),
    binding!("Mini", Action::View(View::Mini)),
    binding!("Focus", Action::View(View::Focus)),
    binding!("Zen", Action::View(View::Zen)),
    binding!("Spectrum", Action::View(View::Spectrum)),
    binding!("Compact Bar", Action::View(View::CompactBar)),
    binding!("Lyrics", Action::Lyrics),
    binding!("Main menu", Action::Menu),
    binding!("Theme Gallery", Action::Themes),
    binding!("Settings", Action::Settings),
    binding!("Media players", Action::Players),
    binding!("Help", Action::Help),
    binding!("Shuffle", Action::Player(Command::Shuffle)),
    binding!("Repeat", Action::Player(Command::Repeat)),
    binding!("Mute", Action::Player(Command::Mute)),
    binding!("Quit", Action::Quit),
];
const CACHE: &[Field] = &[
    toggle!("Persistent artwork cache", artwork.cache_enabled),
    number!("Cache limit (MiB)", artwork.max_cache_mb, 0, 4096, 10),
    toggle!("Store artwork palettes", dynamic_theme.cache_palette),
];

const AUDIO_STYLES: &[(crate::visualizer::Mode, &str)] = &[
    (crate::visualizer::Mode::Bars, "Bars"),
    (crate::visualizer::Mode::Spectrum, "Spectrum"),
];
const AUDIO_BACKENDS: &[(crate::visualizer::Backend, &str)] = &[
    (crate::visualizer::Backend::Auto, "Auto"),
    (crate::visualizer::Backend::Pipewire, "PipeWire"),
    (crate::visualizer::Backend::Pulse, "PulseAudio"),
];

pub const AUDIO_POSITIONS: &[(crate::visualizer::Position, &str)] = &[
    (crate::visualizer::Position::Below, "Below player"),
    (crate::visualizer::Position::Above, "Above player"),
    (crate::visualizer::Position::Side, "Beside player"),
];
const AUDIO_SCALES: &[(crate::visualizer::Scale, &str)] = &[
    (crate::visualizer::Scale::Linear, "Linear"),
    (crate::visualizer::Scale::Perceptual, "Perceptual"),
];

pub const VIEW_CHART_POSITION: Field = Field {
    label: "Chart position",
    value: |cfg, view| {
        name(
            cfg.views
                .get(view)
                .chart_position
                .unwrap_or(cfg.visualizer.position),
            AUDIO_POSITIONS,
        )
        .into()
    },
    adjust: Some(|cfg, view, step| {
        let current = cfg
            .views
            .get(view)
            .chart_position
            .unwrap_or(cfg.visualizer.position);
        cfg.views.get_mut(view).chart_position = Some(cycle(current, step, AUDIO_POSITIONS));
    }),
    edit: None,
    binding: None,
};

const AUDIO_DESIGNS: &[(crate::visualizer::Design, &str)] = &[
    (crate::visualizer::Design::Standard, "Standard"),
    (crate::visualizer::Design::Mirrored, "Mirrored bars"),
    (crate::visualizer::Design::Centered, "Centered spectrum"),
    (crate::visualizer::Design::Braille, "Braille spectrum"),
    (crate::visualizer::Design::Unicode, "Unicode spectrum"),
    (crate::visualizer::Design::Minimal, "Minimal pulse"),
    (crate::visualizer::Design::Dots, "Dots"),
    (crate::visualizer::Design::Horizontal, "Horizontal spectrum"),
];
pub const AUDIO_DESIGN_FIELD: Field = choice!("Chart design", visualizer.design, AUDIO_DESIGNS);
const VISUALIZER: &[Field] = &[
    Field {
        label: "Pulse monitor",
        value: |cfg, _| {
            if cfg.visualizer.pulse_source.is_empty() {
                "Default monitor".into()
            } else {
                cfg.visualizer.pulse_source.clone()
            }
        },
        edit: Some(|cfg, value| cfg.visualizer.pulse_source = value.trim().into()),
        adjust: None,
        binding: None,
    },
    toggle!("Show in player", visualizer.in_player),
    choice!("Audio style", visualizer.style, AUDIO_STYLES),
    AUDIO_DESIGN_FIELD,
    choice!("Chart position", visualizer.position, AUDIO_POSITIONS),
    choice!("Amplitude scale", visualizer.scale, AUDIO_SCALES),
    choice!("Audio backend", visualizer.backend, AUDIO_BACKENDS),
    number!("Number of bars", visualizer.bars, 8, 128, 2),
    number!("Chart height", visualizer.height, 2, 24, 1),
    number!("Frames per second", visualizer.fps, 5, 60, 1),
    Field {
        label: "Chart color",
        value: |cfg, _| {
            cfg.visualizer
                .color
                .clone()
                .unwrap_or_else(|| "Theme accent".into())
        },
        adjust: None,
        edit: Some(|cfg, value| cfg.visualizer.color = (!value.is_empty()).then_some(value)),
        binding: None,
    },
    number!("Sensitivity (%)", visualizer.sensitivity, 25, 300, 5),
    number!("Smoothing (%)", visualizer.smoothing, 0, 90, 5),
];
const LYRIC_VIEWS: &[(crate::lyrics::View, &str)] = &[
    (crate::lyrics::View::Auto, "Automatic"),
    (crate::lyrics::View::Full, "Full"),
    (crate::lyrics::View::Focus, "Focus"),
    (crate::lyrics::View::Karaoke, "Karaoke"),
    (crate::lyrics::View::Compact, "Compact"),
];
const LYRICS: &[Field] = &[
    choice!("Lyrics view", lyrics.view, LYRIC_VIEWS),
    toggle!("Show lyric timestamps", lyrics.timestamps),
    toggle!("Left-align lyrics", lyrics.left_aligned),
    number!("Active line height (%)", lyrics.center_percent, 0, 90, 5),
    number!(
        "Auto-follow delay (s)",
        lyrics.follow_after_seconds,
        0,
        120,
        1
    ),
    number!("Lyrics cache entries", lyrics.cache_entries, 0, 4096, 16),
    number!("Lyrics cache days", lyrics.cache_days, 0, 365, 1),
    adjust!(
        "Lyrics offset (ms)",
        lyrics.offset_ms,
        display,
        |v: i64, step| (v + i64::from(step) * 250).clamp(-30_000, 30_000)
    ),
];

const PERFORMANCE: &[Field] = &[number!(
    "Refresh (ms)",
    general.refresh_interval_ms,
    100,
    2000,
    50
)];
const ADVANCED: &[Field] = &[
    toggle!("Mouse navigation", general.mouse),
    toggle!("Check for updates on launch", general.check_updates),
    account_field("Check for updates"),
];

const TRACKING_MODES: &[(crate::history::Tracking, &str)] = &[
    (crate::history::Tracking::Automatic, "Automatic"),
    (crate::history::Tracking::Manual, "Manual"),
    (crate::history::Tracking::Disabled, "Disabled"),
];
const HISTORY: &[Field] = &[Field {
    label: "Listening recording",
    value: |config, _| format!("‹ {} ›", name(config.history.tracking(), TRACKING_MODES)),
    adjust: Some(|config, _, step| {
        config
            .history
            .set_tracking(cycle(config.history.tracking(), step, TRACKING_MODES));
    }),
    edit: None,
    binding: None,
}];

pub fn reset(config: &mut Config, category: usize) {
    let default = Config::default();
    match category {
        0 => {
            let setup_completed = config.general.setup_completed;
            config.general = default.general;
            config.general.setup_completed = setup_completed;
        }
        1 => {
            config.appearance = default.appearance;
            config.layout.density = default.layout.density;
            config.layout.distribution = default.layout.distribution;
            let cache = config.dynamic_theme.cache_palette;
            config.dynamic_theme = default.dynamic_theme;
            config.dynamic_theme.cache_palette = cache;
        }
        2 => config.startup = default.startup,
        3 => {
            config.controls = default.controls;
            config.notifications = default.notifications;
        }
        4 => {
            config.artwork.enabled = default.artwork.enabled;
            config.layout.artwork_max_width = default.layout.artwork_max_width;
        }
        5 => config.lyrics = default.lyrics,
        6 => config.visualizer = default.visualizer,
        7 => config.history = default.history,
        8 => config.lastfm = default.lastfm,
        9 => config.discord = default.discord,
        10 => config.keybindings = default.keybindings,
        11 => config.progress = default.progress,
        12 => {
            config.artwork.cache_enabled = default.artwork.cache_enabled;
            config.artwork.max_cache_mb = default.artwork.max_cache_mb;
            config.dynamic_theme.cache_palette = default.dynamic_theme.cache_palette;
        }
        13 => config.general.refresh_interval_ms = default.general.refresh_interval_ms,
        14 => {
            config.general.mouse = default.general.mouse;
            config.general.check_updates = default.general.check_updates;
        }
        _ => {}
    }
}

impl Field {
    pub fn description(&self) -> &'static str {
        if self.binding.is_some() {
            return "Enter replaces the primary shortcut, + adds one, Delete removes the last.";
        }
        match self.label {
            "Theme transition (ms)" => "Fade between RGB palettes. Set to 0 to apply instantly.",
            "Launcher mascot" => "Optional single-line Unicode or ASCII text.",
            "Track notifications" => "Show a desktop notification when the current track changes.",
            "Enable Last.fm" => {
                "Enable the account for playback reporting. S saves this preference."
            }
            "API Key" | "API Shared Secret" => "Enter to replace the stored credential.",
            "Storage Method" => {
                "Local file uses mode 600 and is unencrypted. S applies a storage change."
            }
            "Authorize Account" => {
                "Enter opens the browser or confirms approval. Del cancels a pending request."
            }
            "Disconnect Account" => {
                "Delete the credentials and session from the selected storage method."
            }
            "Import from Secret Service" => {
                "Copy existing credentials to Local storage and keep the original entries."
            }
            "Create a Last.fm application" => "Open Last.fm to obtain your own API credentials.",
            "Test Connection" | "Test connection" => {
                "Check the saved connection and watch the result here."
            }
            "Now Playing" => "Report the currently playing track to Last.fm.",
            "Scrobbling" => "Report tracks after enough playback to qualify.",
            "Enable Rich Presence" => {
                "Publish selected track fields to the local Discord client using your application ID."
            }
            "Show album artwork" => "Allow Discord to fetch the reported HTTPS album cover.",
            "Check for updates" => {
                "Enter checks the public GitHub release channel. Nothing is installed."
            }
            "Check for updates on launch" => {
                "Check in the background after the launcher opens. Results are cached."
            }
            "Default view" => "View opened when you start the player.",
            "Minimum display (ms)" => {
                "Keep the presentation visible while initialization runs independently. Esc skips it."
            }
            "Player selection" => {
                "Automatic prefers Spotify by default. Manual waits for your selection."
            }
            "Remember chosen player" => "Reuse the manually selected service across launches.",
            "Excluded players" => "Comma-separated MPRIS names, such as brave, vlc.",
            "Preferred player" => "Prioritize this MPRIS service or its short name.",
            "Refresh (ms)" => "Time between progress updates while playback is active.",
            "Remember last view" => "Restore your last player view at the next launch.",
            "Mouse navigation" => {
                "Enable selector scrolling and clicks on the launcher and visible player shortcuts."
            }
            "Respect terminal background" => {
                "Use the terminal background inside the player and menus."
            }
            "Musical icons" | "Show icons" => {
                "Show optional symbols beside headings and playback state."
            }
            "Panel width" => "Maximum panel width in terminal columns.",
            "Panel height" => {
                "Maximum height in terminal rows, or Auto to use the available height."
            }
            "Horizontal padding" | "Vertical padding" => {
                "Set the space between content and the panel edge."
            }
            "Borders" | "Border style" => "Choose how the player panel is framed.",
            "Alignment" => "Position this panel in the available terminal width.",
            "Orientation" => "Choose side-by-side or vertical cover placement.",
            "Cover on right" => "Place the cover to the right in a horizontal layout.",
            "Cover width" | "Cover width cap" | "Maximum cover width" => {
                "Adjust the square cover width in terminal columns."
            }
            "Album colors" => "Derive the active palette from cover art in Dynamic Album mode.",
            "Album color mode" => {
                "Choose how the album palette favors dominant or saturated colors."
            }
            "Color intensity (%)" => "Blend the fallback accent with the album accent.",
            "Saturation (%)" => "Adjust colorfulness before applying the contrast correction.",
            "Minimum contrast" => "Target contrast ratio between accents and background.",
            "Fallback preset" => "Preset used while artwork or its palette is unavailable.",
            "Load artwork" => "Download and decode cover images from MPRIS artwork URLs.",
            "Progress style" => "Choose how elapsed playback fills the progress bar.",
            "Filled glyph" | "Empty glyph" | "Marker glyph" => {
                "Enter a one-cell glyph, or submit an empty value for the default."
            }
            "Show elapsed" => "Display the playback position beside the progress bar.",
            "Show duration" => "Display the track duration beside the progress bar.",
            "Show progress" => "Display the progress bar in this view.",
            "Show artist"
            | "Show album"
            | "Show state"
            | "Show volume"
            | "Show shortcuts"
            | "Now Playing heading" => "Show or hide this row in the selected player view.",
            "Volume step (%)" => "Percentage points changed by a single volume action.",
            "Seek step (seconds)" => "Seconds moved by a forward or backward seek.",
            "Persistent artwork cache" => "Keep downloaded covers locally between launches.",
            "Cache limit (MiB)" => {
                "Bound the artwork cache and evict older files first. Zero disables disk caching."
            }
            "Store artwork palettes" => "Cache extracted colors beside the cover files.",
            "Show in player" => "Show the chart below the player during active playback.",
            "Audio style" => "Choose a bar spectrum or a frequency trace from CAVA.",
            "Audio backend" => "Choose PipeWire, PulseAudio, or automatic CAVA selection.",
            "Number of bars" => "Number of frequency bands to draw.",
            "Chart height" => "Maximum chart height in terminal rows.",
            "Frames per second" => "Maximum audio chart update rate.",
            "Chart color" => "Enter a HEX color or clear it to inherit the theme accent.",
            "Record listening activity" => {
                "Keep track, artist, album, date and observed listening time on this device."
            }
            _ => "",
        }
    }
}

pub const PROGRESS_FIELDS: &[Field] = PROGRESS;

pub fn fields(category: usize) -> &'static [Field] {
    [
        GENERAL,
        APPEARANCE,
        STARTUP,
        PLAYBACK,
        ARTWORK,
        LYRICS,
        VISUALIZER,
        HISTORY,
        LASTFM,
        DISCORD,
        KEYBINDINGS,
        PROGRESS,
        CACHE,
        PERFORMANCE,
        ADVANCED,
    ][category]
}

pub fn layout_fields(view: View) -> Vec<Field> {
    let mut fields = vec![
        layout_field!("Panel width", max_width, display, |v: u16, s: i8| v
            .saturating_add_signed(i16::from(s) * 2)
            .clamp(12, 240)),
        Field {
            label: "Panel height",
            value: |cfg, view| {
                cfg.views
                    .get(view)
                    .max_height
                    .map_or_else(|| "Auto".into(), |v| v.to_string())
            },
            adjust: Some(|cfg, view, step| {
                let value = &mut cfg.views.get_mut(view).max_height;
                *value = match (*value, step) {
                    (None, s) if s < 0 => Some(24),
                    (None, _) => Some(8),
                    (Some(4), s) if s < 0 => None,
                    (Some(v), s) => Some(v.saturating_add_signed(i16::from(s)).clamp(4, 100)),
                };
            }),
            edit: None,
            binding: None,
        },
        layout_field!(
            "Horizontal padding",
            padding_horizontal,
            display,
            |v: u16, s: i8| v.saturating_add_signed(i16::from(s)).min(12)
        ),
        layout_field!(
            "Vertical padding",
            padding_vertical,
            display,
            |v: u16, s: i8| v.saturating_add_signed(i16::from(s)).min(8)
        ),
        visibility!("Borders", show_borders),
        Field {
            label: "Border style",
            value: |c, view| {
                name(
                    c.views
                        .get(view)
                        .appearance(&c.appearance, view)
                        .border_style,
                    BORDERS,
                )
                .into()
            },
            adjust: Some(|c, view, step| {
                let current = c
                    .views
                    .get(view)
                    .appearance(&c.appearance, view)
                    .border_style;
                c.views.get_mut(view).border_style = Some(cycle(current, step, BORDERS));
            }),
            edit: None,
            binding: None,
        },
        layout_field!(
            "Alignment",
            alignment,
            |v| name(v, ALIGNMENTS).into(),
            |v, s| cycle(v, s, ALIGNMENTS)
        ),
        visibility!("Show artist", show_artist),
        visibility!("Show album", show_album),
        visibility!("Show state", show_status),
        visibility!("Show volume", show_volume),
        visibility!("Show shortcuts", show_shortcuts),
        visibility!("Show icons", show_icons),
    ];
    if view.has_cover() {
        fields.insert(
            0,
            layout_field!(
                "Cover width cap",
                artwork_max_width,
                display,
                |v: u16, s: i8| v.saturating_add_signed(i16::from(s) * 2).clamp(4, 120)
            ),
        );
        fields.insert(
            0,
            layout_field!(
                "Cover width",
                artwork_size,
                |value| match value {
                    ArtworkSize::Auto(_) => "Auto".into(),
                    ArtworkSize::Columns(v) => v.to_string(),
                },
                |value, step| match value {
                    ArtworkSize::Auto(_) if step < 0 => ArtworkSize::Columns(24),
                    ArtworkSize::Auto(_) => ArtworkSize::Columns(6),
                    ArtworkSize::Columns(v) if step < 0 && v <= 6 =>
                        ArtworkSize::Auto(AutoSize::Auto),
                    ArtworkSize::Columns(v) => ArtworkSize::Columns(
                        v.saturating_add_signed(i16::from(step) * 2).clamp(6, 120)
                    ),
                }
            ),
        );
    }
    if view.has_cover() {
        fields.insert(
            1,
            layout_field!(
                "Orientation",
                orientation,
                |v| name(v, ORIENTATIONS).into(),
                |v, s| cycle(v, s, ORIENTATIONS)
            ),
        );
    }
    if view.has_cover() {
        fields.push(view_flag("Cover on right"));
    }
    if view == View::CompactBar {
        fields.retain(|field| {
            !matches!(
                field.label,
                "Panel height" | "Vertical padding" | "Borders" | "Border style" | "Show album"
            )
        });
    } else {
        fields.push(visibility!("Now Playing heading", show_now_playing));
    }
    fields.push(view_flag("Show progress"));
    fields
}

fn view_flag(label: &'static str) -> Field {
    if label == "Cover on right" {
        Field {
            label,
            value: |c, view| flag(c.views.get(view).cover_right.unwrap_or(false)),
            adjust: Some(|c, view, _| {
                let field = &mut c.views.get_mut(view).cover_right;
                *field = Some(!field.unwrap_or(false));
            }),
            edit: None,
            binding: None,
        }
    } else {
        Field {
            label,
            value: |c, view| flag(c.views.get(view).show_progress.unwrap_or(true)),
            adjust: Some(|c, view, _| {
                let field = &mut c.views.get_mut(view).show_progress;
                *field = Some(!field.unwrap_or(true));
            }),
            edit: None,
            binding: None,
        }
    }
}

pub fn name<T: Copy + PartialEq>(value: T, options: &[(T, &'static str)]) -> &'static str {
    options
        .iter()
        .find(|(candidate, _)| *candidate == value)
        .map_or("", |(_, name)| *name)
}

pub fn cycle<T: Copy + PartialEq>(value: T, step: i8, options: &[(T, &str)]) -> T {
    let index = options
        .iter()
        .position(|(candidate, _)| *candidate == value)
        .unwrap_or(0);
    options[offset(index, step, options.len())].0
}

fn offset(index: usize, step: i8, count: usize) -> usize {
    (index as isize + isize::from(step)).rem_euclid(count as isize) as usize
}

fn display(value: impl ToString) -> String {
    value.to_string()
}
fn flag(value: bool) -> String {
    if value { "● On" } else { "○ Off" }.into()
}
fn glyph_text(value: Option<&str>) -> String {
    value.map_or_else(|| "Default".into(), |s| format!("‘{s}’"))
}

pub fn reset_layout_field(cfg: &mut Config, view: View, label: &str) -> bool {
    let options = cfg.views.get_mut(view);
    match label {
        "Panel width" => options.max_width = None,
        "Panel height" => options.max_height = None,
        "Horizontal padding" => options.padding_horizontal = None,
        "Vertical padding" => options.padding_vertical = None,
        "Borders" => options.show_borders = None,
        "Border style" => options.border_style = None,
        "Alignment" => options.alignment = None,
        "Orientation" => options.orientation = None,
        "Cover width" => options.artwork_size = None,
        "Cover width cap" => options.artwork_max_width = None,
        "Cover on right" => options.cover_right = None,
        "Chart position" => options.chart_position = None,
        "Chart design" => cfg.visualizer.design = Default::default(),
        "Show artist" => options.show_artist = None,
        "Show album" => options.show_album = None,
        "Show state" => options.show_status = None,
        "Show volume" => options.show_volume = None,
        "Show shortcuts" => options.show_shortcuts = None,
        "Show icons" => options.show_icons = None,
        "Now Playing heading" => options.show_now_playing = None,
        "Show progress" => options.show_progress = None,
        "Progress style" => cfg.progress.style = Default::default(),
        "Show elapsed" => {
            cfg.progress.show_elapsed = crate::config::Progress::default().show_elapsed
        }
        "Show duration" => {
            cfg.progress.show_duration = crate::config::Progress::default().show_duration
        }
        "Filled glyph" => cfg.progress.filled = None,
        "Empty glyph" => cfg.progress.empty = None,
        "Marker glyph" => cfg.progress.marker = None,
        _ => return false,
    }
    true
}

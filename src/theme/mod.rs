pub(crate) mod custom;
pub mod palette;
pub(crate) mod presets;

use std::path::Path;

use ratatui::style::Color;

use self::palette::{Palette, Rgb, legible, mix};
use crate::config::{AlbumColor, Appearance, DynamicTheme, ThemeMode};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Theme {
    pub background: Color,
    pub surface: Color,
    pub accent: Color,
    pub border: Color,
    pub title: Color,
    pub artist: Color,
    pub album: Color,
    pub progress: Color,
    pub progress_empty: Color,
    pub shortcut: Color,
    pub status: Color,
    pub heading: Color,
    pub selection: Color,
    pub keycap: Color,
    pub visualizer: Color,
    pub lyric_active: Color,
    pub lyric_inactive: Color,
    pub notification: Color,
}

pub const COLOR_FIELDS: &[&str] = &[
    "background",
    "accent",
    "border",
    "title",
    "artist",
    "album",
    "progress",
    "progress_empty",
    "shortcut",
    "status",
    "heading",
    "selection",
    "keycap",
    "visualizer",
    "lyric_active",
    "lyric_inactive",
    "notification",
];

pub(crate) fn blend_color(from: Color, to: Color, amount: f32) -> Color {
    match (from, to) {
        (Color::Rgb(..), Color::Rgb(..)) => {
            as_color(mix(color_as_rgb(from), color_as_rgb(to), amount))
        }
        _ => to,
    }
}

impl Theme {
    pub fn interpolate(self, target: Self, amount: f32) -> Self {
        let mut result = target;
        for field in 0..COLOR_FIELDS.len() {
            result.set_color(
                field,
                blend_color(self.color(field), target.color(field), amount),
            );
        }
        result.background = blend_color(self.background, target.background, amount);
        result
    }

    pub fn color(&self, field: usize) -> Color {
        [
            self.surface,
            self.accent,
            self.border,
            self.title,
            self.artist,
            self.album,
            self.progress,
            self.progress_empty,
            self.shortcut,
            self.status,
            self.heading,
            self.selection,
            self.keycap,
            self.visualizer,
            self.lyric_active,
            self.lyric_inactive,
            self.notification,
        ][field]
    }

    pub fn set_color(&mut self, field: usize, color: Color) {
        let fields = [
            &mut self.surface,
            &mut self.accent,
            &mut self.border,
            &mut self.title,
            &mut self.artist,
            &mut self.album,
            &mut self.progress,
            &mut self.progress_empty,
            &mut self.shortcut,
            &mut self.status,
            &mut self.heading,
            &mut self.selection,
            &mut self.keycap,
            &mut self.visualizer,
            &mut self.lyric_active,
            &mut self.lyric_inactive,
            &mut self.notification,
        ];
        *fields.into_iter().nth(field).expect("known theme field") = color;
        if field == 0 && self.background != Color::Reset {
            self.background = color;
        }
    }

    fn from_colors([background, accent, title, artist, album, track]: [u32; 6]) -> Self {
        let [background, accent, title, artist, album, progress_empty] =
            [background, accent, title, artist, album, track].map(Color::from_u32);
        Self {
            background,
            surface: background,
            accent,
            border: accent,
            title,
            artist,
            album,
            progress: accent,
            progress_empty,
            shortcut: accent,
            status: accent,
            heading: accent,
            selection: accent,
            keycap: accent,
            visualizer: accent,
            lyric_active: accent,
            lyric_inactive: album,
            notification: accent,
        }
    }

    fn terminal() -> Self {
        Self {
            background: Color::Reset,
            surface: Color::Reset,
            accent: Color::Cyan,
            border: Color::Reset,
            title: Color::Reset,
            artist: Color::Reset,
            album: Color::Reset,
            progress: Color::Cyan,
            progress_empty: Color::Reset,
            shortcut: Color::Cyan,
            status: Color::Reset,
            heading: Color::Cyan,
            selection: Color::Cyan,
            keycap: Color::Cyan,
            visualizer: Color::Cyan,
            lyric_active: Color::Cyan,
            lyric_inactive: Color::Reset,
            notification: Color::Cyan,
        }
    }

    fn with_album(
        self,
        palette: Palette,
        source: Rgb,
        minimum: f32,
        backdrop: Rgb,
        intensity: u8,
    ) -> Self {
        let accent = legible(source, backdrop, minimum);
        let secondary = legible(
            mix(
                accent,
                palette.dominant,
                0.32 * f32::from(intensity) / 100.0,
            ),
            backdrop,
            minimum,
        );
        let neutral = |color| {
            let Color::Rgb(r, g, b) = color else {
                return color;
            };
            as_color(legible([r, g, b], backdrop, minimum))
        };
        Self {
            accent: as_color(accent),
            border: as_color(secondary),
            title: neutral(self.title),
            artist: neutral(self.artist),
            album: neutral(self.album),
            progress: as_color(accent),
            progress_empty: as_color(legible(mix(backdrop, accent, 0.28), backdrop, 2.0)),
            shortcut: as_color(accent),
            status: as_color(secondary),
            heading: as_color(accent),
            selection: as_color(accent),
            keycap: as_color(accent),
            visualizer: as_color(accent),
            lyric_active: as_color(accent),
            lyric_inactive: neutral(self.album),
            notification: as_color(accent),
            ..self
        }
    }
}

pub fn parse_hex(color: &str) -> anyhow::Result<Color> {
    let hex = color
        .strip_prefix('#')
        .filter(|hex| hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or_else(|| anyhow::anyhow!("Use a #RRGGBB color"))?;
    Ok(Color::from_u32(u32::from_str_radix(hex, 16)?))
}

pub fn hex(color: Color) -> String {
    match color {
        Color::Rgb(r, g, b) => format!("#{r:02X}{g:02X}{b:02X}"),
        color => color.to_string(),
    }
}

fn as_color([r, g, b]: Rgb) -> Color {
    Color::Rgb(r, g, b)
}

fn color_as_rgb(color: Color) -> Rgb {
    match color {
        Color::Rgb(r, g, b) => [r, g, b],
        _ => [23, 23, 23],
    }
}

pub struct Selection {
    base: Theme,
    minimum: f32,
    backdrop: Rgb,
    dynamic: bool,
    mode: AlbumColor,
    intensity: u8,
    saturation: u8,
    pub warning: Option<&'static str>,
}

impl Selection {
    pub fn apply_name(appearance: &mut Appearance, name: &str) {
        appearance.theme_mode = Some(match name {
            "album" => ThemeMode::Album,
            "terminal" => ThemeMode::Terminal,
            name if preset(name).is_some() => ThemeMode::Preset,
            _ => ThemeMode::Custom,
        });
        appearance.theme = name.to_owned();
    }

    pub fn name(appearance: &Appearance) -> &str {
        match appearance.theme_mode {
            Some(ThemeMode::Album) => "album",
            Some(ThemeMode::Terminal) => "terminal",
            None if matches!(
                appearance.theme.as_str(),
                "" | "default" | "lavender" | "album"
            ) =>
            {
                "album"
            }
            _ if appearance.theme == "mono" => "monochrome",
            _ if appearance.theme.is_empty() => "catppuccin-mocha",
            _ => &appearance.theme,
        }
    }

    pub fn load(
        appearance: &Appearance,
        dynamic: &DynamicTheme,
        directory: &Path,
        cli: Option<&str>,
    ) -> Self {
        let name = cli.unwrap_or(&appearance.theme);
        let (mode, name) = if let Some(name) = cli {
            match name {
                "album" => (ThemeMode::Album, ""),
                "terminal" => (ThemeMode::Terminal, ""),
                name if preset(name).is_some() => (ThemeMode::Preset, name),
                name => (ThemeMode::Custom, name),
            }
        } else {
            let default_mode =
                if name.is_empty() || matches!(name, "default" | "lavender" | "album") {
                    ThemeMode::Album
                } else {
                    ThemeMode::Preset
                };
            (appearance.theme_mode.unwrap_or(default_mode), name)
        };
        let fallback = preset(&dynamic.fallback_theme).unwrap_or_else(default_theme);
        let (mut base, warning) = match mode {
            ThemeMode::Album => (
                fallback,
                preset(&dynamic.fallback_theme)
                    .is_none()
                    .then_some("Unknown album fallback theme"),
            ),
            ThemeMode::Terminal => (Theme::terminal(), None),
            ThemeMode::Preset => preset(if name.is_empty() {
                "catppuccin-mocha"
            } else {
                name
            })
            .map_or((fallback, Some("Unknown preset theme")), |theme| {
                (theme, None)
            }),
            ThemeMode::Custom => match custom::load(directory, name, fallback) {
                Ok(theme) => (theme, None),
                Err(error) => {
                    tracing::warn!(%error, "Cannot load custom theme");
                    (fallback, Some("Could not load custom theme"))
                }
            },
        };
        let minimum = dynamic.minimum_contrast;
        let album_mode = dynamic.color_mode;
        let intensity = dynamic.intensity;
        let dynamic_saturation = dynamic.saturation;
        let dynamic = mode == ThemeMode::Album && dynamic.enabled;
        let mut backdrop = color_as_rgb(base.background);
        if appearance.respect_terminal_background || mode == ThemeMode::Terminal {
            base.background = Color::Reset;
            if let Some(terminal) = terminal_background() {
                backdrop = terminal;
                if mode != ThemeMode::Terminal {
                    base.surface = as_color(terminal);
                }
                if dynamic {
                    for color in [
                        &mut base.accent,
                        &mut base.border,
                        &mut base.title,
                        &mut base.artist,
                        &mut base.album,
                        &mut base.progress,
                        &mut base.shortcut,
                        &mut base.status,
                    ] {
                        *color = as_color(legible(color_as_rgb(*color), backdrop, minimum));
                    }
                    base.progress_empty =
                        as_color(legible(color_as_rgb(base.progress_empty), backdrop, 2.0));
                }
            }
        }
        Self {
            base,
            minimum,
            backdrop,
            dynamic,
            mode: album_mode,
            intensity,
            saturation: dynamic_saturation,
            warning,
        }
    }

    pub fn theme(&self, palette: Option<Palette>) -> Theme {
        if let Some(palette) = palette.filter(|_| self.dynamic && self.intensity > 0) {
            self.base.with_album(
                palette,
                palette::saturate(
                    palette::source(
                        palette,
                        self.mode,
                        self.intensity,
                        color_as_rgb(self.base.accent),
                    ),
                    self.saturation,
                ),
                self.minimum,
                self.backdrop,
                self.intensity,
            )
        } else {
            self.base
        }
    }
}

fn terminal_background() -> Option<Rgb> {
    // COLORFGBG is the terminal's ANSI palette index when it publishes one.
    let code = std::env::var("COLORFGBG")
        .ok()?
        .rsplit(';')
        .next()?
        .parse::<u8>()
        .ok()?;
    let rgb = match code {
        0..=15 => [
            [0, 0, 0],
            [128, 0, 0],
            [0, 128, 0],
            [128, 128, 0],
            [0, 0, 128],
            [128, 0, 128],
            [0, 128, 128],
            [192, 192, 192],
            [128, 128, 128],
            [255, 0, 0],
            [0, 255, 0],
            [255, 255, 0],
            [0, 0, 255],
            [255, 0, 255],
            [0, 255, 255],
            [255, 255, 255],
        ][usize::from(code)],
        16..=231 => {
            let levels = [0, 95, 135, 175, 215, 255];
            let index = usize::from(code - 16);
            [levels[index / 36], levels[index / 6 % 6], levels[index % 6]]
        }
        _ => [8 + 10 * (code - 232); 3],
    };
    Some(rgb)
}

pub(crate) fn default_theme() -> Theme {
    presets::get("catppuccin-mocha").unwrap_or_else(Theme::terminal)
}

fn preset(name: &str) -> Option<Theme> {
    presets::get(match name {
        "default" | "lavender" => "catppuccin-mocha",
        "mono" => "monochrome",
        name => name,
    })
}

pub fn list(directory: &Path) -> Vec<String> {
    let mut names = vec!["album".into(), "terminal".into()];
    names.extend(presets::NAMES.iter().map(|name| (*name).into()));
    names.extend(
        custom::names(directory).into_iter().filter(|name| {
            !matches!(name.as_str(), "album" | "terminal") && preset(name).is_none()
        }),
    );
    names
}

pub struct Transition {
    from: Theme,
    target: Theme,
    start: std::time::Instant,
    duration: std::time::Duration,
}

impl Transition {
    pub fn new(theme: Theme) -> Self {
        Self {
            from: theme,
            target: theme,
            start: std::time::Instant::now(),
            duration: std::time::Duration::ZERO,
        }
    }

    pub fn select(&mut self, target: Theme, now: std::time::Instant, ms: u16) {
        if target != self.target {
            self.from = self.color(now);
            self.target = target;
            self.start = now;
            self.duration = std::time::Duration::from_millis(ms.into());
        } else if ms == 0 {
            self.duration = std::time::Duration::ZERO;
        }
    }

    pub fn active(&self, now: std::time::Instant) -> bool {
        now.saturating_duration_since(self.start) < self.duration
    }

    pub fn deadline(
        &self,
        now: std::time::Instant,
        interval: std::time::Duration,
    ) -> Option<std::time::Instant> {
        self.active(now).then(|| {
            let elapsed = now.saturating_duration_since(self.start);
            let remainder = elapsed.as_nanos() % interval.as_nanos();
            (now + (interval - std::time::Duration::from_nanos(remainder as u64)))
                .min(self.start + self.duration)
        })
    }

    pub fn color(&self, now: std::time::Instant) -> Theme {
        if !self.active(now) {
            return self.target;
        }
        let t =
            now.saturating_duration_since(self.start).as_secs_f32() / self.duration.as_secs_f32();
        self.from.interpolate(self.target, t * t * (3.0 - 2.0 * t))
    }
}

pub fn startup_palette(directory: &Path) -> Option<Palette> {
    use std::io::Read;
    let file = std::fs::File::open(directory.join("last-album-palette-v2.json")).ok()?;
    let mut bytes = Vec::new();
    file.take(512).read_to_end(&mut bytes).ok()?;
    serde_json::from_slice(&bytes).ok()
}

pub fn remember_palette(directory: &Path, palette: Palette) -> anyhow::Result<()> {
    use std::io::Write;
    std::fs::create_dir_all(directory)?;
    let mut file = tempfile::NamedTempFile::new_in(directory)?;
    file.write_all(&serde_json::to_vec(&palette)?)?;
    file.persist(directory.join("last-album-palette-v2.json"))?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn interrupted_fades_use_elapsed_time_and_reduce_motion_immediately() {
        use std::time::{Duration, Instant};
        let start = Instant::now();
        let initial = presets::get("collection:ivory").unwrap();
        let next = presets::get("collection:obsidian").unwrap();
        let target = presets::get("collection:matcha").unwrap();
        let mut fade = Transition::new(initial);
        fade.select(next, start, 200);
        let middle = start + Duration::from_millis(100);
        assert_eq!(fade.color(middle), initial.interpolate(next, 0.5));
        assert!(fade.deadline(middle, Duration::from_millis(33)).is_some());
        let at_interrupt = fade.color(middle);
        fade.select(target, middle, 200);
        assert_eq!(fade.color(middle), at_interrupt);
        fade.select(target, middle + Duration::from_millis(5), 0);
        assert_eq!(fade.color(middle + Duration::from_millis(5)), target);
        assert!(fade.deadline(middle, Duration::from_millis(16)).is_none());
    }

    #[test]
    fn selects_fallback_until_matching_artwork_is_ready() {
        let dynamic = DynamicTheme::default();
        let appearance = Appearance::default();
        assert_eq!(Selection::name(&appearance), "catppuccin-mocha");
        assert_eq!(
            Selection::load(&appearance, &dynamic, Path::new("."), None).theme(None),
            default_theme()
        );
        let theme = Selection::load(&appearance, &dynamic, Path::new("."), Some("album"));
        let base = theme.theme(None);
        let palette = Palette {
            dominant: [191, 50, 20],
            accent: [191, 50, 20],
            vibrant: [191, 50, 20],
        };
        assert_ne!(theme.theme(Some(palette)).accent, base.accent);
        assert_eq!(theme.theme(None), base);
        let theme = Selection::load(&appearance, &dynamic, Path::new("."), Some("unknown-theme"));
        assert_eq!(theme.theme(None), base);
        assert!(theme.warning.is_some());
    }
}

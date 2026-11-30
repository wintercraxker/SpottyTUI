use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use image::{
    ImageEncoder, RgbaImage,
    codecs::png::{CompressionType, FilterType, PngEncoder},
};

use ratatui::{Frame, layout::Rect, style::Style};
use serde::{Deserialize, Serialize};

use crate::{
    artwork::Protocol,
    launcher::{Graphic, Placement},
    player::State,
    theme::Theme,
    ui::{self, branding},
};

const FRAME: Duration = Duration::from_millis(40);
const FADE_FRAMES: u64 = 5;
const PORTRAIT_COLS: u16 = 54;
const PORTRAIT_ROWS: u16 = 17;
const SMALL_COLS: u16 = 30;
const SMALL_ROWS: u16 = 9;

struct Expression {
    png: &'static [u8],
    braille: &'static str,
    ascii: &'static str,
}

macro_rules! expression {
    ($name:literal) => {
        Expression {
            png: include_bytes!(concat!("../assets/startup/rendered/", $name, ".png")),
            braille: include_str!(concat!("../assets/startup/rendered/", $name, ".braille")),
            ascii: include_str!(concat!("../assets/startup/rendered/", $name, ".ascii")),
        }
    };
}

const EXPRESSIONS: [Expression; 5] = [
    expression!("agnes-1"),
    expression!("agnes-2"),
    expression!("agnes-3"),
    expression!("agnes-4"),
    expression!("agnes"),
];

#[derive(Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Mascot {
    #[default]
    Auto,
    Ascii,
    Braille,
    Minimal,
    #[serde(alias = "graphic")]
    Png,
}

impl Mascot {
    pub fn resolve(self, protocol: Protocol) -> Self {
        match self {
            Self::Auto | Self::Png if protocol == Protocol::Kitty => Self::Png,
            Self::Auto | Self::Png => Self::Braille,
            mode => mode,
        }
    }
}

#[derive(Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum StyleMode {
    #[default]
    Portrait,
    Compact,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum MotionProfile {
    Full,
    #[default]
    Balanced,
    Minimal,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(default)]
pub struct Options {
    pub enabled: bool,
    pub mascot: Mascot,
    pub animate: bool,
    pub reduced_motion: bool,
    pub motion_profile: MotionProfile,
    pub quick: bool,
    pub style: StyleMode,
    pub minimum_ms: u16,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            enabled: true,
            mascot: Mascot::Auto,
            animate: true,
            reduced_motion: false,
            motion_profile: MotionProfile::Balanced,
            quick: false,
            style: StyleMode::Portrait,
            minimum_ms: 3000,
        }
    }
}

impl Options {
    pub fn motion_reduced(self) -> bool {
        self.reduced_motion || self.motion_profile == MotionProfile::Minimal
    }

    pub fn frame_interval(self) -> Duration {
        match self.motion_profile {
            MotionProfile::Full => Duration::from_millis(16),
            MotionProfile::Balanced | MotionProfile::Minimal => Duration::from_millis(33),
        }
    }
}

pub struct Startup {
    visible: bool,
    began: Instant,
    opened: Option<Instant>,
    stage: Stage,
    presented: bool,
    mascot: Mascot,
    options: Options,
    compact: [Option<Vec<String>>; EXPRESSIONS.len()],
    decoded: [Option<RgbaImage>; 4],
    blend: Option<(u64, Arc<[u8]>)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Loading,
    SettingUp,
    Connecting,
    Ready,
    Failed,
}

impl Stage {
    fn minimum(self, total: u16) -> Duration {
        let weight = match self {
            Self::Loading | Self::SettingUp | Self::Ready | Self::Failed => 7,
            Self::Connecting => 9,
        };
        Duration::from_millis(u64::from(total) * weight / 30)
    }
}

impl Startup {
    pub fn new(options: Options, protocol: Protocol, direct: bool) -> Self {
        Self {
            visible: options.enabled && !options.quick && !direct && options.minimum_ms != 0,
            began: Instant::now(),
            opened: None,
            stage: Stage::Loading,
            presented: false,
            mascot: options.mascot.resolve(protocol),
            options,
            compact: Default::default(),
            decoded: Default::default(),
            blend: None,
        }
    }

    pub fn active(&self) -> bool {
        self.visible
    }

    pub fn finish(&mut self) {
        self.visible = false;
        self.compact = Default::default();
        self.decoded = Default::default();
        self.blend = None;
    }

    /// Advance at most one visual stage per frame, even if discovery finished
    /// before the first presentation frame or the scheduler wakes up late.
    pub fn advance(&mut self, state: &State, now: Instant) -> bool {
        if !self.active()
            || self
                .stage_deadline(state)
                .is_none_or(|deadline| now < deadline)
        {
            return false;
        }
        self.blend = None;
        self.stage = match self.stage {
            Stage::Loading => Stage::SettingUp,
            Stage::SettingUp => Stage::Connecting,
            Stage::Connecting if matches!(state, State::Error) => Stage::Failed,
            Stage::Connecting => Stage::Ready,
            Stage::Ready | Stage::Failed => {
                self.finish();
                return true;
            }
        };
        self.began = now;
        self.presented = false;
        true
    }

    fn stage_deadline(&self, state: &State) -> Option<Instant> {
        (self.active() && self.presented && self.completed(state))
            .then(|| self.began + self.stage.minimum(self.options.minimum_ms))
    }

    fn completed(&self, state: &State) -> bool {
        match self.stage {
            Stage::Loading => !matches!(state, State::Loading),
            Stage::SettingUp => !matches!(state, State::Loading | State::SettingUp),
            Stage::Connecting => !state.loading(),
            Stage::Ready | Stage::Failed => true,
        }
    }

    pub fn deadline(&self, state: &State, now: Instant) -> Option<Instant> {
        let stage = self.stage_deadline(state);
        let visual = if self.active() && self.presented && self.animating() {
            let elapsed = now.saturating_duration_since(self.began);
            let span = self.stage.minimum(self.options.minimum_ms);
            let span = if matches!(self.stage, Stage::Ready | Stage::Failed) {
                span.min(FRAME * FADE_FRAMES as u32)
            } else {
                span
            };
            let frame = (elapsed.as_millis() / FRAME.as_millis()) as u32;
            let next = FRAME * (frame + 1);
            (next <= span).then_some(self.began + next)
        } else {
            None
        };
        stage.into_iter().chain(visual).min()
    }

    fn animating(&self) -> bool {
        self.options.animate && !self.options.motion_reduced()
    }

    fn mark_presented(&mut self, now: Instant) {
        self.opened.get_or_insert(now);
        if !self.presented {
            self.began = now;
            self.presented = true;
        }
    }

    pub fn draw(
        &mut self,
        frame: &mut Frame<'_>,
        theme: Theme,
        state: &State,
        now: Instant,
        cell_aspect: f32,
    ) -> Placement<'static> {
        self.mark_presented(now);
        let screen = frame.area();
        let portrait_enabled =
            self.options.style == StyleMode::Portrait && self.mascot != Mascot::Minimal;
        let wide = portrait_enabled && screen.width >= 72 && screen.height >= 12;
        let stacked =
            portrait_enabled && !wide && screen.height >= 18 && screen.width >= SMALL_COLS + 2;
        let label_rows = 8;
        let portrait_width = if screen.width >= 108 {
            PORTRAIT_COLS
        } else {
            SMALL_COLS
        };
        let column = (screen.width - portrait_width.min(screen.width))
            .saturating_sub(6)
            .min(38);
        let width = if wide {
            portrait_width + 6 + column
        } else {
            screen.width.min(46)
        };
        let art_rows = if wide {
            PORTRAIT_ROWS.min(screen.height)
        } else {
            SMALL_ROWS
        };
        let height = if wide {
            label_rows.max(art_rows)
        } else if stacked {
            label_rows + SMALL_ROWS + 1
        } else {
            label_rows.min(screen.height)
        };
        let x = screen.x + (screen.width - width) / 2;
        let y = screen.y + (screen.height - height) / 2;
        let art = if wide {
            Rect::new(x, y, portrait_width, art_rows)
        } else if stacked {
            Rect::new(x, y, width, SMALL_ROWS)
        } else {
            Rect::default()
        };
        let text = if wide {
            Rect::new(
                x + portrait_width + 6,
                y + (height - label_rows) / 2,
                column,
                label_rows,
            )
        } else if stacked {
            Rect::new(x, y + SMALL_ROWS + 1, width, label_rows)
        } else {
            Rect::new(x, y, width, height)
        };

        let (stage, title, detail) = match self.stage {
            Stage::Loading => (0, "Loading", "Configuration and resources"),
            Stage::SettingUp => (1, "Setting up", "Theme and terminal session"),
            Stage::Connecting => (2, "Connecting", "Discovering media players"),
            Stage::Ready if matches!(state, State::Connected(_)) => {
                (3, "Ready", "Media player connected")
            }
            Stage::Ready => (3, "Ready", "No media player detected"),
            Stage::Failed => (2, "Connection failed", "The session bus will be retried"),
        };
        let elapsed = now.saturating_duration_since(self.began);
        let opened = now.saturating_duration_since(self.opened.unwrap_or(now));
        let motion = self.animating();
        let fraction = if motion {
            (elapsed.as_secs_f32()
                / self
                    .stage
                    .minimum(self.options.minimum_ms)
                    .as_secs_f32()
                    .max(0.001))
            .clamp(0., 1.)
        } else {
            1.
        };
        let bar_width = usize::from(text.width.min(34));
        let progress = match self.stage {
            Stage::Ready => 1.,
            Stage::Failed => 0.75,
            _ => (stage as f32 + if self.completed(state) { fraction } else { 0. }) / 4.,
        };
        let units = (bar_width as f32 * 8. * progress).round() as usize;
        let bar: String = (0..bar_width)
            .map(|index| {
                let value = units.saturating_sub(index * 8).min(8);
                ['┄', '▏', '▎', '▍', '▌', '▋', '▊', '▉', '━'][value]
            })
            .collect();
        let secondary = Style::default().fg(theme.artist);
        let accent = Style::default().fg(theme.accent).bold();
        let step = (elapsed.as_millis() / FRAME.as_millis()) as u64;
        let title_ink = if motion {
            crate::theme::blend_color(
                theme.accent,
                theme.artist,
                (1. - step as f32 / 4.).max(0.) * 0.65,
            )
        } else {
            theme.accent
        };
        let brand = "SPOTTY TUI";
        let revealed = if motion {
            (1 + opened.as_millis() as usize / 50).min(brand.len())
        } else {
            brand.len()
        };
        for (row, value, style) in [
            (
                0,
                brand[..revealed].to_owned() + &" ".repeat(brand.len() - revealed),
                Style::default().fg(theme.heading).bold(),
            ),
            (
                1,
                if !motion || opened >= Duration::from_millis(200) {
                    branding::TAGLINE
                } else {
                    ""
                }
                .into(),
                secondary,
            ),
            (3, title.into(), Style::default().fg(title_ink).bold()),
            (4, detail.into(), secondary),
            (5, bar, accent),
            (
                7,
                concat!("v", env!("CARGO_PKG_VERSION"), "  ·  Esc skip").into(),
                secondary,
            ),
        ] {
            ui::text(frame, branding::line_at(text, row), &value, style, !wide);
        }
        self.portrait(
            frame,
            art,
            theme,
            cell_aspect,
            if self.options.animate { stage } else { 4 },
            if motion { step } else { FADE_FRAMES },
        )
    }

    fn portrait(
        &mut self,
        frame: &mut Frame<'_>,
        area: Rect,
        theme: Theme,
        cell_aspect: f32,
        expression: usize,
        step: u64,
    ) -> Placement<'static> {
        if area.is_empty() {
            return Placement::default();
        }
        let portrait = &EXPRESSIONS[expression];
        if self.mascot == Mascot::Png {
            return Placement {
                area: branding::fitted(area, 1.6 * cell_aspect),
                image: Some(self.graphic(expression, step)),
                ..Placement::default()
            };
        }
        let large = area.width >= PORTRAIT_COLS && area.height >= PORTRAIT_ROWS;
        let full = match self.mascot {
            Mascot::Braille => portrait.braille,
            Mascot::Ascii => portrait.ascii,
            _ => return Placement::default(),
        };
        let rows = if large { PORTRAIT_ROWS } else { SMALL_ROWS };
        let y = (area.height - rows) / 2;
        let compact = if large {
            None
        } else {
            let braille = self.mascot == Mascot::Braille;
            Some(self.compact[expression].get_or_insert_with(|| compact_portrait(full, braille)))
        };
        let mut full_lines = full.lines();
        for index in 0..rows {
            let line = match &compact {
                Some(lines) => &lines[usize::from(index)],
                None => full_lines.next().unwrap_or_default(),
            };
            ui::text(
                frame,
                branding::line_at(area, y + index),
                line,
                Style::default().fg(theme.accent),
                true,
            );
        }
        Placement::default()
    }

    fn graphic(&mut self, expression: usize, step: u64) -> (u64, Graphic<'static>) {
        let original = |index: usize| {
            (
                u64::MAX - 1 - index as u64,
                Graphic::Borrowed(EXPRESSIONS[index].png),
            )
        };
        if expression == 0 || expression >= 4 || self.stage == Stage::Failed || step >= FADE_FRAMES
        {
            return original(expression);
        }
        if step == 0 {
            return original(expression - 1);
        }
        let id = u64::MAX - 8 - (expression as u64 * FADE_FRAMES + step);
        if let Some((cached, png)) = &self.blend
            && *cached == id
        {
            return (id, Graphic::Shared(Arc::clone(png)));
        }
        self.decoded[..expression - 1].fill(None);
        for index in [expression - 1, expression] {
            if self.decoded[index].is_none() {
                self.decoded[index] = image::load_from_memory(EXPRESSIONS[index].png)
                    .ok()
                    .map(|image| image.into_rgba8());
            }
        }
        let (Some(before), Some(after)) =
            (&self.decoded[expression - 1], &self.decoded[expression])
        else {
            return original(expression);
        };
        let phase = step as f32 / FADE_FRAMES as f32;
        let weight = (phase * phase * (3. - 2. * phase) * 100.).round() as u32;
        let Some(png) = fade_png(before, after, weight, 100) else {
            return original(expression);
        };
        let png: Arc<[u8]> = png.into();
        self.blend = Some((id, Arc::clone(&png)));
        (id, Graphic::Shared(png))
    }
}

fn fade_png(before: &RgbaImage, after: &RgbaImage, weight: u32, scale: u32) -> Option<Vec<u8>> {
    if before.dimensions() != after.dimensions() {
        return None;
    }
    let (width, height) = before.dimensions();
    let mut pixels = Vec::with_capacity(before.as_raw().len());
    for (from, to) in before.pixels().zip(after.pixels()) {
        let left_alpha = u32::from(from[3]) * (scale - weight);
        let right_alpha = u32::from(to[3]) * weight;
        let alpha = left_alpha + right_alpha;
        for channel in 0..3 {
            let premultiplied =
                u32::from(from[channel]) * left_alpha + u32::from(to[channel]) * right_alpha;
            pixels.push(premultiplied.checked_div(alpha).unwrap_or(0) as u8);
        }
        pixels.push((alpha / scale) as u8);
    }
    let mut png = Vec::new();
    PngEncoder::new_with_quality(&mut png, CompressionType::Fast, FilterType::Adaptive)
        .write_image(&pixels, width, height, image::ExtendedColorType::Rgba8)
        .ok()?;
    Some(png)
}

fn compact_portrait(full: &str, braille: bool) -> Vec<String> {
    const DOTS: [[u32; 2]; 4] = [[1, 8], [2, 16], [4, 32], [64, 128]];
    let source: Vec<Vec<char>> = full.lines().map(|row| row.chars().collect()).collect();
    let sample_x = |x| (x * usize::from(PORTRAIT_COLS)) / usize::from(SMALL_COLS);
    let sample_y = |y| (y * usize::from(PORTRAIT_ROWS)) / usize::from(SMALL_ROWS);
    (0..usize::from(SMALL_ROWS))
        .map(|y| {
            (0..usize::from(SMALL_COLS))
                .map(|x| {
                    if !braille {
                        return source[sample_y(y)][sample_x(x)];
                    }
                    let mut cell = 0x2800;
                    for (dy, row) in DOTS.iter().enumerate() {
                        for (dx, dot) in row.iter().enumerate() {
                            let sx = sample_x(x * 2 + dx);
                            let sy = sample_y(y * 4 + dy);
                            let source_cell = source[sy / 4][sx / 2] as u32 - 0x2800;
                            if source_cell & DOTS[sy % 4][sx % 2] != 0 {
                                cell |= dot;
                            }
                        }
                    }
                    char::from_u32(cell).unwrap()
                })
                .collect()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use unicode_width::UnicodeWidthStr;

    #[test]
    fn all_expressions_share_the_same_canvases() {
        for portrait in EXPRESSIONS {
            let width = u32::from_be_bytes(portrait.png[16..20].try_into().unwrap());
            let height = u32::from_be_bytes(portrait.png[20..24].try_into().unwrap());
            assert_eq!((width, height), (384, 240));
            for art in [portrait.ascii, portrait.braille] {
                assert_eq!(art.lines().count(), usize::from(PORTRAIT_ROWS));
                assert!(
                    art.lines()
                        .all(|line| line.width() == usize::from(PORTRAIT_COLS))
                );
            }
        }
    }

    #[test]
    fn compact_portraits_have_fixed_cell_dimensions() {
        for portrait in EXPRESSIONS {
            for (art, braille) in [(portrait.ascii, false), (portrait.braille, true)] {
                let rows = compact_portrait(art, braille);
                assert_eq!(rows.len(), usize::from(SMALL_ROWS));
                assert!(
                    rows.iter()
                        .all(|row| row.width() == usize::from(SMALL_COLS))
                );
            }
        }
    }

    #[test]
    fn older_settings_and_the_graphic_alias_keep_the_startup_visible() {
        let config = crate::config::Config::parse(
            "[startup]\nmascot = 'graphic'\n[launcher]\nmascot = 'legacy'\n[companion]\nlauncher = true\n"
        ).unwrap();
        assert!(config.startup.mascot == Mascot::Png);
        assert_eq!(config.startup.minimum_ms, 3000);
        assert!(Startup::new(config.startup, Protocol::Kitty, false).active());
    }

    #[test]
    fn fast_discovery_still_presents_every_stage_in_order() {
        let mut startup = Startup::new(Options::default(), Protocol::Kitty, false);
        let now = startup.began;
        assert!(!startup.advance(&State::Disconnected, now + Duration::from_secs(10)));
        startup.mark_presented(now);
        let ready = State::Disconnected;
        for (time, stage) in [
            (700, Stage::SettingUp),
            (1400, Stage::Connecting),
            (2300, Stage::Ready),
        ] {
            assert!(!startup.advance(&ready, now + Duration::from_millis(time - 1)));
            assert!(startup.advance(&ready, now + Duration::from_millis(time)));
            assert_eq!(startup.stage, stage);
            startup.mark_presented(now + Duration::from_millis(time));
        }
        assert!(startup.advance(&ready, now + Duration::from_millis(3000)));
        assert!(!startup.active());
    }

    #[test]
    fn slow_initialization_and_failure_are_gated_by_real_state() {
        let mut startup = Startup::new(Options::default(), Protocol::Kitty, false);
        let began = startup.began;
        startup.mark_presented(began);
        let now = began + Duration::from_secs(12);
        assert!(startup.deadline(&State::Loading, now).is_none());
        assert!(!startup.advance(&State::Loading, now));
        assert!(startup.advance(&State::SettingUp, now));
        startup.mark_presented(now);
        assert!(!startup.advance(&State::SettingUp, now + Duration::from_secs(8)));
        assert!(startup.advance(&State::Discovering, now + Duration::from_secs(9)));
        startup.mark_presented(now + Duration::from_secs(9));
        assert!(!startup.advance(&State::Discovering, now + Duration::from_secs(20)));
        assert!(startup.advance(&State::Error, now + Duration::from_secs(21)));
        assert_eq!(startup.stage, Stage::Failed);
        startup.finish();
        assert!(startup.deadline(&State::Disconnected, now).is_none());
    }

    #[test]
    fn kitty_transitions_blend_into_one_canvas_and_release_it() {
        let mut startup = Startup::new(Options::default(), Protocol::Kitty, false);
        startup.stage = Stage::SettingUp;
        let (first, _) = startup.graphic(1, 0);
        let (blend, bytes) = startup.graphic(1, 1);
        let (last, _) = startup.graphic(1, FADE_FRAMES);
        assert_ne!(first, blend);
        assert_ne!(last, blend);
        assert_eq!(
            image::load_from_memory(bytes.as_ref())
                .unwrap()
                .into_rgba8()
                .dimensions(),
            (384, 240)
        );
        startup.finish();
        assert!(startup.blend.is_none());
        assert!(startup.decoded.iter().all(Option::is_none));
    }

    #[test]
    fn kitty_keeps_one_placement_across_all_four_expressions() {
        use ratatui::{Terminal, backend::TestBackend};

        let mut startup = Startup::new(Options::default(), Protocol::Kitty, false);
        let mut terminal = Terminal::new(TestBackend::new(96, 27)).unwrap();
        let mut region = None;
        for (expression, stage) in [
            Stage::Loading,
            Stage::SettingUp,
            Stage::Connecting,
            Stage::Ready,
        ]
        .into_iter()
        .enumerate()
        {
            startup.stage = stage;
            startup.presented = true;
            startup.began = Instant::now() - FRAME * FADE_FRAMES as u32;
            terminal
                .draw(|frame| {
                    let result = startup.draw(
                        frame,
                        crate::theme::default_theme(),
                        &State::Disconnected,
                        Instant::now(),
                        2.0,
                    );
                    let (image, _) = result.image.unwrap();
                    assert_eq!(image, u64::MAX - expression as u64 - 1);
                    assert_eq!(*region.get_or_insert(result.area), result.area);
                })
                .unwrap();
        }
    }
}

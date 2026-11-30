use std::{io::Write, process::Stdio, time::Duration};

use anyhow::{Context, Result, ensure};
use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Style},
};
use serde::{Deserialize, Serialize};
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    sync::watch,
    task::JoinHandle,
    time::timeout,
};

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    #[serde(alias = "waveform")]
    Bars,
    Spectrum,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Backend {
    #[default]
    Auto,
    Pipewire,
    Pulse,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Position {
    #[default]
    Below,
    Above,
    Side,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Scale {
    #[default]
    Linear,
    Perceptual,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Design {
    #[default]
    Standard,
    Mirrored,
    Centered,
    Braille,
    Unicode,
    Minimal,
    Dots,
    Horizontal,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct Options {
    pub in_player: bool,
    pub style: Mode,
    pub design: Design,
    pub backend: Backend,
    pub pulse_source: String,
    pub bars: u16,
    pub height: u16,
    pub position: Position,
    pub scale: Scale,
    pub fps: u8,
    pub sensitivity: u16,
    pub smoothing: u8,
    pub color: Option<String>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            in_player: false,
            style: Mode::Bars,
            design: Design::Standard,
            backend: Backend::Auto,
            pulse_source: String::new(),
            bars: 32,
            height: 12,
            position: Position::Below,
            scale: Scale::Perceptual,
            fps: 24,
            sensitivity: 100,
            smoothing: 35,
            color: None,
        }
    }
}

impl Options {
    fn pulse_source(&self) -> &str {
        if self.pulse_source.is_empty() {
            "@DEFAULT_MONITOR@"
        } else {
            &self.pulse_source
        }
    }

    pub fn chart_label(&self) -> &'static str {
        match self.style {
            Mode::Bars => match self.design {
                Design::Braille => "Braille spectrum",
                Design::Mirrored => "Mirrored bars",
                Design::Centered => "Centered spectrum",
                Design::Unicode => "Unicode spectrum",
                Design::Minimal => "Minimal pulse",
                Design::Dots => "Dots",
                Design::Horizontal => "Horizontal spectrum",
                Design::Standard => "Frequency bars",
            },
            Mode::Spectrum => "Spectrum",
        }
    }

    pub fn validate(&self) -> Result<()> {
        ensure!(
            (8..=128).contains(&self.bars),
            "Visualizer bars must be between 8 and 128"
        );
        ensure!(
            (2..=24).contains(&self.height),
            "Visualizer height must be between 2 and 24"
        );
        ensure!(
            (5..=60).contains(&self.fps),
            "Visualizer refresh must be between 5 and 60 FPS"
        );
        ensure!(
            (25..=300).contains(&self.sensitivity) && self.smoothing <= 90,
            "Audio sensitivity must be 25–300 and smoothing 0–90"
        );
        if let Some(color) = &self.color {
            crate::theme::parse_hex(color)?;
        }
        Ok(())
    }
}

#[derive(Clone, Default)]
pub enum Feed {
    #[default]
    Idle,
    Starting,
    Samples(Vec<f32>),
    Failed(String),
}

pub struct Visualizer {
    options: Option<Options>,
    task: Option<JoinHandle<()>>,
    pub frames: watch::Receiver<Feed>,
}

impl Visualizer {
    pub fn new() -> Self {
        let (_, frames) = watch::channel(Feed::Idle);
        Self {
            options: None,
            task: None,
            frames,
        }
    }

    pub fn select(&mut self, options: Option<&Options>) {
        let same_source = |left: &Options, right: &Options| {
            left.backend == right.backend
                && left.pulse_source == right.pulse_source
                && left.bars == right.bars
                && left.fps == right.fps
                && left.smoothing == right.smoothing
                && left.sensitivity == right.sensitivity
        };
        if self
            .options
            .as_ref()
            .zip(options)
            .is_some_and(|(left, right)| same_source(left, right))
            || self.options.is_none() && options.is_none()
        {
            return;
        }
        if let Some(task) = self.task.take() {
            task.abort();
        }
        self.options = options.cloned();
        let (frames, receiver) = watch::channel(if options.is_some() {
            Feed::Starting
        } else {
            Feed::Idle
        });
        self.frames = receiver;
        if let Some(options) = self.options.clone() {
            self.task = Some(tokio::spawn(async move {
                if let Err(error) = spectrum(&options, &frames).await {
                    frames.send_replace(Feed::Failed(error.to_string()));
                }
            }));
        }
    }

    pub async fn changed(&mut self) {
        if self.frames.changed().await.is_err() {
            std::future::pending().await
        }
    }
}

impl Drop for Visualizer {
    fn drop(&mut self) {
        if let Some(task) = self.task.take() {
            task.abort();
        }
    }
}

pub fn executable(name: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|paths| {
        std::env::split_paths(&paths).any(|dir| {
            std::fs::metadata(dir.join(name)).is_ok_and(|meta| {
                use std::os::unix::fs::PermissionsExt;
                meta.is_file() && meta.permissions().mode() & 0o111 != 0
            })
        })
    })
}

async fn spectrum(options: &Options, frames: &watch::Sender<Feed>) -> Result<()> {
    ensure!(
        executable("cava"),
        "CAVA unavailable · install it to view frequency data."
    );
    let methods: &[&str] = match options.backend {
        Backend::Auto => &["pipewire", "pulse"],
        Backend::Pipewire => &["pipewire"],
        Backend::Pulse => &["pulse"],
    };
    for &method in methods {
        if let Err(error) = cava(method, options, frames).await {
            tracing::debug!(%error, method, "Audio input unavailable");
        }
    }
    anyhow::bail!("Audio stream unavailable · check the output and selected backend.")
}

fn filter_input(samples: &mut [f32], previous: &[f32], options: &Options, elapsed: Duration) {
    let frames = elapsed.as_secs_f32() * 24.;
    let gain = f32::from(options.sensitivity) / 100.;
    let retain = (f32::from(options.smoothing) / 100.).powf(frames);
    for (index, value) in samples.iter_mut().enumerate() {
        let scaled = (*value * gain).clamp(-1., 1.);
        *value = previous.get(index).map_or(scaled, |&old| {
            let weight = if scaled < old && scaled >= 0. {
                retain.sqrt()
            } else {
                retain
            };
            old * weight + scaled * (1. - weight)
        });
    }
}

async fn cava(method: &'static str, options: &Options, frames: &watch::Sender<Feed>) -> Result<()> {
    let source = if method == "pulse" {
        options.pulse_source()
    } else {
        "auto"
    };
    let mut config = tempfile::NamedTempFile::new()?;
    write!(
        config,
        "[general]\nbars = {}\nframerate = {}\n[input]\nmethod = {method}\nsource = {source}\n[output]\nmethod = raw\nraw_target = /dev/stdout\nchannels = mono\ndata_format = ascii\nascii_max_range = 1000\nbar_delimiter = 59\nframe_delimiter = 10\n",
        options.bars, options.fps
    )?;
    let mut child = crate::music::helper_command("cava")
        .arg("-p")
        .arg(config.path())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()?;
    let mut envelope = Vec::new();
    let mut last_frame = tokio::time::Instant::now();
    let mut last = Vec::new();
    let mut lines = BufReader::new(child.stdout.take().context("missing CAVA output")?).lines();
    while let Some(line) = timeout(Duration::from_secs(3), lines.next_line()).await?? {
        if let Some(mut samples) = parse_frame(&line, options.bars) {
            let now = tokio::time::Instant::now();
            filter_input(&mut samples, &envelope, options, now - last_frame);
            last_frame = now;
            envelope.clone_from(&samples);
            for sample in &mut samples {
                *sample = (*sample * 1000.).round() / 1000.;
            }
            if samples != last {
                last.clone_from(&samples);
                frames.send_replace(Feed::Samples(samples));
            }
        }
    }
    Ok(())
}

fn parse_frame(line: &str, count: u16) -> Option<Vec<f32>> {
    let values: Vec<_> = line
        .trim()
        .trim_end_matches(';')
        .split(';')
        .take(usize::from(count) + 1)
        .map(|part| {
            part.parse::<u16>()
                .ok()
                .map(|value| f32::from(value.min(1000)) / 1000.)
        })
        .collect::<Option<_>>()?;
    (values.len() == usize::from(count)).then_some(values)
}

pub fn player_area(area: Rect, height: u16, position: Position) -> (Rect, Rect) {
    if area.width < 18 || area.height < 9 {
        return (area, Rect::default());
    }
    let height = height.min(area.height / 3);
    if position == Position::Side && area.width >= 96 {
        let width = area.width / 3;
        return (
            Rect {
                width: area.width - width - 3,
                ..area
            },
            Rect::new(
                area.right() - width,
                area.y + (area.height - height) / 2,
                width,
                height,
            ),
        );
    }
    let above = position == Position::Above;
    (
        Rect {
            y: area.y + if above { height + 1 } else { 0 },
            height: area.height - height - 1,
            ..area
        },
        Rect {
            y: if above {
                area.y
            } else {
                area.bottom() - height
            },
            height,
            ..area
        },
    )
}

pub fn dock(area: Rect, panel: Rect, space: Rect, position: Position) -> Rect {
    if space.is_empty() || panel.is_empty() || space.x > panel.right() {
        return space;
    }
    let y = if position == Position::Above {
        panel.y.saturating_sub(space.height + 1).max(area.y)
    } else {
        (panel.bottom() + 1).min(area.bottom() - space.height)
    };
    Rect::new(panel.x, y, panel.width, space.height)
}

pub fn draw(frame: &mut Frame<'_>, area: Rect, feed: &Feed, options: &Options, accent: Color) {
    if area.is_empty() {
        return;
    }
    let style = Style::default().fg(options
        .color
        .as_deref()
        .and_then(|c| crate::theme::parse_hex(c).ok())
        .unwrap_or(accent));
    let Feed::Samples(bins) = feed else {
        let message = match feed {
            Feed::Failed(error) => error,
            Feed::Starting => "Connecting to audio output…",
            _ => "Audio capture is idle",
        };
        crate::ui::text(frame, Rect { height: 1, ..area }, message, style, true);
        return;
    };
    if bins.iter().all(|&level| level <= 0.001) {
        let label = Rect::new(area.x, area.y + area.height / 2, area.width, 1);
        crate::ui::text(frame, label, "Waiting for audio", style, true);
        return;
    }
    if options.design == Design::Horizontal {
        for row in 0..area.height {
            let from = usize::from(row) * bins.len() / usize::from(area.height);
            let to = ((usize::from(row) + 1) * bins.len() / usize::from(area.height)).max(from + 1);
            let level = bins[from..to.min(bins.len())]
                .iter()
                .copied()
                .fold(0.0, f32::max);
            let width = ((level.sqrt() * f32::from(area.width)).round() as u16).min(area.width);
            crate::ui::text(
                frame,
                Rect::new(area.x, area.y + row, area.width, 1),
                &"━".repeat(usize::from(width)),
                style,
                false,
            );
        }
        return;
    }
    let legend = u16::from(area.height >= 4 && area.width >= 36 && bins.len() >= 8);
    let standard_bars = options.design == Design::Standard && options.style == Mode::Bars;
    if legend > 0 {
        let mut footer = Rect::new(area.x, area.bottom() - 1, area.width, 1);
        if standard_bars {
            let (inset, width, _, _) = bar_geometry(usize::from(area.width), bins.len());
            footer.x += inset as u16;
            footer.width = width as u16;
        }
        let positions = [
            ("LOW", 0),
            ("MID", (footer.width - 3) / 2),
            ("HIGH", footer.width - 4),
        ];
        for (label, x) in positions {
            crate::ui::text(
                frame,
                Rect {
                    x: footer.x + x,
                    width: label.len() as u16,
                    ..footer
                },
                label,
                style.dim(),
                false,
            );
        }
    }
    let plot = Rect {
        height: area.height - legend,
        ..area
    };
    if standard_bars {
        draw_frequency_bars(frame, plot, bins, options.scale, style);
        return;
    }
    let height = usize::from(plot.height);
    let width = usize::from(area.width);
    let width = width.min(bins.len() * 3);
    if options.design == Design::Braille {
        braille(frame, plot, bins, style);
        return;
    }
    let x = area.x + (area.width - width as u16) / 2;
    for y in 0..height {
        let line: String = (0..width)
            .map(|column| {
                let coordinate = if width > 1 {
                    column as f32 * (bins.len() - 1) as f32 / (width - 1) as f32
                } else {
                    0.
                };
                let index = coordinate as usize;
                let fraction = coordinate.fract();
                let sample = bins[index] * (1. - fraction)
                    + bins[(index + 1).min(bins.len() - 1)] * fraction;
                let value = match (options.scale, options.style) {
                    (Scale::Perceptual, Mode::Bars | Mode::Spectrum) => sample.sqrt(),
                    _ => sample,
                };
                let center = (height - 1) as f32 / 2.;
                let distance = (y as f32 - center).abs();
                match options.design {
                    Design::Mirrored => {
                        return if value > 0. && distance <= center * value + 0.5 {
                            '▉'
                        } else {
                            ' '
                        };
                    }
                    Design::Centered => {
                        return if (distance - center * value).abs() < 0.55 {
                            '•'
                        } else {
                            ' '
                        };
                    }
                    Design::Dots => {
                        let lit = ((height - y) as f32 / height as f32) <= value;
                        return if lit && column % 2 == 0 { '•' } else { ' ' };
                    }
                    Design::Unicode => {
                        return if y == height - 1 - ((height - 1) as f32 * value).round() as usize {
                            '◆'
                        } else {
                            ' '
                        };
                    }
                    Design::Minimal => {
                        return if y == height / 2 {
                            [' ', '▂', '▄', '▆', '█'][(value * 4.).round().clamp(0., 4.) as usize]
                        } else {
                            ' '
                        };
                    }
                    _ => {}
                }
                match options.style {
                    Mode::Bars => {
                        let eighths = (value * height as f32 * 8.).round() as usize;
                        const SYMBOLS: [char; 9] = [' ', '▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
                        SYMBOLS[eighths.saturating_sub((height - y - 1) * 8).min(8)]
                    }
                    Mode::Spectrum
                        if y == height - 1 - ((height - 1) as f32 * value).round() as usize =>
                    {
                        '•'
                    }
                    _ => ' ',
                }
            })
            .collect();
        crate::ui::text(
            frame,
            Rect::new(x, area.y + y as u16, width as u16, 1),
            &line,
            style,
            false,
        );
    }
}

fn bar_geometry(columns: usize, bins: usize) -> (usize, usize, usize, usize) {
    let count = bins.min(columns.div_ceil(2));
    let thickness = ((columns + 1) / count).saturating_sub(1).clamp(1, 4);
    let width = count * (thickness + 1) - 1;
    ((columns - width) / 2, width, count, thickness)
}

fn draw_frequency_bars(
    frame: &mut Frame<'_>,
    area: Rect,
    bins: &[f32],
    scale: Scale,
    style: Style,
) {
    const LEVELS: [&str; 9] = [" ", "▁", "▂", "▃", "▄", "▅", "▆", "▇", "█"];
    if area.is_empty() || bins.is_empty() {
        return;
    }
    let (inset, _, count, thickness) = bar_geometry(usize::from(area.width), bins.len());
    let step = thickness + 1;
    let height = usize::from(area.height);
    let buffer = frame.buffer_mut();
    for band in 0..count {
        let range = band * bins.len() / count..(band + 1) * bins.len() / count;
        let peak = bins[range].iter().copied().fold(0., f32::max).clamp(0., 1.);
        let level = match scale {
            Scale::Linear => peak,
            Scale::Perceptual => peak.sqrt(),
        };
        let units = (level * height as f32 * 8.).round() as usize;
        for from_bottom in 0..units.div_ceil(8) {
            let y = height - 1 - from_bottom;
            let index = (units - from_bottom * 8).min(8);
            for dx in 0..thickness {
                let x = area.x + (inset + band * step + dx) as u16;
                buffer[(x, area.y + y as u16)]
                    .set_symbol(LEVELS[index])
                    .set_style(style);
            }
        }
    }
}

fn braille(frame: &mut Frame<'_>, area: Rect, bins: &[f32], style: Style) {
    let width = usize::from(area.width).min(bins.len().div_ceil(2));
    let rows = usize::from(area.height);
    if width == 0 || rows == 0 {
        return;
    }
    let mut cells = vec![0u8; width * rows];
    let dots = [[1, 2, 4, 64], [8, 16, 32, 128]];
    for i in 0..width * 2 {
        let sample = bins[i * bins.len() / (width * 2)].clamp(0., 1.);
        if sample <= 0. {
            continue;
        }
        let y = ((1. - sample.sqrt()) * (rows * 4 - 1) as f32).round() as usize;
        cells[y / 4 * width + i / 2] |= dots[i % 2][y % 4];
    }
    let x = area.x + (area.width - width as u16) / 2;
    for (y, bits) in cells.chunks_exact(width).enumerate() {
        let line: String = bits
            .iter()
            .map(|mask| char::from_u32(0x2800 + u32::from(*mask)).unwrap_or(' '))
            .collect();
        crate::ui::text(
            frame,
            Rect::new(x, area.y + y as u16, width as u16, 1),
            &line,
            style,
            false,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_actual_cava_frames() {
        assert_eq!(parse_frame("100;500;1000;\n", 3), Some(vec![0.1, 0.5, 1.]));
        assert!(parse_frame("diagnostic;0", 2).is_none());
        assert!(parse_frame("0;0;0;", 2).is_none());
    }
}

#[cfg(test)]
mod filter_tests {
    use super::*;

    #[test]
    fn smoothed_levels_fall_to_silence() {
        let options = Options {
            smoothing: 90,
            ..Options::default()
        };
        let mut old = [0.002];
        for _ in 0..85 {
            let mut sample = [0.0];
            filter_input(
                &mut sample,
                &old,
                &options,
                Duration::from_secs_f32(1. / 24.),
            );
            assert!(sample[0] < old[0]);
            old = sample;
        }
        assert!((old[0] * 1000.).round() == 0.);
    }

    #[test]
    fn attack_and_decay_agree_at_different_update_rates() {
        let options = Options::default();
        for target in [0., 1.] {
            let last = [0.5];
            let mut combined = [target];
            filter_input(&mut combined, &last, &options, Duration::from_millis(100));
            let mut first = [target];
            filter_input(&mut first, &last, &options, Duration::from_millis(40));
            let mut second = [target];
            filter_input(&mut second, &first, &options, Duration::from_millis(60));
            assert!((combined[0] - second[0]).abs() < 0.000_001);
        }
    }

    #[test]
    fn input_gain_and_smoothing_use_the_actual_samples() {
        let options = Options {
            sensitivity: 200,
            smoothing: 50,
            ..Options::default()
        };
        let mut frame = [0.25, -1.0, 0.75];
        filter_input(
            &mut frame,
            &[0.0, 0.0, 0.25],
            &options,
            Duration::from_secs_f32(1. / 24.),
        );
        for (actual, expected) in frame.into_iter().zip([0.25, -0.5, 0.625]) {
            assert!((actual - expected).abs() < 0.000_001);
        }
    }
}

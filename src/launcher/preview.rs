use ratatui::{
    Frame,
    layout::{Margin, Rect},
    style::Style,
    widgets::Paragraph,
};
use std::time::Instant;

use crate::{
    artwork::{Artwork, Protocol, Status},
    cli::View,
    config::Config,
    player::State,
    theme::{Theme, palette::Palette},
    ui,
};

pub struct Preview<'a> {
    pub state: &'a State,
    pub artwork: &'a Artwork,
    pub graphics: Protocol,
    pub cell_aspect: f32,
    pub now: Instant,
    pub active_theme: &'a str,
    pub audio: &'a crate::visualizer::Feed,
    pub lyric: [Option<&'a str>; 3],
}

#[derive(Clone, Copy)]
pub enum PlayerContent {
    Gallery,
    Layout,
    Live,
}

#[derive(Default)]
pub struct Placement<'a> {
    pub area: Rect,
    pub image: Option<(u64, Graphic<'a>)>,
    pub hits: Vec<(Rect, crate::input::Action)>,
}

pub enum Graphic<'a> {
    Borrowed(&'a [u8]),
    Shared(std::sync::Arc<[u8]>),
}

impl AsRef<[u8]> for Graphic<'_> {
    fn as_ref(&self) -> &[u8] {
        match self {
            Self::Borrowed(bytes) => bytes,
            Self::Shared(bytes) => bytes,
        }
    }
}

impl<'a> Preview<'a> {
    pub fn palette(&self, _sample: bool) -> Option<Palette> {
        self.artwork.palette()
    }

    pub fn now_playing(
        &self,
        frame: &mut Frame<'_>,
        area: Rect,
        config: &Config,
        colors: Theme,
    ) -> Placement<'a> {
        if area.height < 3 || area.width < 12 {
            return Placement::default();
        }
        let style = Style::default();
        ui::panel(frame, area, false, config.appearance.border_style, colors);
        let body = area.inner(Margin::new(
            u16::from(area.width >= 32) * 2,
            u16::from(area.height >= 8),
        ));
        let line = |y| ui::branding::line_at(body, y);
        let Some(player) = self.state.snapshot() else {
            ui::chrome::heading(frame, line(0), "NOW PLAYING", colors);
            let message = if self.state.loading() {
                "Looking for players…"
            } else {
                "No active player"
            };
            ui::text(
                frame,
                line(2),
                message,
                style.fg(colors.title).bold(),
                false,
            );
            ui::text(
                frame,
                line(3),
                "Connect Spotify or choose another media player.",
                style.fg(colors.artist),
                false,
            );
            return Placement::default();
        };
        let status = match player.playback {
            crate::player::Playback::Playing => "PLAYING",
            crate::player::Playback::Paused => "PAUSED",
            crate::player::Playback::Stopped => "STOPPED",
            crate::player::Playback::Unknown => "CONNECTED",
        };
        let cover = if body.width >= 36 && body.height >= 7 && config.artwork.enabled {
            Rect::new(
                body.x,
                body.y + 2,
                26.min(body.width * 2 / 5),
                body.height - 3,
            )
        } else {
            Rect::default()
        };
        let shift = if cover.is_empty() { 0 } else { cover.width + 2 };
        let text = Rect::new(body.x + shift, body.y, body.width - shift, body.height);
        let row = |y| ui::branding::line_at(text, y);
        ui::chrome::heading(frame, line(0), "NOW PLAYING", colors);
        if body.width >= 26 {
            let ink = match player.playback {
                crate::player::Playback::Playing => ui::feedback::Kind::Success.ink(colors),
                crate::player::Playback::Paused => ui::feedback::Kind::Warning.ink(colors),
                _ => colors.artist,
            };
            ui::text(
                frame,
                Rect::new(
                    body.right() - status.len() as u16,
                    body.y,
                    status.len() as u16,
                    1,
                ),
                status,
                style.fg(ink).bold(),
                false,
            );
        }
        if body.height >= 7 {
            ui::chrome::rule(frame, line(1), colors);
        }
        let title = if player.track.title.is_empty() {
            "No track selected"
        } else {
            &player.track.title
        };
        let start = if body.height >= 7 { 2 } else { 1 };
        for (offset, value, ink) in [
            (0, title, style.fg(colors.title).bold()),
            (1, player.track.artist.as_str(), style.fg(colors.artist)),
            (2, player.track.album.as_str(), style.fg(colors.album)),
        ] {
            if start + offset + 1 < body.height {
                ui::text(frame, row(start + offset), value, ink, false);
            }
        }
        let progress = Rect {
            width: text.width.min(42),
            ..row(body.height - 1)
        };
        if !player.track.title.is_empty() {
            let bar = ui::progress::line(
                player.position(self.now),
                player.track.duration_us,
                progress.width,
                style.fg(colors.progress),
                style.fg(colors.progress_empty),
                style.fg(colors.artist),
                &config.progress,
            );
            frame.render_widget(Paragraph::new(bar), progress);
        }
        let area = self.cover_area(cover);
        let image = self
            .place_cover(frame, area, colors)
            .map(|(id, bytes)| (id, Graphic::Borrowed(bytes)));
        Placement {
            area,
            image,
            ..Placement::default()
        }
    }

    fn cover_area(&self, area: Rect) -> Rect {
        self.artwork.aspect_ratio().map_or(area, |ratio| {
            ui::branding::fitted(area, ratio * self.cell_aspect)
        })
    }

    fn place_cover(
        &self,
        frame: &mut Frame<'_>,
        area: Rect,
        colors: Theme,
    ) -> Option<(u64, &'a [u8])> {
        if area.is_empty() {
            return None;
        }
        let image = self.artwork.image();
        if self.artwork.status() != Status::Ready {
            ui::cover_placeholder(frame, area, self.artwork.status(), colors);
        } else if self.graphics == Protocol::Blocks
            && let Some(blocks) = self.artwork.blocks()
        {
            crate::artwork::draw_blocks(frame, area, blocks);
        } else if self.graphics == Protocol::Iterm2 && image.is_some() {
            crate::artwork::reserve_inline_image(frame, area);
        }
        image
    }

    pub fn draw(
        &self,
        frame: &mut Frame<'_>,
        area: Rect,
        config: &Config,
        view: View,
        colors: Theme,
        content: PlayerContent,
    ) -> Placement<'a> {
        let state = self.state;
        let mut appearance = config.views.get(view).appearance(&config.appearance, view);
        let opts = config.views.get(view);
        if matches!(content, PlayerContent::Live | PlayerContent::Layout)
            && opts.components.is_some()
        {
            appearance.show_shortcuts = opts.component(crate::config::Component::Controls, false);
        }
        if matches!(content, PlayerContent::Gallery)
            || (matches!(content, PlayerContent::Layout) && opts.components.is_none())
        {
            appearance.show_shortcuts = false;
        }
        let content = ui::Content {
            appearance: &appearance,
            progress: &config.progress,
            keys: &config.keybindings,
            view,
            state,
            theme: colors,
            now: self.now,
            explicit: opts.components.is_some(),
            lyric: if self.lyric[1].is_some() {
                self.lyric
            } else if opts.component(
                crate::config::Component::Lyrics,
                view == View::Mini
                    && config.general.mini_layout == crate::layout::MiniLayout::Lyrics,
            ) {
                [None, Some("Waiting for synced lyrics"), None]
            } else {
                [None; 3]
            },
        };
        let show_cover = config.artwork.enabled && state.snapshot().is_some();
        let audio_options = &config.visualizer;
        let chart = opts.component(
            crate::config::Component::Visualizer,
            !matches!(view, View::Zen | View::CompactBar)
                && (view == View::Spectrum || audio_options.in_player),
        );
        let dock = config
            .views
            .get(view)
            .chart_position
            .unwrap_or(audio_options.position);
        let (player_area, band) = if chart {
            crate::visualizer::player_area(area, audio_options.height, dock)
        } else {
            (area, Rect::default())
        };
        let (cover, panel, hits) = ui::player(
            frame,
            player_area,
            config,
            &content,
            self.cell_aspect,
            show_cover,
        );
        if !band.is_empty() {
            let mut band = crate::visualizer::dock(area, panel, band, dock);
            if view == View::Spectrum && band.height >= 3 {
                ui::chrome::rule(frame, Rect { height: 1, ..band }, colors);
                band.y += 1;
                band.height -= 1;
            }
            crate::visualizer::draw(frame, band, self.audio, audio_options, colors.visualizer);
        }
        let area = self.cover_area(cover);
        let image = self
            .place_cover(frame, area, colors)
            .map(|(id, bytes)| (id, Graphic::Borrowed(bytes)));
        Placement { area, image, hits }
    }
}

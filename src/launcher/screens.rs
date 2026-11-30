use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Style},
    widgets::Block,
};

use crate::{
    cli::View,
    config::Config,
    theme::Theme,
    ui::{self, branding, chrome},
};

use super::{
    Editing, HOME, Launcher, Page, PlayerContent, Preview, ToolView, key_group, navigation,
    preview::Placement, settings,
};

impl Launcher {
    pub fn overlay(
        &self,
        frame: &mut Frame<'_>,
        config: &Config,
        colors: Theme,
        notice: Option<&str>,
        timer: Option<std::time::Duration>,
        now: std::time::Instant,
    ) -> Rect {
        let screen = frame.area();
        if screen.is_empty() {
            return Rect::default();
        }
        let border = config.appearance.border_style;
        if self.context_help {
            let hints = self.context_hints(config);
            let height = (hints.len() as u16 + 5).min(20);
            let (window, body) = chrome::dialog(
                frame,
                screen,
                61,
                height,
                "Keyboard shortcuts",
                border,
                colors,
            );
            let count = usize::from(body.height.saturating_sub(3));
            let start = self.help_scroll.min(hints.len().saturating_sub(count));
            let mut prior = "";
            for (offset, (group, key, label)) in hints.iter().skip(start).take(count).enumerate() {
                let category = if *group == prior { "" } else { *group };
                prior = group;
                chrome::columns(
                    frame,
                    row(body, offset as u16 + 1),
                    category,
                    label,
                    key,
                    false,
                    colors,
                );
            }
            chrome::dialog_keys(frame, body, &[("Esc", "Close"), ("↑↓", "Scroll")], colors);
            return window;
        }
        if let Some(Editing::Palette(query)) = &self.editing {
            return self.palette(frame, config, colors, query, now);
        }
        if self.editing.is_none()
            && !config.startup.motion_reduced()
            && let Some((query, start)) = &self.closing_palette
            && now.saturating_duration_since(*start).as_millis() < 85
        {
            let phase = (now.saturating_duration_since(*start).as_secs_f32() / 0.085).clamp(0., 1.);
            return self.palette(
                frame,
                config,
                colors.interpolate(
                    Theme {
                        accent: colors.surface,
                        title: colors.surface,
                        artist: colors.surface,
                        border: colors.surface,
                        heading: colors.surface,
                        ..colors
                    },
                    phase,
                ),
                query,
                now,
            );
        }
        if let Some(Editing::HistoryPeriod(choice)) = self.editing {
            let remote = self.tool_tab == 6;
            let labels: Vec<_> = if remote {
                crate::music::lastfm::ChartPeriod::PERIODS
                    .iter()
                    .map(|(period, _, _)| period.label())
                    .collect()
            } else {
                crate::history::Period::ALL
                    .iter()
                    .map(|period| period.label())
                    .collect()
            };
            let mut dialog_theme = colors;
            if !config.startup.motion_reduced()
                && let Some(start) = self.period_opened_at
            {
                let phase = (now.saturating_duration_since(start).as_secs_f32() / 0.12).min(1.);
                dialog_theme.border =
                    crate::theme::blend_color(colors.surface, colors.border, phase);
            }
            let (window, body) = chrome::dialog(
                frame,
                screen,
                50,
                12,
                if remote {
                    "Last.fm period"
                } else {
                    "Local history period"
                },
                border,
                dialog_theme,
            );
            let results = below(body, if body.height >= 10 { 2 } else { 1 });
            let results = Rect {
                height: results.height.saturating_sub(1),
                ..results
            };
            items(frame, results, &labels, choice, true, colors);
            chrome::dialog_keys(
                frame,
                body,
                &[("↑↓", "Choose"), ("Enter", "Apply"), ("Esc", "Cancel")],
                colors,
            );
            return window;
        }
        let countdown = timer.map(|remaining| {
            let seconds = remaining.as_secs();
            format!(
                "Active · {}m {:02}s remaining · 0 cancels",
                seconds / 60,
                seconds % 60
            )
        });
        let mask = match &self.editing {
            Some(Editing::Secret(_, value)) => "•".repeat(value.len()),
            _ => String::new(),
        };
        let (title, field, detail, action) = match &self.editing {
            Some(Editing::Sleep(minutes)) => (
                "Sleep timer",
                Some((minutes.as_str(), "Minutes")),
                notice
                    .or(countdown.as_deref())
                    .unwrap_or("0 cancels · Set an automatic pause for this player"),
                "Set timer",
            ),
            Some(Editing::Studio(prompt))
                if matches!(prompt.kind, super::studio::InputKind::ReplaceTheme(_)) =>
            {
                (
                    "Replace the existing theme?",
                    None,
                    prompt.label(),
                    "Replace",
                )
            }
            Some(Editing::Studio(prompt)) => (
                prompt.label(),
                Some((prompt.text.as_str(), "Enter a value")),
                "",
                "Accept",
            ),
            Some(Editing::Secret(field, _)) => (
                field.label(),
                Some((mask.as_str(), "32 hexadecimal characters")),
                if self.draft.as_ref().is_some_and(|draft| {
                    draft.config.lastfm.storage == crate::music::lastfm::Storage::SecretService
                }) {
                    "Secret Service · desktop keyring"
                } else {
                    "Local file · mode 600 · unencrypted"
                },
                "Save credential",
            ),
            Some(Editing::ResetView(_)) => (
                "Restore this view’s defaults?",
                None,
                "Review the restored layout and press S to save it.",
                "Restore",
            ),
            Some(Editing::DisconnectLastFm) => (
                "Disconnect Last.fm?",
                None,
                "Delete the API credentials and session from this storage method.",
                "Disconnect",
            ),
            Some(Editing::Text(field, value)) => (
                field.label,
                Some((value.as_str(), "Enter a value")),
                field.description(),
                "Accept",
            ),
            Some(Editing::Key(_, append)) => (
                if *append {
                    "Add shortcut"
                } else {
                    "Replace shortcut"
                },
                None,
                "Press the key or key combination to assign.",
                "",
            ),
            Some(Editing::Discard) => (
                "Discard unsaved changes?",
                None,
                "Your edits to this draft will be lost.",
                "Discard",
            ),
            Some(Editing::ClearHistory) => (
                "Delete listening history?",
                None,
                "This removes all listening records on this device.",
                "Delete",
            ),
            Some(Editing::Reset(all)) => (
                if *all {
                    "Restore all defaults?"
                } else {
                    "Restore category defaults?"
                },
                None,
                "Defaults are staged in the draft until you save.",
                "Restore",
            ),
            _ => return Rect::default(),
        };
        let (window, body) = chrome::dialog(
            frame,
            screen,
            62,
            if field.is_some() { 8 } else { 7 },
            title,
            border,
            colors,
        );
        if let Some((value, placeholder)) = field {
            chrome::input(frame, row(body, 2), value, placeholder, colors);
        }
        let detail_row = if field.is_some() { 3 } else { 2 };
        let detail_region = row(body, detail_row);
        if let Some(message) = notice.filter(|_| field.is_some()) {
            chrome::notice(frame, detail_region, message, colors);
        } else {
            ui::text(
                frame,
                detail_region,
                detail,
                Style::default().fg(colors.artist),
                false,
            );
        }
        let keys = if action.is_empty() {
            vec![("Esc", "Cancel")]
        } else {
            vec![("Esc", "Cancel"), ("Enter", action)]
        };
        chrome::dialog_keys(frame, body, &keys, colors);
        window
    }

    fn context_hints<'a>(&self, config: &'a Config) -> Vec<(&'static str, &'a str, &'static str)> {
        use crate::{input::Action, player::Command};
        if self.page == Page::History {
            return self
                .history_hints(config, true)
                .into_iter()
                .map(|(key, label)| ("History", key, label))
                .collect();
        }
        if self.page != Page::Player {
            return [
                ("Navigation", navigation::primary(self.page)),
                ("More actions", navigation::secondary(self.page)),
            ]
            .into_iter()
            .flat_map(|(group, actions)| {
                actions.iter().filter_map(move |&(key, label)| {
                    let binding = if key == "?" && self.page == Page::Home {
                        config.keybindings.keys(Action::Help).first()?.as_str()
                    } else {
                        key
                    };
                    Some((group, binding, label))
                })
            })
            .collect();
        }
        [
            ("Transport", Action::Player(Command::Toggle), "Play / pause"),
            ("Transport", Action::Player(Command::Next), "Next track"),
            (
                "Transport",
                Action::Player(Command::Previous),
                "Previous track",
            ),
            (
                "Transport",
                Action::Player(Command::SeekBackward),
                "Seek backward",
            ),
            (
                "Transport",
                Action::Player(Command::SeekForward),
                "Seek forward",
            ),
            ("Audio", Action::Player(Command::VolumeUp), "Volume up"),
            ("Audio", Action::Player(Command::VolumeDown), "Volume down"),
            ("Audio", Action::Player(Command::Mute), "Mute"),
            ("Playback", Action::Player(Command::Shuffle), "Shuffle"),
            ("Playback", Action::Player(Command::Repeat), "Repeat"),
            ("Workspace", Action::Lyrics, "Lyrics"),
            ("Workspace", Action::Menu, "Launcher"),
            ("Workspace", Action::Players, "Media players"),
            ("Workspace", Action::Help, "Full keybindings"),
        ]
        .into_iter()
        .filter_map(|(group, action, label)| {
            Some((
                group,
                config.keybindings.keys(action).first()?.as_str(),
                label,
            ))
        })
        .chain([("Workspace", "F3", "Command palette")])
        .collect()
    }

    pub fn draw<'a>(
        &mut self,
        frame: &mut Frame<'_>,
        config: &Config,
        colors: Theme,
        preview: &Preview<'a>,
        data: &mut ToolView<'_>,
    ) -> Placement<'a> {
        let (screen, _) = ui::feedback::regions(frame.area());
        let empty = Placement::default();
        if self.page == Page::Help {
            ui::help::draw(
                frame,
                screen,
                &config.keybindings,
                colors,
                &config.appearance,
                config.controls.seek_step_seconds,
                &mut self.help_scroll,
            );
            return empty;
        }
        if screen.is_empty() {
            return empty;
        }
        if self.page == Page::Home {
            return self.home_screen(frame, config, colors, preview);
        }
        let history = data.history.get(self.history_period);
        let area =
            crate::layout::workspace(screen, config.layout.density, config.layout.distribution);
        let title = match self.page {
            Page::Themes => "Theme Studio",
            Page::Layout => "Layout Studio",
            Page::Settings => "Settings",
            Page::Keys => "Keybinding Studio",
            Page::Setup => "First-run setup",
            Page::Visualizer => "Audio Visualizer",
            Page::Lyrics => "Lyrics",
            Page::History => "Listening History",
            Page::Players => "Media Players",
            Page::Diagnostics => "Diagnostics",
            Page::About => "About",
            _ => return empty,
        };
        let pending = if self.dirty {
            "  ·  Unsaved changes"
        } else {
            ""
        };
        let area = match self.page {
            Page::About => centered(area, 94, 19),
            Page::Lyrics => centered(area, area.width, 30),
            Page::Settings => centered(area, area.width.min(110), 26),
            Page::Keys => centered(area, area.width.min(112), 31),
            Page::Players => centered(area, 100, 25),
            Page::Visualizer => centered(area, 102, config.visualizer.height.saturating_add(8)),
            _ => area,
        };
        let mut body = shell(
            frame,
            area,
            &format!("{title}{pending}"),
            self.page,
            (self.page == Page::History).then(|| self.history_hints(config, false)),
            colors,
        );
        if self.page == Page::History && self.tool_tab != 6 && area.height >= 8 {
            super::insights::tracking_status(
                frame,
                row(area, area.height - 2),
                config,
                preview,
                data,
                colors,
            );
        }
        if self.page == Page::History {
            // Keep the workspace within the selected margin while using the normal footer gap.
            if area.height < 11 && area.height >= 8 {
                body.height = body.height.saturating_sub(1);
            }
        }
        if self.page == Page::About {
            self.about(frame, body, colors);
            return empty;
        }
        if matches!(
            self.page,
            Page::Visualizer | Page::History | Page::Players | Page::Diagnostics | Page::Lyrics
        ) {
            self.tool_rows = match self.page {
                Page::Lyrics => {
                    if let crate::lyrics::Status::Matches(rows) = &data.lyrics.status {
                        rows.len()
                    } else {
                        0
                    }
                }
                Page::Players => data.tools.players.len(),
                Page::Diagnostics => data.tools.diagnostics.len(),
                Page::History => match self.tool_tab {
                    1 => history.tracks.len(),
                    2 => history.artists.len(),
                    3 => history.albums.len(),
                    4 => history.calendar_days as usize,
                    5 => history.recent.len(),
                    6 => {
                        let section = match self.lastfm_tab {
                            1..=3 => Some(self.lastfm_tab - 1),
                            5 => Some(3),
                            _ => None,
                        };
                        section
                            .and_then(|section| {
                                let status = data.lastfm.as_ref()?;
                                let dashboard = status
                                    .dashboard
                                    .as_ref()
                                    .filter(|chart| chart.period == self.lastfm_period)?;
                                Some(
                                    status
                                        .chart_page
                                        .as_ref()
                                        .filter(|page| page.section == section)
                                        .map_or(dashboard.lists[section].len(), |page| {
                                            page.rows.len()
                                        }),
                                )
                            })
                            .unwrap_or(0)
                    }
                    7 => history.favorites.len(),
                    8 => data.favorites.len(),
                    _ => 0,
                },
                _ => 0,
            };
            if self.page == Page::Lyrics
                && data.lyrics.view == crate::lyrics::View::Auto
                && body.width >= 90
                && body.height >= 10
            {
                let width = (body.width * 5 / 11).min(body.width.saturating_sub(34));
                let player = Rect { width, ..body };
                let divider = player.right() + 1;
                for y in body.y..body.bottom().saturating_sub(1) {
                    frame.buffer_mut()[(divider, y)]
                        .set_symbol("│")
                        .set_fg(colors.progress_empty);
                }
                let lyrics = Rect::new(
                    body.x + width + 3,
                    body.y,
                    body.width - width - 3,
                    body.height,
                );
                self.tool_screen(frame, (lyrics, true), config, preview, colors, data);
                return preview.now_playing(
                    frame,
                    Rect {
                        height: player.height.min(16),
                        ..player
                    },
                    config,
                    colors,
                );
            }
            self.tool_screen(frame, (body, false), config, preview, colors, data);
            return empty;
        }
        let active_name = crate::theme::Selection::name(&config.appearance);
        let Some(draft) = &self.draft else {
            return empty;
        };
        let config = &draft.config;
        let (side, main) = split(body, self.page, self.fields_focused);
        let list_colors = colors;
        if main.x > side.right() && body.height >= 5 {
            let x = side.right();
            let style = Style::default().fg(colors.progress_empty);
            for y in body.top()..body.bottom().saturating_sub(1) {
                frame.buffer_mut()[(x, y)].set_symbol("│").set_style(style);
            }
        }
        match self.page {
            Page::Themes => {
                let names: Vec<_> = self
                    .theme_names
                    .iter()
                    .map(|name| {
                        let title = self
                            .studio
                            .display_names
                            .get(name)
                            .cloned()
                            .unwrap_or_else(|| label(name));
                        let favorite = config.appearance.favorite_themes.contains(name);
                        let marker = if name == active_name {
                            "● "
                        } else if favorite {
                            "★ "
                        } else {
                            ""
                        };
                        format!("{marker}{title}")
                    })
                    .collect();
                let source = self
                    .theme_preview
                    .as_ref()
                    .map(|theme| theme.theme(preview.palette(true)))
                    .unwrap_or(colors);
                self.studio.source = Some(source);
                let current = self.studio.colors.unwrap_or(source);
                self.studio.shown = Some(current);
                if self.studio.album_controls {
                    let fields = super::studio::album_fields();
                    let options = section(frame, side, "DYNAMIC ALBUM · ←→ ADJUST", colors);
                    field_rows(
                        frame,
                        options,
                        &fields,
                        |field| FormField::from((field.value)(config, View::Classic)),
                        Some(self.row),
                        colors,
                    );
                } else if self.fields_focused {
                    let fields: Vec<_> = crate::theme::COLOR_FIELDS
                        .iter()
                        .enumerate()
                        .map(|(index, field)| {
                            format!(
                                "{:<16} {}",
                                field.replace('_', " "),
                                crate::theme::hex(current.color(index))
                            )
                        })
                        .collect();
                    let side = section(frame, side, "PALETTE · ENTER EDITS HEX", colors);
                    items(frame, side, &fields, self.studio.color_row, true, colors);
                } else {
                    let label = if self.studio.favorites_only {
                        "FAVORITE THEMES".into()
                    } else if self.studio.query.is_empty() {
                        "THEMES".into()
                    } else {
                        format!("FILTER  /  {}", self.studio.query)
                    };
                    let side = section(frame, side, &label, colors);
                    if names.is_empty() {
                        ui::text(
                            frame,
                            row(side, 0),
                            "No matching themes",
                            Style::default().fg(colors.album),
                            false,
                        );
                    } else {
                        items(frame, side, &names, self.selected, true, colors);
                    }
                }
                let view = self.studio.view;
                let main = section(
                    frame,
                    main,
                    &format!("LIVE PREVIEW  /  {}", settings::name(view, settings::VIEWS)),
                    colors,
                );
                let (player, palette) = theme_regions(main);
                let rendered =
                    preview.draw(frame, player, config, view, current, PlayerContent::Gallery);
                let entries = section(frame, palette, "COLOR PALETTE", colors);
                palette_strip(frame, entries, current);
                rendered
            }
            Page::Setup => {
                let visible = [
                    format!(
                        "Theme                  {}",
                        label(crate::theme::Selection::name(&config.appearance))
                    ),
                    format!("Default view           {:?}", config.general.default_view),
                    format!(
                        "Mouse navigation       {}",
                        if config.general.mouse { "On" } else { "Off" }
                    ),
                    format!(
                        "Restore last view      {}",
                        if config.general.remember_view {
                            "On"
                        } else {
                            "Off"
                        }
                    ),
                    format!(
                        "Keep listening history {}",
                        match config.history.tracking() {
                            crate::history::Tracking::Automatic => "Automatic",
                            crate::history::Tracking::Manual => "Manual",
                            crate::history::Tracking::Disabled => "Disabled",
                        }
                    ),
                ];
                let (side, main) = split(body, Page::Themes, false);
                let side = section(frame, side, "STARTUP PREFERENCES", colors);
                items(frame, side, &visible, self.selected, true, colors);
                let current = self
                    .theme_preview
                    .as_ref()
                    .map(|theme| theme.theme(preview.palette(true)))
                    .unwrap_or(colors);
                preview.draw(
                    frame,
                    main,
                    config,
                    config.general.default_view,
                    current,
                    PlayerContent::Gallery,
                )
            }
            Page::Layout => {
                let names: Vec<_> = settings::VIEWS.iter().map(|(_, name)| *name).collect();
                let narrow = side.width == body.width && side.height < 8;
                let view_region = Rect {
                    height: if narrow && self.fields_focused {
                        0
                    } else if side.width < body.width {
                        side.height
                            .saturating_sub(5)
                            .clamp(1, names.len() as u16)
                            .min(side.height)
                    } else {
                        side.height.min(3)
                    },
                    ..side
                };
                items(
                    frame,
                    view_region,
                    &names,
                    self.selected,
                    !self.fields_focused,
                    list_colors,
                );
                let options = below(side, view_region.height + u16::from(view_region.height > 0));
                let view = self.choice();
                let fields = self.layout_options();
                let section_name = [
                    "GEOMETRY",
                    "ARTWORK",
                    "METADATA & CONTROLS",
                    "PROGRESS",
                    "VISUALIZER",
                    "COMPONENTS",
                ][self.studio.layout_tab];
                let options = section(frame, options, section_name, colors);
                if fields.is_empty() && self.studio.layout_tab != 5 {
                    ui::text(
                        frame,
                        row(options, 0),
                        "This view uses a text-only layout",
                        Style::default().fg(colors.album),
                        false,
                    );
                }
                if options.height >= 4 && !config.profiles.is_empty() && self.editing.is_some() {
                    let names = config
                        .profiles
                        .keys()
                        .cloned()
                        .collect::<Vec<_>>()
                        .join(", ");
                    ui::text(
                        frame,
                        row(options, options.height - 1),
                        &format!("Profiles: {names}"),
                        Style::default().fg(colors.artist),
                        false,
                    );
                }
                if self.studio.layout_tab == 5 {
                    let labels = self.component_labels(config);
                    let region = Rect {
                        height: options.height.saturating_sub(1),
                        ..options
                    };
                    items(
                        frame,
                        region,
                        &labels,
                        self.row.min(labels.len().saturating_sub(1)),
                        self.fields_focused,
                        colors,
                    );
                    ui::text(
                        frame,
                        row(options, options.height.saturating_sub(1)),
                        "Space Toggle · ←→ Move · Del Inherit",
                        Style::default().fg(colors.artist),
                        false,
                    );
                } else {
                    field_rows(
                        frame,
                        options,
                        &fields,
                        |field| FormField::from((field.value)(config, view)),
                        self.fields_focused.then_some(self.row),
                        colors,
                    );
                }
                let heading = format!("LIVE PREVIEW  /  {}", settings::name(view, settings::VIEWS));
                let main = section(frame, main, &heading, colors);
                let profile = if self.dirty {
                    "Unsaved layout · S to save"
                } else {
                    "P Save profile  /  L Load profile"
                };
                ui::text(
                    frame,
                    row(main, 0),
                    profile,
                    Style::default().fg(colors.album),
                    false,
                );
                let main = below(main, 2);
                let main = Rect {
                    height: main.height.min(19),
                    ..main
                };
                preview.draw(frame, main, config, view, colors, PlayerContent::Layout)
            }
            Page::Keys => {
                let fields = self.key_fields();
                let title = if self.studio.query.is_empty() {
                    "ACTIONS".into()
                } else {
                    format!("ACTIONS  /  {}", self.studio.query)
                };
                let rows = section(frame, side, &title, colors);
                if fields.is_empty() {
                    ui::text(
                        frame,
                        row(rows, 0),
                        "No matching actions",
                        Style::default().fg(colors.artist),
                        false,
                    );
                }
                let defaults = crate::input::Bindings::default();
                let count = usize::from(rows.height);
                let start = self.row.saturating_sub(count.saturating_sub(1));
                let mut group = "";
                for (index, field) in fields.iter().enumerate().skip(start).take(count) {
                    let Some(action) = field.binding else {
                        continue;
                    };
                    let category = key_group(field);
                    let primary = config
                        .keybindings
                        .keys(action)
                        .first()
                        .map_or("—", String::as_str);
                    let place = row(rows, (index - start) as u16);
                    if place.width >= 32 {
                        chrome::columns(
                            frame,
                            place,
                            if category == group { "" } else { category },
                            field.label,
                            primary,
                            index == self.row,
                            colors,
                        );
                    } else {
                        items(
                            frame,
                            place,
                            &[format!("{}  {primary}", field.label)],
                            usize::from(index != self.row),
                            true,
                            colors,
                        );
                    }
                    group = category;
                }
                if let Some(field) = fields.get(self.row)
                    && let Some(action) = field.binding
                {
                    chrome::heading(frame, row(main, 0), key_group(field), colors);
                    chrome::heading(frame, row(main, 2), field.label, colors);
                    let current = config.keybindings.keys(action);
                    let default = defaults.keys(action);
                    let assigned = if current.is_empty() {
                        "Unbound".into()
                    } else {
                        current.join(" / ")
                    };
                    let baseline = if default.is_empty() {
                        "Unbound".into()
                    } else {
                        default.join(" / ")
                    };
                    for (line, label, value) in
                        [(4, "Assigned", assigned), (5, "Default ", baseline)]
                    {
                        ui::text(
                            frame,
                            row(main, line),
                            &format!("{label}  {value}"),
                            Style::default().fg(if line == 4 {
                                colors.keycap
                            } else {
                                colors.artist
                            }),
                            false,
                        );
                    }
                    let instruction = if current == default {
                        "Enter to reassign · + to add a shortcut"
                    } else {
                        "Custom assignment · F2 restores the default"
                    };
                    ui::text(
                        frame,
                        row(main, 7),
                        instruction,
                        Style::default().fg(colors.artist),
                        false,
                    );
                }
                empty
            }
            Page::Settings => {
                let groups: Vec<_> = settings::CATEGORIES
                    .iter()
                    .map(|name| match *name {
                        "Last.fm" => "  Last.fm",
                        "Discord" => "  Discord",
                        _ => name,
                    })
                    .collect();
                let show_group = side.height > settings::CATEGORIES.len() as u16;
                if show_group {
                    let first = settings::LASTFM_CATEGORY;
                    items(
                        frame,
                        Rect {
                            height: first as u16,
                            ..side
                        },
                        &groups[..first],
                        self.selected,
                        !self.fields_focused,
                        colors,
                    );
                    chrome::heading(frame, row(side, first as u16), "Integrations", colors);
                    items(
                        frame,
                        below(side, first as u16 + 1),
                        &groups[first..],
                        self.selected.checked_sub(first).unwrap_or(usize::MAX),
                        !self.fields_focused,
                        colors,
                    );
                } else {
                    items(
                        frame,
                        side,
                        &groups,
                        self.selected,
                        !self.fields_focused,
                        colors,
                    );
                }
                let main_title = match settings::CATEGORIES[self.selected] {
                    "Discord" => "Integrations / Discord",
                    "Last.fm" => "Integrations / Last.fm",
                    title => title,
                };
                let form = section(frame, main, main_title, colors);
                let inspector = u16::from(form.height >= 6) * 2;
                let tuning = Rect {
                    height: form.height.saturating_sub(inspector),
                    ..form
                };
                let fields = settings::fields(self.selected);
                field_rows(
                    frame,
                    tuning,
                    fields,
                    |field| {
                        if field.label == "Check for updates" {
                            FormField {
                                value: "↵  Check GitHub Releases".into(),
                                label: None,
                                tone: Some(ui::feedback::Kind::Loading),
                            }
                        } else {
                            integration_value(self.selected, field.label, data).unwrap_or_else(
                                || FormField::from((field.value)(config, View::Classic)),
                            )
                        }
                    },
                    self.fields_focused.then_some(self.row),
                    colors,
                );
                if inspector > 0 {
                    let selected = fields.get(self.row);
                    let message = if self.fields_focused {
                        selected.map_or("Move to an option to see its description", |field| {
                            field.description()
                        })
                    } else {
                        "Enter or Tab to edit this group"
                    };
                    ui::text(
                        frame,
                        row(form, form.height - 1),
                        message,
                        Style::default().fg(colors.artist),
                        false,
                    );
                }
                empty
            }
            _ => empty,
        }
    }

    fn home_screen<'a>(
        &mut self,
        frame: &mut Frame<'_>,
        config: &Config,
        colors: Theme,
        preview: &Preview<'a>,
    ) -> Placement<'a> {
        use crate::config::Distribution;

        let (screen, _) = ui::feedback::regions(frame.area());
        let workspace =
            crate::layout::workspace(screen, config.layout.density, config.layout.distribution);
        let limit = match config.layout.distribution {
            Distribution::Centered => 98,
            Distribution::Adaptive => 112,
            Distribution::Expanded => 126,
        };
        let max_rows = if workspace.width.min(limit) >= 62 {
            25
        } else {
            27
        };
        let area = centered(workspace, limit, max_rows);
        let wide = area.width >= 62;
        let header = if area.height >= 11 {
            if wide { 3 } else { 4 }
        } else if area.height >= 6 {
            2
        } else {
            0
        };
        let footer = if area.height >= 25 {
            3
        } else if area.height >= 12 {
            2
        } else {
            u16::from(area.height >= 5)
        };
        let title_start = *self.title_started.get_or_insert(preview.now);
        if header > 0 {
            let elapsed = (!config.startup.reduced_motion)
                .then(|| preview.now.saturating_duration_since(title_start));
            branding::spotty(frame, row(area, 0), colors, elapsed);
            let status = match preview.state {
                crate::player::State::Connected(player) => format!("Connected · {}", player.player),
                state if state.loading() => "Discovering players".into(),
                crate::player::State::Error => "Session bus unavailable".into(),
                _ => "No player connected".into(),
            };
            let metadata = format!("{status}   /   {}", preview.active_theme);
            if wide {
                let tagline = Rect::new(area.x + 10, area.y, area.width - 20, 1);
                ui::text(
                    frame,
                    tagline,
                    branding::TAGLINE,
                    Style::default().fg(colors.artist),
                    false,
                );
                let version = concat!("v", env!("CARGO_PKG_VERSION"));
                let width = version.len() as u16;
                ui::text(
                    frame,
                    Rect::new(area.right() - width, area.y, width, 1),
                    version,
                    Style::default().fg(colors.album),
                    false,
                );
            } else if header == 4 {
                ui::text(
                    frame,
                    row(area, 1),
                    branding::TAGLINE,
                    Style::default().fg(colors.artist),
                    false,
                );
            }
            let meta_row = row(area, if wide || header == 2 { 1 } else { 2 });
            if wide {
                let theme_width = (meta_row.width / 3).clamp(18, 28);
                let (status_area, theme_area) = (
                    Rect {
                        width: meta_row.width - theme_width - 2,
                        ..meta_row
                    },
                    Rect::new(meta_row.right() - theme_width, meta_row.y, theme_width, 1),
                );
                ui::text(
                    frame,
                    status_area,
                    &status,
                    Style::default().fg(colors.status),
                    false,
                );
                ui::text(
                    frame,
                    theme_area,
                    preview.active_theme,
                    Style::default().fg(colors.artist),
                    false,
                );
            } else {
                ui::text(
                    frame,
                    meta_row,
                    &metadata,
                    Style::default().fg(colors.status),
                    false,
                );
            }
            if header >= 3 {
                chrome::rule(frame, row(area, 2 + u16::from(!wide)), colors);
            }
        }
        let body = Rect {
            height: area.height.saturating_sub(header + footer),
            ..below(area, header)
        };
        let stacked = !wide && body.width >= 22 && body.height >= 9;
        let menu = if wide {
            Rect {
                width: (body.width / 3).clamp(23, 36),
                ..body
            }
        } else if stacked {
            Rect {
                height: body.height - 4,
                ..body
            }
        } else {
            body
        };
        let list = if usize::from(menu.height) >= HOME.len() + 4 {
            menu
        } else {
            section(frame, menu, "NAVIGATION", colors)
        };
        let group_rows = usize::from(list.height) >= HOME.len() + 4;
        let group_gap = u16::from(usize::from(list.height) >= HOME.len() + 7);
        let start = self
            .home
            .saturating_sub(usize::from(list.height).saturating_sub(1));
        self.painted_home.clear();
        let mut y = 0;
        for (index, &(page, label, _)) in HOME.iter().enumerate().skip(start) {
            if y >= list.height {
                break;
            }
            let group = match index {
                0 => Some("PLAYBACK"),
                1 => Some("CUSTOMIZE"),
                5 => Some("MUSIC"),
                8 => Some("SYSTEM"),
                _ => None,
            };
            if let Some(group) = group.filter(|_| group_rows) {
                y += if index == 0 { 0 } else { group_gap };
                ui::text(
                    frame,
                    row(list, y),
                    group,
                    Style::default().fg(colors.album).bold(),
                    false,
                );
                y += 1;
            }
            let label = if page == Page::Player && self.visited_player {
                "Resume Player"
            } else {
                label
            };
            let region = row(list, y);
            if self.home == index && !config.startup.reduced_motion {
                let flash = self.selection_started.map_or(1., |at| {
                    (preview.now.saturating_duration_since(at).as_secs_f32() / 0.15).clamp(0., 1.)
                });
                let mut palette = colors;
                palette.selection =
                    crate::theme::blend_color(colors.accent, colors.selection, flash);
                items(frame, region, &[label], 0, true, palette);
            } else {
                items(
                    frame,
                    region,
                    &[label],
                    usize::from(self.home != index),
                    true,
                    colors,
                );
            }
            self.painted_home.push((region, index));
            y += 1;
        }
        if footer > 0 {
            if footer >= 2 {
                let detail = row(area, area.height - footer);
                ui::text(
                    frame,
                    detail,
                    HOME[self.home].2,
                    Style::default().fg(colors.artist),
                    false,
                );
            }
            let setup = self.first_run.then_some(("F2", "Setup"));
            chrome::keycaps(
                frame,
                row(area, area.height - 1),
                [
                    ("↑↓", "Move"),
                    ("Enter", "Open"),
                    ("/", "Commands"),
                    ("F1", "Help"),
                ]
                .into_iter()
                .chain(setup)
                .map(|hint| ((), hint)),
                colors,
                false,
            );
        }
        let playback = if wide {
            Rect::new(
                body.x + menu.width + 4,
                body.y,
                (body.width - menu.width - 4).min(69),
                body.height.min(15),
            )
        } else if stacked {
            below(body, menu.height)
        } else {
            Rect::default()
        };
        preview.now_playing(frame, playback, config, colors)
    }
}

fn centered(area: Rect, width: u16, height: u16) -> Rect {
    let width = area.width.min(width);
    let height = area.height.min(height);
    Rect::new(
        area.x + (area.width - width) / 2,
        area.y + (area.height - height) / 2,
        width,
        height,
    )
}

pub(super) fn row(area: Rect, y: u16) -> Rect {
    if area.is_empty() || y >= area.height {
        Rect::default()
    } else {
        Rect::new(area.x, area.y + y, area.width, 1)
    }
}

pub(super) fn below(area: Rect, rows: u16) -> Rect {
    let rows = rows.min(area.height);
    Rect::new(area.x, area.y + rows, area.width, area.height - rows)
}

fn shell(
    frame: &mut Frame<'_>,
    area: Rect,
    title: &str,
    page: Page,
    history_hints: Option<Vec<chrome::Hint<'_>>>,
    colors: Theme,
) -> Rect {
    if area.is_empty() {
        return area;
    }
    chrome::page_title(frame, row(area, 0), title, colors);
    let divider = u16::from(area.height >= 7);
    if divider == 1 {
        chrome::rule(frame, row(area, 1), colors);
    }
    let footer = u16::from(area.height >= 3);
    let breathing = u16::from(area.height >= 11);
    if footer != 0 {
        let shortcuts = history_hints
            .as_deref()
            .unwrap_or_else(|| navigation::primary(page));
        let escape = shortcuts
            .iter()
            .copied()
            .find(|(key, _)| *key == "Esc")
            .or_else(|| (page != Page::Setup).then_some(("Esc", "Back")));
        chrome::keycaps(
            frame,
            row(area, area.height - 1),
            escape
                .into_iter()
                .chain(
                    shortcuts
                        .iter()
                        .copied()
                        .take(if page == Page::History { 3 } else { 0 }),
                )
                .chain((page == Page::History).then_some(("F1", "Help")))
                .chain(
                    shortcuts
                        .iter()
                        .copied()
                        .skip(if page == Page::History { 3 } else { 0 })
                        .filter(|(key, _)| *key != "Esc"),
                )
                .chain((page != Page::History).then_some(("F1", "Help")))
                .map(|hint| ((), hint)),
            colors,
            false,
        );
    }
    Rect::new(
        area.x,
        area.y + 1 + divider,
        area.width,
        area.height.saturating_sub(1 + divider + footer + breathing),
    )
}

fn section(frame: &mut Frame<'_>, area: Rect, title: &str, colors: Theme) -> Rect {
    if area.height >= 3 {
        ui::text(
            frame,
            row(area, 0),
            title,
            Style::default().fg(colors.album),
            false,
        );
        below(area, 1)
    } else {
        area
    }
}

fn split(body: Rect, page: Page, fields: bool) -> (Rect, Rect) {
    if body.width >= 58 {
        let side = (body.width / 3).clamp(19, 34);
        (
            Rect {
                width: side,
                ..body
            },
            Rect::new(
                body.x + side + 2,
                body.y,
                body.width - side - 2,
                body.height,
            ),
        )
    } else if page == Page::Keys {
        (body, Rect::default())
    } else if matches!(page, Page::Settings | Page::Layout) && body.height < 10 {
        if fields && page == Page::Layout {
            (body, Rect::default())
        } else if fields {
            (Rect::default(), body)
        } else {
            (body, Rect::default())
        }
    } else {
        let rows = match page {
            Page::Themes => (body.height / 3).clamp(1, 7),
            Page::Layout if fields => (body.height / 2).max(1),
            Page::Layout => 3,
            _ => body.height.min(7),
        }
        .min(body.height);
        (
            Rect {
                height: rows,
                ..body
            },
            below(body, rows),
        )
    }
}

pub(super) fn items<T: AsRef<str>>(
    frame: &mut Frame<'_>,
    area: Rect,
    entries: &[T],
    selected: usize,
    focused: bool,
    colors: Theme,
) {
    let height = usize::from(area.height);
    let start = selected
        .min(entries.len().saturating_sub(1))
        .saturating_sub(height.saturating_sub(1));
    for (index, value) in entries.iter().enumerate().skip(start).take(height) {
        let selected = index == selected;
        let symbol = if selected { "› " } else { "  " };
        let style = if selected && focused {
            chrome::selection(colors)
        } else if selected {
            Style::default().fg(colors.accent)
        } else {
            Style::default().fg(colors.title)
        };
        let line = row(area, (index - start) as u16);
        if selected && focused && style.bg.is_some() {
            frame.render_widget(Block::new().style(style), line);
        }
        ui::text(
            frame,
            line,
            &format!("{symbol}{}", value.as_ref()),
            style,
            false,
        );
    }
}

struct FormField {
    value: String,
    label: Option<&'static str>,
    tone: Option<ui::feedback::Kind>,
}

impl From<String> for FormField {
    fn from(value: String) -> Self {
        let tone = match value.as_str() {
            "● On" => Some(ui::feedback::Kind::Success),
            "○ Off" => Some(ui::feedback::Kind::Information),
            _ => None,
        };
        Self {
            value,
            label: None,
            tone,
        }
    }
}

fn integration_value(category: usize, label: &str, data: &ToolView<'_>) -> Option<FormField> {
    use ui::feedback::Kind;
    let action = |label, value| FormField {
        value: String::from(value),
        label,
        tone: Some(Kind::Loading),
    };
    if category == settings::DISCORD_CATEGORY {
        return match label {
            "Connection status" => {
                let kind = if data.discord.contains("published")
                    || data.discord.starts_with("Discord connected")
                {
                    Kind::Success
                } else if data.discord == "Discord disabled" {
                    Kind::Information
                } else {
                    Kind::Warning
                };
                Some(FormField {
                    value: data.discord.to_owned(),
                    label: None,
                    tone: Some(kind),
                })
            }
            "Test connection" => Some(action(None, "↵  Run test")),
            _ => None,
        };
    }
    if category != settings::LASTFM_CATEGORY {
        return None;
    }
    let account = data.lastfm_account;
    let credential = |stored| {
        if account.environment {
            "•••••••• · environment"
        } else if stored {
            "••••••••"
        } else {
            "↵  Enter key"
        }
    };
    if matches!(label, "Pending scrobbles" | "Last confirmed scrobble") {
        let value = match (&data.lastfm, label) {
            (Some(status), "Pending scrobbles") => status.queued.to_string(),
            (Some(status), _) => status
                .last_confirmed
                .map(|timestamp| {
                    timestamp
                        .with_timezone(&chrono::Local)
                        .format("%d %b %H:%M")
                        .to_string()
                })
                .unwrap_or_else(|| "None this session".into()),
            (None, _) => "—".into(),
        };
        return Some(FormField::from(value));
    }
    let (value, tone) = match label {
        "API Key" => (credential(account.stored_key), None),
        "API Shared Secret" => (credential(account.stored_secret), None),
        "Account" => (
            account.account.as_deref().unwrap_or("Not connected"),
            account.account.as_ref().map(|_| Kind::Success),
        ),
        "Connection Status" if account.pending => (account.status, Some(Kind::Loading)),
        "Connection Status" if account.busy => ("Working…", Some(Kind::Loading)),
        "Connection Status" if account.issue.is_some() => ("Needs attention", Some(Kind::Warning)),
        "Connection Status" if account.status.is_empty() => ("Checking…", Some(Kind::Loading)),
        "Connection Status" => {
            let problem = data.lastfm.as_ref().and_then(|status| status.problem);
            let tone = if problem.is_some() {
                Kind::Warning
            } else if account.account.is_some() {
                Kind::Success
            } else {
                Kind::Information
            };
            (problem.unwrap_or(account.status), Some(tone))
        }
        "Authorize Account" if account.pending => {
            return Some(action(Some("Confirm authorization"), "↵  Confirm"));
        }
        "Authorize Account" if account.account.is_some() => {
            return Some(action(Some("Reauthorize Account"), "↵  Open browser"));
        }
        "Authorize Account" => return Some(action(None, "↵  Open browser")),
        "Test Connection" => return Some(action(None, "↵  Run test")),
        "Disconnect Account" => return Some(action(None, "↵  Review")),
        "Import from Secret Service" | "Create a Last.fm application" => {
            return Some(action(None, "↵  Open"));
        }
        _ => return None,
    };
    Some(FormField {
        value: value.to_owned(),
        label: None,
        tone,
    })
}

fn field_rows(
    frame: &mut Frame<'_>,
    area: Rect,
    fields: &[settings::Field],
    value: impl Fn(&settings::Field) -> FormField,
    selected: Option<usize>,
    colors: Theme,
) {
    let height = usize::from(area.height);
    let start = selected
        .unwrap_or(0)
        .saturating_sub(height / 2)
        .min(fields.len().saturating_sub(height));
    for (index, field) in fields.iter().enumerate().skip(start).take(height) {
        let area = row(area, (index - start) as u16);
        let FormField { value, label, tone } = value(field);
        let label = label.unwrap_or(field.label);
        let symbol = if selected == Some(index) {
            "› "
        } else {
            "  "
        };
        let style = if selected == Some(index) {
            chrome::selection(colors)
        } else {
            Style::default().fg(colors.title)
        };
        if selected == Some(index) && style.bg.is_some() {
            frame.render_widget(Block::new().style(style), area);
        }
        if area.width >= 36 {
            let label_width = (area.width * 3 / 5).min(42);
            ui::text(
                frame,
                Rect {
                    width: label_width,
                    ..area
                },
                &format!("{symbol}{label}"),
                style,
                false,
            );
            ui::text(
                frame,
                Rect {
                    x: area.x + label_width,
                    width: area.width - label_width,
                    ..area
                },
                &value,
                if let Some(tone) = tone {
                    style.fg(tone.ink(colors))
                } else if selected == Some(index) {
                    style
                } else {
                    Style::default().fg(colors.artist)
                },
                false,
            );
        } else {
            ui::text(
                frame,
                area,
                &format!("{symbol}{label}  {value}"),
                style,
                false,
            );
        }
    }
}

fn label(name: &str) -> String {
    match name {
        "album" => "Dynamic Album".into(),
        "terminal" => "Terminal".into(),
        "rose-pine" => "Rosé Pine".into(),
        _ => name
            .split('-')
            .map(|part| {
                let mut chars = part.chars();
                chars.next().map_or_else(String::new, |first| {
                    format!("{}{}", first.to_ascii_uppercase(), chars.as_str())
                })
            })
            .collect::<Vec<_>>()
            .join(" "),
    }
}

fn palette_columns(width: u16) -> u16 {
    if width >= 84 {
        7
    } else {
        (width / 10).clamp(1, 6)
    }
}

fn theme_regions(area: Rect) -> (Rect, Rect) {
    let rows = 7_u16.div_ceil(palette_columns(area.width));
    let palette_height = (1 + rows * 3).min(area.height.saturating_sub(7));
    let gap = u16::from(palette_height >= 4 && area.height >= 14);
    let preview_height = area.height.saturating_sub(palette_height + gap).min(20);
    (
        Rect {
            height: preview_height,
            ..area
        },
        Rect::new(
            area.x,
            area.y + preview_height + gap,
            area.width,
            palette_height,
        ),
    )
}

fn palette_strip(frame: &mut Frame<'_>, area: Rect, theme: Theme) {
    let swatches = [
        ("Background", theme.surface),
        ("Foreground", theme.title),
        ("Accent", theme.accent),
        ("Muted", theme.album),
        ("Border", theme.border),
        (
            "Selection",
            chrome::selection(theme).bg.unwrap_or(theme.surface),
        ),
        ("Progress", theme.progress),
    ];
    let count = palette_columns(area.width);
    if area.width < 8 || area.height < 3 {
        return;
    }
    let width = area.width / count;
    for (index, (label, color)) in swatches.into_iter().enumerate() {
        let index = index as u16;
        let y = index / count * 3;
        if y + 3 > area.height {
            break;
        }
        let x = area.x + width * (index % count);
        let slot = Rect::new(x, area.y + y, width - 1, 1);
        let label = if width < 11 {
            match label {
                "Background" => "Bg",
                "Foreground" => "Text",
                "Selection" => "Select",
                _ => label,
            }
        } else {
            label
        };
        ui::text(frame, slot, label, Style::default().fg(theme.title), true);
        let chip = Rect {
            y: slot.y + 1,
            ..slot
        };
        if color != Color::Reset {
            frame.render_widget(Block::new().style(Style::default().bg(color)), chip);
        }
        if matches!(color, Color::Reset) || color == theme.surface || color == theme.background {
            let style = Style::default().fg(theme.border);
            frame.buffer_mut()[(chip.x, chip.y)]
                .set_symbol("│")
                .set_style(style);
            frame.buffer_mut()[(chip.right() - 1, chip.y)]
                .set_symbol("│")
                .set_style(style);
        }
        ui::text(
            frame,
            Rect {
                y: slot.y + 2,
                ..slot
            },
            &crate::theme::hex(color),
            Style::default().fg(theme.artist),
            true,
        );
    }
}

#[cfg(test)]
mod visual_tests {
    use super::*;

    #[test]
    fn wide_palette_draws_all_seven_hex_values_under_the_names() {
        use ratatui::{Terminal, backend::TestBackend};
        let mut terminal = Terminal::new(TestBackend::new(90, 25)).unwrap();
        let frame = terminal
            .draw(|frame| {
                let theme = crate::theme::default_theme();
                let (player, palette) = theme_regions(frame.area());
                assert!(player.bottom() < palette.y);
                let entries = section(frame, palette, "COLOR PALETTE", theme);
                palette_strip(frame, entries, theme);
            })
            .unwrap();
        let line = |y| {
            (0..90)
                .map(|x| frame.buffer[(x, y)].symbol())
                .collect::<String>()
        };
        let banner = (0..25)
            .find(|y| line(*y).contains("COLOR PALETTE"))
            .unwrap();
        assert!(line(banner + 1).contains("Background") && line(banner + 1).contains("Progress"));
        assert_eq!(line(banner + 3).matches('#').count(), 7);
    }

    #[test]
    fn palette_is_below_the_player_and_wraps_in_narrow_studios() {
        let (player, palette) = theme_regions(Rect::new(30, 4, 90, 32));
        assert_eq!(palette_columns(palette.width), 7);
        assert_eq!(palette.height, 4);
        assert!(palette.top() > player.bottom());
        let (player, palette) = theme_regions(Rect::new(20, 3, 56, 19));
        assert_eq!(palette_columns(palette.width), 5);
        assert_eq!(palette.height, 7);
        assert!(palette.top() > player.bottom());
        let (player, palette) = theme_regions(Rect::new(0, 0, 20, 5));
        assert!(!player.is_empty() && palette.is_empty());
    }
}

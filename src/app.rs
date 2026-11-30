use std::{
    future::pending,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use anyhow::{Context, Result};
use crossterm::event::{Event, EventStream, MouseButton, MouseEventKind};
use futures_util::StreamExt;
use ratatui::layout::{Position, Rect};
use tokio::{
    sync::mpsc,
    time::{MissedTickBehavior, interval, sleep_until},
};

use crate::{
    artwork::{Artwork, Status},
    cli::{Args, Command as Cli, View},
    config::{Config, Paths, store::Store},
    diagnostics::Check,
    event::Shutdown,
    history::History,
    input::{Action, Input},
    launcher::{
        Effect, FileAction, FileResult, Launcher, Page, PlayerContent, Preview, ToolView, Tools,
    },
    lyrics::Lyrics,
    player::{Available, Playback, Request, State, Worker},
    terminal::Session,
    theme::{self, Selection, Transition},
    ui::feedback::{self, Kind, Notice},
    update,
    visualizer::Visualizer,
};

enum Work {
    Reload(Result<Option<Config>>, u64),
    Save(Result<Config>, u64, SaveMode),
    Players(u64, Result<Vec<Available>>),
    Diagnostics(u64, Vec<Check>),
    Theme(Result<FileResult>),
    Update(Result<update::Status>, bool),
    Browser(bool),
}

enum SaveMode {
    Page(Page),
    LastFmAuthorization,
    Preference(bool),
}

type SharedStore = Arc<Mutex<Store>>;

pub async fn run(
    session: &mut Session,
    mut config: Config,
    paths: Paths,
    args: Args,
    store: Store,
    warning: Option<String>,
) -> Result<()> {
    let mut shutdown = Shutdown::new()?;
    let mut events = EventStream::new();
    let mut input = Input::new(config.keybindings.clone());
    use crate::player::{Policy, discovery};
    let mut remembered = discovery::load_choice(&paths.state);
    let mut chosen_player = None::<String>;
    let mut worker = Worker::start(
        Policy::new(&config.general, remembered.clone()),
        config.controls,
    );
    let mut artwork = artwork_worker(&config, &paths);
    let mut audio = Visualizer::new();
    let mut history = History::new(paths.state.clone());
    let mut lastfm = crate::music::lastfm::LastFm::new(
        paths.state.clone(),
        paths.credentials.clone(),
        config.lastfm,
    );
    let mut enrollment = crate::music::lastfm::Enrollment::new(paths.credentials.clone());
    let mut lastfm_settings = false;
    let mut lastfm_feedback: Option<Notice> = None;
    let mut discord_test: Option<Notice> = None;
    let mut discord = crate::music::discord::Discord::new(config.discord.clone());
    let mut override_theme = args.theme;
    let mut themes = Selection::load(
        &config.appearance,
        &config.dynamic_theme,
        &paths.themes,
        override_theme.as_deref(),
    );
    let cache_palette = |config: &Config| {
        config.artwork.enabled
            && config.artwork.cache_enabled
            && config.artwork.max_cache_mb > 0
            && config.dynamic_theme.cache_palette
    };
    let mut current_palette = if cache_palette(&config) {
        theme::startup_palette(&paths.cache)
    } else {
        None
    };
    let mut transition = Transition::new(themes.theme(current_palette));
    let mut theme_changed = false;
    let mut lyrics = Lyrics::new(paths.cache.clone(), &paths.state, config.lyrics);
    let (palette_writes, mut palettes) = mpsc::unbounded_channel();
    let cache = paths.cache.clone();
    let palette_writer = tokio::spawn(async move {
        while let Some(palette) = palettes.recv().await {
            let cache = cache.clone();
            let _ =
                tokio::task::spawn_blocking(move || theme::remember_palette(&cache, palette)).await;
        }
    });
    let mut previous_track: Option<(String, crate::player::Track)> = None;
    let mut config_poll = interval(Duration::from_secs(2));
    let mut listen_tick = interval(Duration::from_secs(1));
    config_poll.set_missed_tick_behavior(MissedTickBehavior::Skip);
    listen_tick.set_missed_tick_behavior(MissedTickBehavior::Skip);
    let mut view = args
        .view
        .or(args.mini.then_some(View::Mini))
        .or_else(|| {
            config
                .general
                .remember_view
                .then(|| read_view(&paths.state))
                .flatten()
        })
        .unwrap_or(config.general.default_view);
    let mut state = State::Loading;
    let direct = args.player
        || args.mini
        || args.view.is_some()
        || args.command.is_some()
        || override_theme.is_some();
    let mut startup =
        crate::startup::Startup::new(config.startup, session.graphics.protocol(), direct);
    let mut revision = store.revision;
    let mut launcher =
        Launcher::new(args.player || args.mini || args.view.is_some() || override_theme.is_some());
    launcher.first_run = !store.has_file() && !config.general.setup_completed;
    if let Some(page) = match args.command {
        Some(Cli::Themes) => Some(Page::Themes),
        Some(Cli::Layouts) => Some(Page::Layout),
        Some(Cli::Settings) => Some(Page::Settings),
        Some(Cli::Keys) => Some(Page::Keys),
        Some(Cli::Setup) => Some(Page::Setup),
        Some(Cli::Visualizer) => Some(Page::Visualizer),
        Some(Cli::Lyrics) => Some(Page::Lyrics),
        Some(Cli::History { .. }) => Some(Page::History),
        _ => None,
    } {
        launcher.open(page, &config, revision, &paths.themes);
    }
    let config_path = args.config.unwrap_or_else(|| paths.config.clone());
    let store = Arc::new(Mutex::new(store));
    let (work, mut results) = mpsc::unbounded_channel();
    let mut tools = Tools::default();
    let mut load_pending = false;
    let mut save_pending = false;
    let mut theme_file_pending = false;
    let mut update_pending = false;
    let mut auto_checked = false;
    let mut available_update: Option<String> = None;
    let mut notice = warning
        .or_else(|| themes.warning.map(str::to_owned))
        .map(|message| Notice::new(Kind::Warning, message));
    let mut last_reload_error = None;
    let mut dirty = true;
    let mut sleep_timer: Option<(Instant, String)> = None;
    let mut favorites = Vec::new();
    let mut manual_history = false;
    let mut history_disclosure = config.history.uses_default();
    let mut remote_history_was_visible = false;
    let mut local_history_was_visible = false;
    let mut resized = false;
    let mut cell_aspect = Session::cell_aspect();
    let mut viewport = session.screen.size()?;
    let mut hits: Vec<(Rect, Action)> = Vec::new();

    loop {
        if worker.states.has_changed()? {
            state = worker.states.borrow_and_update().clone();
            let now = Instant::now();
            history.sample(
                config.history.recording(manual_history),
                state.snapshot(),
                now,
            );
            lastfm.sample(state.snapshot(), now);
            discord.sample(state.snapshot(), now);
            dirty = true;
        }
        if startup.advance(&state, Instant::now()) {
            if !startup.active() {
                session.clear_images()?;
            }
            dirty = true;
        }
        let remote_history = launcher.page == Page::History && launcher.tool_tab == 6;
        if remote_history_was_visible && !remote_history {
            lastfm.charts(None, false);
        }
        remote_history_was_visible = remote_history;
        let local_history = launcher.page == Page::History && !remote_history;
        if local_history != local_history_was_visible {
            history.set_visible(local_history);
            local_history_was_visible = local_history;
        }
        if tools.page != Some(launcher.page) {
            if launcher.page == Page::History {
                match crate::track_state::Collection::load(&paths.state) {
                    Ok(collection) => favorites = collection.favorites(),
                    Err(error) => notice = Some(Notice::new(Kind::Error, error.to_string())),
                }
            }
            request_tools(
                &mut tools,
                launcher.page,
                &config,
                &config_path,
                &paths,
                &work,
            );
        }
        if config.general.check_updates
            && !auto_checked
            && !update_pending
            && !startup.active()
            && launcher.page == Page::Home
        {
            auto_checked = true;
            update_pending = true;
            queue_update(&work, paths.cache.clone(), false);
        }
        let snapshot = state.snapshot();
        let entering_lastfm = launcher.settings_is_lastfm();
        if entering_lastfm && !lastfm_settings {
            enrollment.update(crate::music::lastfm::AccountAction::Inspect, config.lastfm);
        }
        lastfm_settings = entering_lastfm;
        if let Some(player) = snapshot.filter(|player| !player.track.title.is_empty()) {
            let changed = previous_track.as_ref().is_some_and(|(name, track)| {
                name == &player.player
                    && match (&track.id, &player.track.id) {
                        (Some(before), Some(after)) => {
                            before != after || track.title != player.track.title
                        }
                        _ => {
                            track.title != player.track.title
                                || track.artist != player.track.artist
                                || track.album != player.track.album
                        }
                    }
            });
            if changed && config.notifications.track_changes {
                tokio::spawn(crate::notifications::track(
                    player.track.title.clone(),
                    player.track.artist.clone(),
                ));
            }
            if previous_track
                .as_ref()
                .is_none_or(|(name, track)| name != &player.player || track != &player.track)
            {
                previous_track = Some((player.player.clone(), player.track.clone()));
            }
        }
        launcher.command_context(&config, snapshot);
        let inline_lyrics = launcher.page == Page::Player
            && config.views.get(view).component(
                crate::config::Component::Lyrics,
                view == View::Mini
                    && config.general.mini_layout == crate::layout::MiniLayout::Lyrics,
            );
        let wants_lyrics = launcher.page == Page::Lyrics || inline_lyrics;
        if wants_lyrics {
            lyrics.select(snapshot.map(|player| &player.track));
        } else {
            lyrics.hide();
        }
        let live = snapshot.is_some_and(|snapshot| snapshot.playback == Playback::Playing);
        let spectrum = launcher.page == Page::Player && view == View::Spectrum;
        let audio_options = &config.visualizer;
        let chart_enabled = viewport.height >= 9
            && viewport.width >= 18
            && config.views.get(view).component(
                crate::config::Component::Visualizer,
                spectrum
                    || (config.visualizer.in_player
                        && !matches!(view, View::Zen | View::CompactBar)),
            );
        let capture = (launcher.page == Page::Visualizer
            && launcher.content_visible()
            && viewport.height >= 7)
            || (launcher.page == Page::Player
                && chart_enabled
                && live
                && launcher.content_visible());
        audio.select(capture.then_some(audio_options));
        if dirty {
            let url = snapshot.and_then(|player| player.track.artwork.as_deref());
            artwork.select(url);
            let selected = artwork.palette();
            if snapshot.is_some()
                && artwork.status() != Status::Loading
                && selected != current_palette
            {
                current_palette = selected;
                theme_changed = true;
                if let Some(palette) = selected.filter(|_| cache_palette(&config)) {
                    let _ = palette_writes.send(palette);
                }
            }
            let now = Instant::now();
            if theme_changed {
                transition.select(
                    themes.theme(current_palette),
                    now,
                    if config.startup.motion_reduced() {
                        0
                    } else {
                        config.dynamic_theme.transition_ms
                    },
                );
                theme_changed = false;
            }
            let colors = transition.color(now);
            let active_theme = override_theme
                .as_deref()
                .unwrap_or_else(|| Selection::name(&config.appearance));
            let feed = audio.frames.borrow();
            let player_lyric = if inline_lyrics {
                snapshot
                    .map_or([None; 3], |snapshot| lyrics.player_context(snapshot, now))
                    .map(|line| line.map(str::to_owned))
            } else {
                [None, None, None]
            };
            let preview = Preview {
                state: &state,
                artwork: &artwork,
                graphics: session.graphics.protocol(),
                cell_aspect,
                now,
                active_theme,
                audio: &feed,
                lyric: std::array::from_fn(|i| player_lyric[i].as_deref()),
            };
            let mut placement = Default::default();
            let report = history.report.borrow();
            let mut tool_view = ToolView {
                tools: &tools,
                history: &report,
                recording: config.history.recording(manual_history),
                history_writer: history.writer_active(),
                favorites: &favorites,
                audio: &feed,
                lyrics: &mut lyrics,
                lastfm: matches!(
                    launcher.page,
                    Page::History | Page::Diagnostics | Page::Settings
                )
                .then(|| lastfm.status())
                .flatten(),
                discord: discord.status(),
                lastfm_account: &enrollment.view,
            };
            let feedback = lastfm_feedback
                .as_ref()
                .filter(|message| lastfm_settings && message.visible(now))
                .or(discord_test.as_ref())
                .or_else(|| notice.as_ref().filter(|message| message.visible(now)));
            let message = feedback.map(|message| message.text.as_str());
            let timer = sleep_timer
                .as_ref()
                .map(|(at, _)| at.saturating_duration_since(now));
            session.screen.draw(|frame| {
                let area = frame.area();
                let (content_area, status_area) = feedback::regions(area);
                crate::ui::panel(frame, area, false, config.appearance.border_style, colors);
                placement = if startup.active() {
                    startup.draw(frame, colors, &state, now, cell_aspect)
                } else if launcher.page == Page::Player {
                    preview.draw(
                        frame,
                        content_area,
                        &config,
                        view,
                        colors,
                        PlayerContent::Live,
                    )
                } else {
                    launcher.draw(frame, &config, colors, &preview, &mut tool_view)
                };
                if !startup.active() {
                    if let Some(message) = feedback {
                        message.draw(
                            frame,
                            status_area,
                            colors,
                            now,
                            config.startup.motion_reduced(),
                        );
                    } else if launcher.page == Page::History
                        && let Some(message) = &report.notice
                    {
                        Notice::new(Kind::Information, message).draw(
                            frame,
                            status_area,
                            colors,
                            now,
                            true,
                        );
                    } else if history_disclosure {
                        crate::ui::text(frame, status_area,
                            "Tracking is on · F3: Tracking disabled · Playback metadata stays on this device",
                            ratatui::style::Style::default().fg(colors.artist), false);
                    } else if launcher.page == Page::Home
                        && let Some(message) = &available_update
                    {
                        crate::ui::text(
                            frame,
                            status_area,
                            message,
                            ratatui::style::Style::default().fg(colors.artist),
                            false,
                        );
                    }
                }
                let overlay = if startup.active() {
                    Rect::default()
                } else {
                    launcher.overlay(frame, &config, colors, message, timer, now)
                };
                if overlay.intersects(placement.area) {
                    placement.image = None;
                    placement.area = Rect::default();
                }
            })?;
            session.draw_images(&placement, resized)?;
            hits = placement.hits;
            resized = false;
        }

        let playing = matches!(
            launcher.page,
            Page::Player | Page::Home | Page::Themes | Page::Layout | Page::Setup | Page::Lyrics
        ) && (launcher.page != Page::Lyrics
            || (lyrics.view == crate::lyrics::View::Auto && viewport.width >= 96))
            && live
            && state.snapshot().is_some_and(|snapshot| {
                snapshot
                    .track
                    .duration_us
                    .is_none_or(|duration| snapshot.position(Instant::now()) < duration)
            });
        let lyric_deadline = wants_lyrics
            .then(|| lyrics.next_update(snapshot, Instant::now()))
            .flatten();
        let progress_at = snapshot
            .filter(|_| playing && launcher.content_visible())
            .and_then(|snapshot| {
                progress_deadline(
                    snapshot,
                    Instant::now(),
                    viewport.width,
                    config.general.refresh_interval_ms,
                )
            });
        let title_at =
            if !startup.active() && launcher.page == Page::Home && !config.startup.motion_reduced()
            {
                launcher
                    .title_started
                    .and_then(|start| crate::ui::branding::title_deadline(start, Instant::now()))
            } else {
                None
            };
        let selection_at =
            (!startup.active() && launcher.page == Page::Home && !config.startup.motion_reduced())
                .then(|| launcher.selection_deadline(Instant::now()))
                .flatten();
        let startup_at = startup.deadline(&state, Instant::now());
        let discord_test_at = discord.deadline();
        let retry_at = artwork.retry_at();
        let now = Instant::now();
        let notice_at = notice
            .as_ref()
            .and_then(|message| message.deadline(now, config.startup.motion_reduced()));
        let discord_feedback_at = discord_test
            .as_ref()
            .and_then(|message| message.deadline(now, config.startup.motion_reduced()));
        let lastfm_feedback_at = lastfm_feedback
            .as_ref()
            .filter(|_| lastfm_settings)
            .and_then(|message| message.deadline(now, config.startup.motion_reduced()));
        let fade_at = transition.deadline(now, config.startup.frame_interval());
        let palette_at = launcher.palette_deadline(now, config.startup);
        let history_at = launcher.history_deadline(now, config.startup);
        let mut update = None;
        let mut authorize_after_save = false;
        dirty = true;
        tokio::select! {
            _ = shutdown.recv() => break,
            value = events.next() => {
                let Some(value) = value else { break };
                let event = value.context("Terminal input failed")?;
                if startup.active() && let Event::Key(key) = event {
                    use crossterm::event::{KeyCode, KeyEventKind, KeyModifiers};
                    match (key.kind, key.code, key.modifiers) {
                        (KeyEventKind::Press, KeyCode::Esc, _) => {
                            startup.finish();
                            session.clear_images()?;
                        }
                        (KeyEventKind::Press, KeyCode::Char('c'), KeyModifiers::CONTROL) => break,
                        _ => dirty = false,
                    }
                    continue;
                }
                if let Event::Resize(width, height) = event {
                    resized = true;
                    viewport = ratatui::layout::Size::new(width, height);
                    cell_aspect = Session::cell_aspect();
                } else if save_pending && launcher.draft.is_some() {
                    notice = Some(toast("Saving configuration…"));
                } else if launcher.page != Page::Player || launcher.has_overlay() {
                    let previous_page = launcher.page;
                    let old_selection = launcher.home_selection();
                    let effect = launcher.handle(&event, &config, revision, &paths.themes);
                    if launcher.page != previous_page { notice = None; }
                    if previous_page == Page::Home && launcher.page == Page::Home
                        && old_selection != launcher.home_selection() && !config.startup.motion_reduced() {
                        launcher.selection_started = Some(Instant::now());
                    }
                    match effect {
                        Effect::Exit => break,
                        Effect::OpenUrl(url) => {
                            let work = work.clone();
                            tokio::spawn(async move {
                                let _ = work.send(Work::Browser(crate::music::lastfm::open_project_link(url).await));
                            });
                        }
                        Effect::PinCommand(id) if !save_pending => {
                            let mut next = config.clone();
                            let pins = &mut next.general.pinned_commands;
                            if let Some(index) = pins.iter().position(|value| *value == id) {
                                pins.remove(index);
                            } else {
                                pins.insert(0, id);
                                pins.truncate(12);
                            }
                            queue_save(&store, &work, next, revision, SaveMode::Preference(true));
                            save_pending = true;
                        }
                        Effect::SetHistoryMode(mode) if !save_pending => {
                            let mut next = config.clone();
                            next.history.set_tracking(mode);
                            queue_save(&store, &work, next, revision, SaveMode::Preference(false));
                            save_pending = true;
                        }
                        Effect::OpenPage(page) => launcher.open(page, &config, revision, &paths.themes),
                        Effect::OpenSetting(category, row) => {
                            launcher.open(Page::Settings, &config, revision, &paths.themes);
                            launcher.focus_setting(category, row);
                        }
                        Effect::OpenRecent => {
                            launcher.open(Page::History, &config, revision, &paths.themes);
                            launcher.tool_tab = 5;
                        }
                        Effect::Track(action) => {
                            let message = track_action(&worker, state.snapshot(), &paths.state, action);
                            if launcher.page == Page::History && let Ok(collection) = crate::track_state::Collection::load(&paths.state) {
                                favorites = collection.favorites();
                            }
                            notice = Some(toast(message));
                        }
                        Effect::PaletteView(next) => { view = next; launcher.start_player(); }
                        Effect::PaletteTheme(name) => {
                            override_theme = Some(name);
                            themes = Selection::load(&config.appearance, &config.dynamic_theme, &paths.themes, override_theme.as_deref());
                            theme_changed = true;
                        }
                        Effect::PaletteControl(command) => {
                            if let Some(message) = request(&worker, state.snapshot(), command) { notice = Some(toast(message)); }
                        }
                        Effect::SleepTimer(minutes) => {
                            let message = if minutes == 0 {
                                sleep_timer = None;
                                "Sleep timer cancelled".into()
                            } else if let Some(player) = state.snapshot() {
                                let at = Instant::now() + Duration::from_secs(u64::from(minutes) * 60);
                                sleep_timer = Some((at, player.owner.clone()));
                                format!("{} will pause in {minutes} min", player.player)
                            } else {
                                "Connect a player before setting the sleep timer".into()
                            };
                            notice = Some(toast(message));
                        }
                        Effect::ScrollLyrics(delta) => lyrics.scroll(delta),
                        Effect::FollowLyrics => lyrics.follow(),
                        Effect::ViewLyrics => lyrics.rotate_view(),
                        Effect::AlignLyrics => lyrics.left_aligned = !lyrics.left_aligned,
                        Effect::SaveLyricSettings => {
                            if launcher.page != Page::Lyrics {
                                launcher.open(Page::Lyrics, &config, revision, &paths.themes);
                                lyrics.select(state.snapshot().map(|player| &player.track));
                            }
                            notice = Some(match lyrics.save_settings() {
                                Ok(()) => Notice::new(Kind::Success, "Song lyric settings saved"),
                                Err(error) => Notice::new(Kind::Error, error.to_string()),
                            });
                        }
                        Effect::ToggleLyricsEditor => {
                            if let Err(error) = lyrics.toggle_editor() { notice = Some(Notice::new(Kind::Error, error.to_string())); }
                        }
                        Effect::StampLyric => {
                            if let Some(player) = state.snapshot() { lyrics.stamp(player.position(Instant::now())); }
                        }
                        Effect::EditLyric(line) => lyrics.replace_line(line),
                        Effect::ExportLyrics(path) => notice = Some(match lyrics.export_editor(&path) {
                            Ok(()) => Notice::new(Kind::Success, "LRC exported"),
                            Err(error) => Notice::new(Kind::Error, error.to_string()),
                        }),
                        Effect::OffsetLyrics(delta) => {
                            if launcher.page != Page::Lyrics {
                                launcher.open(Page::Lyrics, &config, revision, &paths.themes);
                                lyrics.select(state.snapshot().map(|player| &player.track));
                            }
                            lyrics.offset(delta);
                            notice = Some(Notice::new(Kind::Information, lyrics.offset_label()));
                        }
                        Effect::ImportLyrics(path) => lyrics.import(path),
                        Effect::SearchLyrics(query) => lyrics.search(query),
                        Effect::PickLyrics(index) => lyrics.pick(index),
                        Effect::RefreshLyrics => lyrics.refresh(),
                        Effect::Notice(message) => notice = Some(toast(message)),
                        Effect::Commit { save: true } => {
                            if let Some(draft) = &launcher.draft && !save_pending {
                                queue_save(&store, &work, draft.config.clone(), draft.revision, SaveMode::Page(launcher.page));
                                save_pending = true;
                            }
                        }
                        Effect::Commit { save: false } => {
                            if let Some(draft) = &launcher.draft {
                                match draft.config.validate() {
                                    Ok(()) => {
                                        if launcher.page == Page::Themes { override_theme = None; }
                                        if launcher.page == Page::Layout { view = draft.config.general.default_view; }
                                        update = Some(draft.config.clone());
                                        launcher.close();
                                        notice = Some(Notice::new(Kind::Success, "Applied for this session"));
                                    }
                                    Err(error) => notice = Some(Notice::new(Kind::Error, error.to_string())),
                                }
                            }
                        }
                        Effect::PickPlayer(index) => {
                            if let Some(candidate) = tools.players.get(index).filter(|candidate| candidate.snapshot.is_some()) {
                                if Policy::new(&config.general, None).excluded(&candidate.name) {
                                    notice = Some(toast("This player is excluded in Settings → General"));
                                } else {
                                    chosen_player = Some(candidate.name.clone());
                                    let persisted = if config.general.remember_player {
                                        let family = discovery::family(&candidate.name);
                                        match discovery::save_choice(&paths.state, family) {
                                            Ok(()) => { remembered = Some(family.into()); true }
                                            Err(error) => {
                                                tracing::warn!(%error, "Could not remember player");
                                                false
                                            }
                                        }
                                    } else { false };
                                    worker.configure(Policy::new(&config.general, None).with_choice(chosen_player.clone()), config.controls);
                                    let scope = if persisted { "remembered" } else { "this session" };
                                    notice = Some(toast(format!("Using {} · {scope}", candidate.label)));
                                }
                            } else { notice = Some(toast("Player unavailable · R refreshes the list")); }
                        }
                        Effect::Audio(action) => {
                            let mut next = config.clone();
                            action.apply(&mut next, transition.color(Instant::now()));
                            update = Some(next);
                        }
                        Effect::CheckUpdates if !update_pending => {
                            auto_checked = true;
                            update_pending = true;
                            notice = Some(Notice::new(Kind::Loading, "Checking GitHub Releases…"));
                            queue_update(&work, paths.cache.clone(), true);
                        }
                        Effect::CheckUpdates => {}
                        Effect::TestDiscord => {
                            match discord.test(Instant::now()) {
                                Ok(()) => discord_test = Some(Notice::new(Kind::Loading, "Testing Discord connection...")),
                                Err(message) => notice = Some(Notice::new(Kind::Warning, message)),
                            }
                        }
                        Effect::LastFm(action, storage) => {
                            use crate::music::lastfm::AccountAction;
                            if enrollment.view.busy {
                                notice = Some(toast("A Last.fm operation is already running"));
                            } else if matches!(action, AccountAction::Authorize)
                                && let Some(draft) = &launcher.draft
                                && draft.config.lastfm != config.lastfm
                            {
                                let mut next = config.clone();
                                next.lastfm = draft.config.lastfm;
                                queue_save(&store, &work, next, draft.revision, SaveMode::LastFmAuthorization);
                                save_pending = true;
                                notice = Some(toast("Saving Last.fm settings…"));
                            } else if storage != config.lastfm.storage {
                                notice = Some(Notice::new(Kind::Warning, "Save the Storage Method with S before continuing"));
                            } else {
                                let testing = matches!(action, AccountAction::Test);
                                enrollment.update(action, config.lastfm);
                                if testing {
                                    lastfm_feedback = Some(Notice::new(Kind::Loading, "Testing connection..."));
                                }
                            }
                        }
                        Effect::ForgetPlayer => {
                            match discovery::clear_choice(&paths.state) {
                                Ok(()) => {
                                    remembered = None;
                                    chosen_player = None;
                                    worker.configure(Policy::new(&config.general, None), config.controls);
                                    notice = Some(Notice::new(Kind::Success, "Remembered player cleared"));
                                }
                                Err(error) => notice = Some(toast(format!("Could not forget player · {error}"))),
                            }
                        }
                        Effect::RefreshTools => request_tools(&mut tools, launcher.page, &config, &config_path, &paths, &work),
                        Effect::FetchLastFm(refresh) => {
                            lastfm.charts(Some(launcher.lastfm_period), refresh);
                            if launcher.lastfm_tab == 4 { lastfm.weekly(launcher.lastfm_period); }
                        }
                        Effect::LastFmWeekly => lastfm.weekly(launcher.lastfm_period),
                        Effect::LastFmPage(step) => {
                            let section = match launcher.lastfm_tab { 1..=3 => Some(launcher.lastfm_tab - 1), 5 => Some(3), _ => None };
                            if let Some(section) = section && let Some(status) = lastfm.status()
                                && let Some(dashboard) = status.dashboard.filter(|chart| chart.period == launcher.lastfm_period)
                            {
                                let current = status.chart_page.filter(|page| page.section == section);
                                let max = current.as_ref().map(|page| page.total).or(dashboard.total_pages[section]).unwrap_or(1);
                                let page = current.map_or(1, |page| page.page);
                                let requested = page.saturating_add_signed(i32::from(step));
                                if (1..=max).contains(&requested) { lastfm.chart_page(launcher.lastfm_period, section, requested); }
                            }
                        }
                        Effect::ClearHistory => { notice = None; history.clear(); }
                        Effect::ExportHistory => {
                            notice = None;
                            let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
                            history.export(paths.state.join(format!("history-export-{stamp}.jsonl")));
                        }
                        Effect::ToggleHistory if !save_pending => {
                            use crate::history::Tracking;
                            match config.history.tracking() {
                                Tracking::Manual => {
                                    manual_history = !manual_history;
                                    history.sample(manual_history, state.snapshot(), Instant::now());
                                }
                                Tracking::Disabled | Tracking::Automatic => {
                                    let mut next = config.clone();
                                    next.history.set_tracking(if config.history.tracking() == Tracking::Disabled {
                                        Tracking::Automatic
                                    } else {
                                        Tracking::Disabled
                                    });
                                    queue_save(&store, &work, next, revision, SaveMode::Page(Page::History));
                                    save_pending = true;
                                }
                            }
                        }
                        Effect::ThemeFile(action) if !theme_file_pending => {
                            theme_file_pending = true;
                            queue_theme(&work, paths.themes.clone(), action);
                        }
                        Effect::ThemeFile(_) => notice = Some(toast("Theme file operation in progress")),
                        Effect::Start | Effect::None | Effect::ToggleHistory | Effect::PinCommand(_) | Effect::SetHistoryMode(_) => {}
                    }
                } else if matches!(event, Event::Key(key) if key.code == crossterm::event::KeyCode::F(3) && key.kind == crossterm::event::KeyEventKind::Press) {
                    launcher.open_palette(&paths.themes);
                } else if matches!(event, Event::Key(key) if key.code == crossterm::event::KeyCode::F(1) && key.kind == crossterm::event::KeyEventKind::Press) {
                    launcher.toggle_context();
                } else {
                    let action = if let Event::Mouse(mouse) = event {
                        if config.general.mouse && mouse.kind == MouseEventKind::Down(MouseButton::Left) {
                            hits.iter().find(|(rect, _)| rect.contains(Position::new(mouse.column, mouse.row))).map(|(_, action)| *action)
                        } else { None }
                    } else { input.handle(event, Instant::now()) };
                    match action {
                        Some(Action::Quit) => break,
                        Some(Action::View(next)) => view = next,
                        Some(action @ (Action::Help | Action::Menu | Action::Themes | Action::Settings | Action::CloseHelp | Action::Lyrics | Action::Players)) => {
                            let page = match action {
                                Action::Help => Page::Help, Action::Themes => Page::Themes,
                                Action::Settings => Page::Settings, Action::Lyrics => Page::Lyrics, Action::Players => Page::Players, _ => Page::Home,
                            };
                            launcher.open(page, &config, revision, &paths.themes);
                            notice = None;
                            if let Some(name) = override_theme.as_deref() { launcher.preselect_theme(name, &paths.themes); }
                        }
                        Some(Action::Player(command)) => {
                            dirty = false;
                            if let Some(message) = request(&worker, state.snapshot(), command) {
                                notice = Some(toast(message));
                                dirty = true;
                            }
                        }
                        _ => dirty = false,
                    }
                }
            }
            result = worker.states.changed() => {
                result.context("MPRIS worker stopped")?;
                state = worker.states.borrow_and_update().clone();
                let now = Instant::now();
                history.sample(config.history.recording(manual_history), state.snapshot(), now);
                lastfm.sample(state.snapshot(), now);
                discord.sample(state.snapshot(), now);
            }
            error = worker.errors.recv() => {
                error.context("MPRIS worker stopped")?;
                notice = Some(Notice::new(Kind::Warning, "Playback command rejected or unavailable"));
            }
            _ = config_poll.tick() => {
                dirty = false;
                if !load_pending {
                    let store = Arc::clone(&store);
                    let work = work.clone();
                    tokio::task::spawn_blocking(move || {
                        if let Ok(mut store) = store.lock() {
                            let result = store.reload();
                            let _ = work.send(Work::Reload(result, store.revision));
                        }
                    });
                    load_pending = true;
                }
            }
            Some(result) = results.recv() => match result {
                Work::Reload(result, latest) => {
                    load_pending = false;
                    dirty = false;
                    if latest >= revision {
                        revision = latest;
                        match result {
                            Ok(Some(next)) => {
                                update = Some(next);
                                let message = if launcher.draft.is_some() { "Configuration reloaded · reopen draft before saving" }
                                    else { "Configuration reloaded" };
                                notice = Some(toast(message));
                                last_reload_error = None;
                            }
                            Ok(None) => {}
                            Err(error) => {
                                let message = error.to_string();
                                if last_reload_error.as_ref() != Some(&message) {
                                    tracing::warn!(%error, "Cannot reload configuration");
                                    notice = Some(Notice::new(Kind::Warning, "Configuration reload failed · keeping current settings"));
                                    dirty = true;
                                    last_reload_error = Some(message);
                                }
                            }
                        }
                    }
                }
                Work::Save(result, latest, mode) => {
                    save_pending = false;
                    match result {
                        Ok(next) if latest >= revision => {
                            let previous = revision;
                            revision = latest;
                            match mode {
                                SaveMode::Page(page) => {
                                    if page == Page::Themes || page == Page::Setup { override_theme = None; }
                                    if page == Page::Layout || page == Page::Setup { view = next.general.default_view; }
                                    if launcher.page == page && page != Page::History { launcher.close(); }
                                    notice = Some(Notice::new(Kind::Success, "Configuration saved"));
                                }
                                SaveMode::Preference(pins) => {
                                    if let Some(draft) = &mut launcher.draft && draft.revision == previous {
                                        if pins {
                                            draft.config.general.pinned_commands.clone_from(&next.general.pinned_commands);
                                        } else {
                                            draft.config.history = next.history.clone();
                                        }
                                        draft.revision = latest;
                                    }
                                    notice = Some(Notice::new(Kind::Success, "Preference saved"));
                                }
                                SaveMode::LastFmAuthorization => {
                                    launcher.lastfm_preferences_saved(&next, latest);
                                    authorize_after_save = true;
                                }
                            }
                            if next.general.setup_completed { launcher.first_run = false; }
                            update = Some(next);
                        }
                        Ok(_) => {}
                        Err(error) => notice = Some(Notice::new(Kind::Error, error.to_string())),
                    }
                }
                Work::Browser(opened) => {
                    if !opened {
                        notice = Some(Notice::new(Kind::Warning, "Could not open the project link in a browser"));
                    }
                }
                Work::Players(generation, result) if generation == tools.generation && tools.page == Some(Page::Players) => {
                    tools.loading = false;
                    match result {
                        Ok(players) => tools.players = players,
                        Err(error) => tools.error = Some(format!("Discovery failed · {error}")),
                    }
                }
                Work::Diagnostics(generation, checks) if generation == tools.generation && tools.page == Some(Page::Diagnostics) => {
                    tools.loading = false;
                    tools.diagnostics = checks;
                }
                Work::Update(result, manual) => {
                    update_pending = false;
                    match result {
                        Ok(status) => {
                            available_update = status.newer().map(|version| {
                                format!("Spotty {version} available · Settings / Advanced")
                            });
                            if manual {
                                let kind = if status.offline { Kind::Warning } else { Kind::Information };
                                notice = Some(Notice::new(kind, status.message()));
                            }
                            dirty = manual || launcher.page == Page::Home;
                        }
                        Err(error) if manual => notice = Some(Notice::new(Kind::Warning, error.to_string())),
                        Err(_) => dirty = false,
                    }
                }
                Work::Theme(result) => {
                    theme_file_pending = false;
                    match result {
                        Ok(result) => {
                            launcher.use_file_result(&result, &paths.themes);
                            update = Some(config.clone());
                            notice = Some(Notice::new(Kind::Success, result.notice));
                        }
                        Err(error) => notice = Some(Notice::new(Kind::Error, error.to_string())),
                    }
                }
                _ => dirty = false,
            },
            _ = listen_tick.tick(), if (config.history.recording(manual_history)
                && state.snapshot().is_some_and(|snapshot| snapshot.playback == Playback::Playing))
                || (lastfm.tracking() && live) => {
                let now = Instant::now();
                history.sample(config.history.recording(manual_history), state.snapshot(), now);
                lastfm.sample(state.snapshot(), now);
                dirty = false;
            }
            (message, reload) = enrollment.changed() => {
                if reload {
                    lastfm.reload_account();
                    if remote_history {
                        lastfm.charts(Some(launcher.lastfm_period), false);
                    }
                    lastfm.sample(state.snapshot(), Instant::now());
                }
                dirty = launcher.settings_is_lastfm() || !message.is_empty();
                if !message.is_empty() {
                    let had_test = lastfm_feedback.as_ref().is_some_and(|feedback| feedback.kind == Kind::Loading);
                    let feedback = Notice::new(enrollment.kind, message);
                    if had_test || launcher.settings_is_lastfm() {
                        lastfm_feedback = Some(feedback);
                    } else {
                        notice = Some(feedback);
                    }
                }
            }
            _ = lastfm.changed(), if config.lastfm.enabled => {
                if remote_history && launcher.lastfm_tab == 4 { launcher.history_motion(); }
                lastfm.sample(state.snapshot(), Instant::now());
                dirty = matches!(launcher.page, Page::History | Page::Diagnostics | Page::Settings);
            }
            _ = discord.changed(), if config.discord.enabled => {
                if discord_test.is_some() && discord.test_confirmed() {
                    discord_test = None;
                    notice = Some(Notice::new(Kind::Success, "Discord connection successful · activity acknowledged"));
                }
                dirty = matches!(launcher.page, Page::Diagnostics | Page::Settings) || notice.is_some();
            }
            result = history.writer.changed() => {
                result.context("History worker stopped")?;
                history.sample(config.history.recording(manual_history), state.snapshot(), Instant::now());
                dirty = launcher.page == Page::History;
            }
            _ = history.report.changed() => {
                if local_history && launcher.tool_tab == 4 { launcher.history_motion(); }
                dirty = local_history;
            }
            _ = audio.changed(), if capture => {}
            _ = artwork.received() => {}
            _ = wait(startup_at) => {},
            _ = wait(title_at) => {},
            _ = wait(selection_at) => {},
            _ = wait(discord_test_at) => {
                if discord_test.take().is_some() {
                    notice = Some(Notice::new(Kind::Error, format!("Discord connection failed · {}", discord.status())));
                }
                discord.sample(state.snapshot(), Instant::now());
            }
            _ = wait(discord_feedback_at) => {},
            _ = lyrics.received() => {}
            _ = wait(lyric_deadline) => lyrics.tick(Instant::now()),
            _ = wait(fade_at) => {}
            _ = wait(palette_at) => {}
            _ = wait(history_at) => {}
            _ = wait(retry_at) => artwork.retry(),
            _ = wait(notice_at) => {
                if notice.as_ref().is_some_and(|message| !message.visible(Instant::now())) {
                    notice = None;
                }
            }
            _ = wait(lastfm_feedback_at) => {
                if lastfm_feedback.as_ref().is_some_and(|message| !message.visible(Instant::now())) {
                    lastfm_feedback = None;
                }
            },
            _ = wait(progress_at) => {}
            _ = wait(sleep_timer.as_ref().map(|(at, _)| *at)) => {
                let (_, owner) = sleep_timer.take().expect("active sleep timer");
                if state.snapshot().is_some_and(|snapshot| snapshot.owner == owner && snapshot.playback == Playback::Playing) {
                    let message = request(&worker, state.snapshot(), crate::player::Command::Pause);
                    notice = Some(toast(message.unwrap_or("Sleep timer elapsed · pause requested")));
                } else {
                    notice = Some(toast("Sleep timer elapsed · original player is no longer playing"));
                }
            }
        }
        if let Some(next) = update {
            if next.general.default_view != config.general.default_view {
                view = next.general.default_view;
            }
            if next.artwork != config.artwork
                || next.dynamic_theme.cache_palette != config.dynamic_theme.cache_palette
            {
                artwork = artwork_worker(&next, &paths);
                resized = true;
            }
            if next.history.tracking() != config.history.tracking() {
                manual_history = false;
                history.sample(
                    next.history.recording(false),
                    state.snapshot(),
                    Instant::now(),
                );
            }
            worker.configure(
                Policy::new(&next.general, remembered.clone()).with_choice(chosen_player.clone()),
                next.controls,
            );
            input.replace(next.keybindings.clone());
            lyrics.configure(next.lyrics);
            if next.lastfm.storage != config.lastfm.storage
                || next.lastfm.enabled != config.lastfm.enabled
            {
                enrollment.configuration_changed();
                lastfm_feedback = None;
                lastfm_settings = false;
            }
            if next.lastfm != config.lastfm {
                lastfm.configure(next.lastfm);
                if remote_history {
                    lastfm.charts(Some(launcher.lastfm_period), false);
                }
            }
            if next.discord != config.discord {
                discord_test = None;
            }
            discord.configure(next.discord.clone());
            lastfm.sample(state.snapshot(), Instant::now());
            discord.sample(state.snapshot(), Instant::now());
            themes = Selection::load(
                &next.appearance,
                &next.dynamic_theme,
                &paths.themes,
                override_theme.as_deref(),
            );
            if !next.artwork.enabled {
                current_palette = None;
            }
            theme_changed = true;
            if let Some(message) = themes.warning {
                notice = Some(toast(message));
            }
            history_disclosure &= next.history.uses_default();
            config = next;
            dirty = true;
        }
        if authorize_after_save {
            enrollment.update(
                crate::music::lastfm::AccountAction::Authorize,
                config.lastfm,
            );
            lastfm_settings = launcher.settings_is_lastfm();
            dirty = true;
        }
    }
    history.sample(
        config.history.recording(manual_history),
        state.snapshot(),
        Instant::now(),
    );
    history.flush();
    discord.finish().await;
    drop(palette_writes);
    let _ = palette_writer.await;
    if config.general.remember_view
        && let Ok(data) = serde_json::to_vec(&view)
    {
        let _ = std::fs::write(paths.state.join("last-view.json"), data);
    }
    Ok(())
}

fn request(
    worker: &Worker,
    snapshot: Option<&crate::player::Snapshot>,
    command: crate::player::Command,
) -> Option<&'static str> {
    let Some(snapshot) = snapshot.filter(|snapshot| snapshot.allowed(command)) else {
        return Some("Control unavailable");
    };
    worker
        .actions
        .try_send(Request {
            command,
            owner: snapshot.owner.clone(),
            track: snapshot.track.id.clone(),
        })
        .err()
        .map(|_| "Player busy")
}

fn queue_save(
    store: &SharedStore,
    work: &mpsc::UnboundedSender<Work>,
    config: Config,
    revision: u64,
    mode: SaveMode,
) {
    let store = Arc::clone(store);
    let work = work.clone();
    tokio::task::spawn_blocking(move || {
        if let Ok(mut store) = store.lock() {
            let result = store.save(&config, revision).map(|()| config);
            let _ = work.send(Work::Save(result, store.revision, mode));
        }
    });
}

fn queue_theme(work: &mpsc::UnboundedSender<Work>, directory: PathBuf, action: FileAction) {
    let work = work.clone();
    tokio::task::spawn_blocking(move || {
        let _ = work.send(Work::Theme(crate::launcher::file_action(
            &directory, action,
        )));
    });
}

fn track_action(
    worker: &Worker,
    snapshot: Option<&crate::player::Snapshot>,
    directory: &Path,
    action: crate::track_state::Action,
) -> String {
    use crate::track_state::{Action, Collection};
    let Some(player) = snapshot else {
        return "No track is playing".into();
    };
    if action == Action::Mark && player.track.duration_us.is_none() {
        return "The player reports no duration for this track".into();
    }
    let entry = match Collection::update(
        directory,
        &player.track,
        action,
        player.position(Instant::now()),
    ) {
        Ok(entry) => entry,
        Err(error) => return error.to_string(),
    };
    match action {
        Action::Favorite if entry.favorite => "Song saved to local favorites".into(),
        Action::Favorite => "Song removed from local favorites".into(),
        Action::Mark => "Playback marker saved".into(),
        Action::Clear => "Playback marker cleared".into(),
        Action::GoTo => entry
            .marker_us
            .map_or_else(
                || "This song has no playback marker",
                |position| {
                    request(worker, snapshot, crate::player::Command::Jump(position))
                        .unwrap_or("Seek to playback marker requested")
                },
            )
            .into(),
    }
}

fn queue_update(work: &mpsc::UnboundedSender<Work>, cache: PathBuf, manual: bool) {
    let work = work.clone();
    tokio::spawn(async move {
        let result = update::check(&cache, false).await;
        let _ = work.send(Work::Update(result, manual));
    });
}

fn request_tools(
    tools: &mut Tools,
    page: Page,
    config: &Config,
    config_path: &Path,
    paths: &Paths,
    work: &mpsc::UnboundedSender<Work>,
) {
    if tools.page == Some(page) && tools.loading {
        return;
    }
    tools.generation = tools.generation.wrapping_add(1);
    let generation = tools.generation;
    tools.page = Some(page);
    tools.loading = matches!(page, Page::Players | Page::Diagnostics);
    tools.error = None;
    if !tools.loading {
        return;
    }
    let policy = crate::player::Policy::new(&config.general, None);
    let work = work.clone();
    let path = config_path.to_owned();
    let cache = paths.cache.clone();
    let credentials = paths.credentials.clone();
    tokio::spawn(async move {
        let result = if page == Page::Players {
            Work::Players(generation, crate::player::available(&policy).await)
        } else {
            Work::Diagnostics(
                generation,
                crate::diagnostics::run(&path, &cache, &credentials, &policy, false).await,
            )
        };
        let _ = work.send(result);
    });
}

fn read_view(directory: &Path) -> Option<View> {
    serde_json::from_slice(&std::fs::read(directory.join("last-view.json")).ok()?).ok()
}

fn artwork_worker(config: &Config, paths: &Paths) -> Artwork {
    Artwork::new(
        config.artwork,
        paths.cache.clone(),
        true,
        true,
        config.dynamic_theme.cache_palette,
    )
}

/// The progress label changes once per media second. Short tracks with a
/// long bar still use the configured refresh interval for visible subsecond fills.
fn progress_deadline(
    snapshot: &crate::player::Snapshot,
    now: Instant,
    cols: u16,
    interval_ms: u64,
) -> Option<Instant> {
    let position = snapshot.position(now);
    if snapshot.rate <= 0.0 {
        return now.checked_add(Duration::from_millis(interval_ms));
    }
    let interval = (interval_ms * 1000) as i64;
    let precision = snapshot
        .track
        .duration_us
        .map_or(1_000_000, |duration| duration / i64::from(cols.max(1)));
    let quantum = if precision < 1_000_000 {
        interval
    } else {
        1_000_000.max(interval)
    };
    let next = position.saturating_add(quantum - position.rem_euclid(quantum));
    let next = snapshot
        .track
        .duration_us
        .map_or(next, |duration| next.min(duration));
    let delay = (next.saturating_sub(position) as f64 / snapshot.rate).clamp(2_000., 10_000_000.);
    now.checked_add(Duration::from_micros(delay as u64))
}

fn toast(message: impl Into<String>) -> Notice {
    Notice::new(Kind::Information, message)
}

async fn wait(deadline: Option<Instant>) {
    if let Some(deadline) = deadline {
        sleep_until(deadline.into()).await;
    } else {
        pending::<()>().await;
    }
}

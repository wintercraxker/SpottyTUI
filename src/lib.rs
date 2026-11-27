mod app;
mod artwork;
mod cli;
mod config;
mod diagnostics;
mod event;
mod history;
mod input;
mod launcher;
mod layout;
mod lyrics;
mod music;
mod notifications;
mod player;
mod startup;
mod terminal;
mod theme;
mod track_state;
mod ui;
mod update;
mod visualizer;

use anyhow::{Context, Result};
use clap::{CommandFactory, Parser};

pub async fn run() -> Result<()> {
    let args = cli::Args::parse();
    if let Some(cli::Command::Completions { shell }) = args.command {
        clap_complete::generate(
            shell,
            &mut cli::Args::command(),
            std::env::args_os()
                .next()
                .as_deref()
                .and_then(|path| std::path::Path::new(path).file_name())
                .and_then(|name| name.to_str())
                .unwrap_or("spotty-tui"),
            &mut std::io::stdout(),
        );
        return Ok(());
    }
    let paths = config::Paths::new()?;
    if args.list_themes {
        for name in theme::list(&paths.themes) {
            println!("{name}");
        }
        return Ok(());
    }
    let path = args.config.clone().unwrap_or_else(|| paths.config.clone());
    if let Some(cli::Command::Update {
        check: _,
        prerelease,
    }) = args.command
    {
        println!("Installed         {}", update::installed());
        let status = update::check(&paths.cache, prerelease).await?;
        println!(
            "Available         {}",
            status
                .latest
                .as_ref()
                .map_or_else(|| "Unknown".into(), ToString::to_string)
        );
        println!(
            "Source            {}",
            if status.cached {
                "Cache"
            } else {
                "GitHub Releases"
            }
        );
        println!("{}", status.message());
        if status.newer().is_some() {
            println!("{}\n{}", update::instructions(), update::PAGE);
        }
        return Ok(());
    }
    if let Some(cli::Command::Doctor { sanitized }) = args.command {
        let general = config::store::Store::open(path.clone(), false)
            .ok()
            .map(|(_, config, _)| config.general)
            .unwrap_or_default();
        let policy = player::Policy::new(&general, player::discovery::load_choice(&paths.state));
        for row in
            diagnostics::run(&path, &paths.cache, &paths.credentials, &policy, sanitized).await
        {
            println!("{:<17} {}", row.name, row.detail);
        }
        return Ok(());
    }
    if let Some(cli::Command::History {
        export: Some(destination),
    }) = &args.command
    {
        history::export_file(&paths.state, destination)?;
        return Ok(());
    }
    let importing = matches!(args.command, Some(cli::Command::ImportConfig { .. }));
    let (mut store, config, warning) =
        config::store::Store::open(path, args.config.is_some() && !importing)?;
    match &args.command {
        Some(cli::Command::Discord { .. }) => {
            return music::discord::test_once(&config.discord).await;
        }
        Some(cli::Command::Lastfm { operation }) => {
            return music::lastfm::cli(*operation, config.lastfm, paths.credentials).await;
        }
        Some(cli::Command::ExportConfig { destination }) => {
            store.export(&config, destination)?;
            return Ok(());
        }
        Some(cli::Command::ImportConfig { source }) => {
            store.import(source)?;
            return Ok(());
        }
        _ => {}
    }
    if matches!(args.command, Some(cli::Command::NowPlaying)) {
        let policy = player::Policy::new(
            &config.general,
            player::discovery::load_choice(&paths.state),
        );
        let state = player::current(&policy)
            .await
            .unwrap_or(player::State::Error);
        println!("{}", waybar(&state));
        return Ok(());
    }
    configure_logging(&paths);
    let mut terminal = terminal::Session::open().context("Could not open the terminal")?;
    app::run(&mut terminal, config, paths, args, store, warning).await
}

fn waybar(state: &player::State) -> serde_json::Value {
    use serde_json::json;
    let Some(snapshot) = state.snapshot() else {
        return json!({"text": "", "tooltip": "No MPRIS player", "class": "disconnected", "percentage": 0});
    };
    let escape = |s: &str| {
        s.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    };
    let status = format!("{:?}", snapshot.playback).to_ascii_lowercase();
    let position = snapshot.position(std::time::Instant::now());
    let percentage = snapshot
        .track
        .duration_us
        .filter(|&duration| duration > 0)
        .map_or(0, |duration| {
            (100 * i128::from(position) / i128::from(duration)) as u8
        });
    let text = if snapshot.track.artist.is_empty() {
        escape(&snapshot.track.title)
    } else {
        format!(
            "{} · {}",
            escape(&snapshot.track.artist),
            escape(&snapshot.track.title)
        )
    };
    json!({ "text": text, "tooltip": format!("{}\n{}\n{}", text, escape(&snapshot.track.album), escape(&snapshot.player)),
        "alt": status, "class": status, "percentage": percentage,
        "title": snapshot.track.title, "artist": snapshot.track.artist, "album": snapshot.track.album, "player": snapshot.player })
}

fn configure_logging(paths: &config::Paths) {
    use std::fs::{self, OpenOptions};
    use std::os::unix::fs::OpenOptionsExt;

    let file = fs::create_dir_all(&paths.state).and_then(|()| {
        let path = paths.state.join("spotty-tui.log");
        if fs::metadata(&path).is_ok_and(|info| info.len() >= 256 * 1024) {
            let _ = fs::rename(&path, paths.state.join("spotty-tui.log.1"));
        }
        OpenOptions::new()
            .create(true)
            .append(true)
            .mode(0o600)
            .open(path)
    });
    if let Ok(file) = file {
        let _ = tracing_subscriber::fmt()
            .with_ansi(false)
            .with_target(false)
            .with_writer(std::sync::Mutex::new(file))
            .with_max_level(tracing::Level::WARN)
            .try_init();
    }
}

use std::{path::Path, process::Stdio, time::Duration};

use tokio::time::timeout;

pub struct Check {
    pub name: &'static str,
    pub detail: String,
}

pub async fn run(
    path: &Path,
    cache: &Path,
    credentials: &Path,
    policy: &crate::player::Policy,
) -> Vec<Check> {
    let mut checks = Vec::new();
    let mut add = |name, detail| checks.push(Check { name, detail });
    add("Version", env!("CARGO_PKG_VERSION").into());
    match crate::player::available(policy).await {
        Ok(players) => {
            add("Session D-Bus", "Reachable".into());
            add(
                "MPRIS",
                if players.is_empty() {
                    "No media players · open Spotify or another MPRIS player".into()
                } else {
                    players
                        .into_iter()
                        .map(|p| {
                            if p.snapshot.is_some() {
                                p.label
                            } else {
                                format!("{} (unavailable)", p.label)
                            }
                        })
                        .collect::<Vec<_>>()
                        .join(", ")
                },
            );
        }
        Err(error) => {
            add(
                "Session D-Bus",
                format!("Unavailable · start this program in your desktop session · {error}"),
            );
            add("MPRIS", "Discovery needs a session bus".into());
        }
    }
    let (protocol, reason) = crate::terminal::graphics_protocol();
    let terminal = std::env::var("TERM").unwrap_or_else(|_| "unset".into());
    let program = std::env::var("TERM_PROGRAM").unwrap_or_else(|_| {
        match terminal.as_str() {
            "xterm-kitty" => "Kitty",
            "xterm-ghostty" => "Ghostty",
            term if term.starts_with("tmux") => "tmux",
            term if term.starts_with("screen") => "GNU Screen",
            _ => "unknown",
        }
        .into()
    });
    add("Terminal", format!("{program} · TERM={terminal}"));
    add("Cover protocol", format!("{protocol:?} · {reason}"));
    if let Ok((columns, rows)) = crossterm::terminal::size() {
        add("Viewport", format!("{columns} × {rows} cells"));
    }
    add(
        "Rendering",
        "Event updates · adaptive progress clock".into(),
    );
    add(
        "MPRIS sync",
        "Signals · periodic recovery · reconnect backoff".into(),
    );
    add(
        "Color output",
        if std::env::var_os("NO_COLOR").is_some_and(|value| !value.is_empty()) {
            "NO_COLOR is set · Crossterm may suppress theme colors".into()
        } else {
            "Enabled · theme renders with RGB colors".into()
        },
    );
    add(
        "Notifications",
        if crate::notifications::available().await {
            "Native D-Bus service reachable".into()
        } else {
            "No native D-Bus notification service".into()
        },
    );
    let (pipewire, pulse) =
        tokio::join!(probe("pw-cli", &["info", "0"]), probe("pactl", &["info"]));
    let backend = match (pipewire, pulse) {
        (true, true) => "PipeWire and PulseAudio-compatible server",
        (true, false) => "PipeWire",
        (false, true) => "PulseAudio-compatible server",
        _ => "No server detected · start PipeWire or PulseAudio",
    };
    add("Audio backend", backend.into());
    add(
        "CAVA",
        if crate::visualizer::executable("cava") {
            "Available on PATH"
        } else {
            "Missing · install CAVA for Bars and Spectrum"
        }
        .into(),
    );
    let path = path.to_owned();
    let cache = cache.to_owned();
    if let Ok((config, cache, integration)) = tokio::task::spawn_blocking(move || {
        let (config, integration) = match crate::config::store::Store::open(path.clone(), false) {
            Ok((_, settings, Some(_))) => (
                format!(
                    "Invalid · {} · repair TOML or save valid settings",
                    path.display()
                ),
                settings,
            ),
            Ok((store, settings, None)) => {
                let status = if store.has_file() {
                    "Valid"
                } else {
                    "Using defaults"
                };
                (format!("{status} · {}", path.display()), settings)
            }
            Err(error) => (
                format!("Cannot read {} · {error}", path.display()),
                crate::config::Config::default(),
            ),
        };
        let nearest = cache.ancestors().find(|path| path.exists());
        let writable =
            nearest.is_some_and(|directory| tempfile::NamedTempFile::new_in(directory).is_ok());
        let cache = if writable {
            format!("Writable · {}", cache.display())
        } else {
            format!("Cannot write · {}", cache.display())
        };
        (config, cache, integration)
    })
    .await
    {
        add("Configuration", config);
        add("Cache", cache);
        add(
            "Lyrics cache",
            format!(
                "Up to {} entries · {} days",
                integration.lyrics.cache_entries, integration.lyrics.cache_days
            ),
        );
        add(
            "Last.fm",
            crate::music::lastfm::credentials_diagnostic(
                credentials.to_owned(),
                integration.lastfm,
            )
            .await,
        );
        add(
            "Discord",
            if !integration.discord.enabled {
                "Disabled"
            } else if integration.discord.configured() {
                "Enabled · application ID configured"
            } else {
                "Enabled · application ID missing"
            }
            .into(),
        );
        if integration.discord.enabled {
            add(
                "Discord IPC",
                crate::music::discord::socket_summary().into(),
            );
        }
    }
    checks
}

async fn probe(command: &str, args: &[&str]) -> bool {
    timeout(
        Duration::from_secs(2),
        crate::music::helper_command(command)
            .args(args)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .status(),
    )
    .await
    .is_ok_and(|result| result.is_ok_and(|status| status.success()))
}

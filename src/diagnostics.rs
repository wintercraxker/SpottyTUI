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
    sanitized: bool,
) -> Vec<Check> {
    let mut checks = Vec::new();
    let mut add = |name, detail| checks.push(Check { name, detail });
    add("Version", env!("CARGO_PKG_VERSION").into());
    add(
        "System",
        format!("{} · {}", std::env::consts::OS, std::env::consts::ARCH),
    );
    add("Installation", installation(sanitized));
    match crate::player::available(policy).await {
        Ok(players) => {
            add("Session D-Bus", "Reachable".into());
            add(
                "MPRIS",
                if players.is_empty() {
                    "No media players · open Spotify or another MPRIS player".into()
                } else if sanitized {
                    format!("{} player(s) detected", players.len())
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
                if sanitized {
                    "Unavailable".into()
                } else {
                    format!("Unavailable · start this program in your desktop session · {error}")
                },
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
    if sanitized {
        let program = match program.to_ascii_lowercase().as_str() {
            "kitty" => "Kitty",
            "vscode" => "VS Code",
            "ghostty" => "Ghostty",
            "tmux" => "tmux",
            "gnu screen" => "GNU Screen",
            _ => "Other",
        };
        add("Terminal", program.into());
        add("Cover protocol", format!("{protocol:?}"));
    } else {
        add("Terminal", format!("{program} · TERM={terminal}"));
        add("Cover protocol", format!("{protocol:?} · {reason}"));
    }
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
    let path_label = move |status: &str, path: &Path| {
        if sanitized {
            status.to_owned()
        } else {
            format!("{status} · {}", path.display())
        }
    };
    let path = path.to_owned();
    let cache = cache.to_owned();
    if let Ok((config, cache, integration)) = tokio::task::spawn_blocking(move || {
        let (config, integration) = match crate::config::store::Store::open(path.clone(), false) {
            Ok((_, settings, Some(_))) => (
                path_label("Invalid · repair TOML or save valid settings", &path),
                settings,
            ),
            Ok((store, settings, None)) => {
                let status = if store.has_file() {
                    "Valid"
                } else {
                    "Using defaults"
                };
                (path_label(status, &path), settings)
            }
            Err(error) => (
                if sanitized {
                    "Cannot read configuration".into()
                } else {
                    format!("Cannot read {} · {error}", path.display())
                },
                crate::config::Config::default(),
            ),
        };
        let nearest = cache.ancestors().find(|path| path.exists());
        let writable =
            nearest.is_some_and(|directory| tempfile::NamedTempFile::new_in(directory).is_ok());
        let cache = if writable {
            path_label("Writable", &cache)
        } else {
            path_label("Cannot write", &cache)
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
            if sanitized {
                if integration.lastfm.enabled {
                    "Enabled".into()
                } else {
                    "Disabled".into()
                }
            } else {
                crate::music::lastfm::credentials_diagnostic(
                    credentials.to_owned(),
                    integration.lastfm,
                )
                .await
            },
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

fn installation(sanitized: bool) -> String {
    let cargo = crate::update::cargo_bin();
    let has_bin = |name| crate::visualizer::executable(name);
    let found = [has_bin("spotty"), has_bin("spotty-tui")];
    if found == [true, true] {
        return "Both commands found on PATH".into();
    }
    if let Some(bin) =
        cargo.filter(|bin| bin.join("spotty").is_file() || bin.join("spotty-tui").is_file())
    {
        if sanitized {
            return "Cargo installation found · check PATH".into();
        }
        return format!(
            "Cargo installation found · check PATH for {}",
            bin.display()
        );
    }
    match found {
        [true, false] => "spotty found · spotty-tui missing from PATH",
        [false, true] => "spotty-tui found · spotty missing from PATH",
        _ => "Neither command found on PATH",
    }
    .into()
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

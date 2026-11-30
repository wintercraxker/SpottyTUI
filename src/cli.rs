use std::path::PathBuf;

use clap::{Parser, Subcommand, ValueEnum};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq, ValueEnum)]
#[serde(rename_all = "kebab-case")]
pub enum View {
    #[default]
    Classic,
    Mini,
    Focus,
    Zen,
    Spectrum,
    CompactBar,
}

impl View {
    pub const ALL: [Self; 6] = [
        Self::Classic,
        Self::Mini,
        Self::Focus,
        Self::Zen,
        Self::Spectrum,
        Self::CompactBar,
    ];

    pub fn has_cover(self) -> bool {
        matches!(
            self,
            Self::Classic | Self::Focus | Self::Spectrum | Self::Mini
        )
    }
}

#[derive(Parser)]
#[command(version, about)]
pub struct Args {
    #[command(subcommand)]
    pub command: Option<Command>,
    /// Start playback view without opening the launcher
    #[arg(long)]
    pub player: bool,
    /// Open Spotty Mini in the current terminal
    #[arg(long, conflicts_with = "view")]
    pub mini: bool,
    /// Select album, terminal, a preset, or a custom theme
    #[arg(long)]
    pub theme: Option<String>,
    /// List available themes and exit
    #[arg(long)]
    pub list_themes: bool,
    /// Override the configured starting view
    #[arg(long, value_enum)]
    pub view: Option<View>,
    /// Read configuration from this TOML file
    #[arg(long, global = true)]
    pub config: Option<PathBuf>,
}

#[derive(Subcommand, Debug)]
pub enum Command {
    /// Test Rich Presence with the running Discord desktop client
    Discord {
        #[arg(value_enum)]
        operation: DiscordOperation,
    },
    /// Authorize Last.fm, inspect setup, clear the session, or fetch charts
    Lastfm {
        #[arg(value_enum)]
        operation: crate::music::lastfm::Operation,
    },
    /// Open the Theme Studio
    Themes,
    /// Open the Layout Studio
    Layouts,
    /// Edit application settings
    Settings,
    /// Open the Keybinding Studio
    Keys,
    /// Configure theme, startup view and basic preferences
    Setup,
    /// Report dependencies, player availability and configuration
    Doctor {
        /// Print a report safe to attach to a public issue
        #[arg(long)]
        sanitized: bool,
    },
    /// Check for an officially published version without installing it
    Update {
        /// Check GitHub Releases, using recent results when available
        #[arg(long, required = true)]
        check: bool,
        /// Include prereleases in the comparison
        #[arg(long)]
        prerelease: bool,
    },
    /// Open the audio visualizer
    Visualizer,
    /// Read synced or plain lyrics for the current track
    Lyrics,
    /// Export the effective configuration to a new file
    ExportConfig { destination: PathBuf },
    /// Validate and import a full TOML configuration
    ImportConfig { source: PathBuf },
    /// Browse or export local listening history
    History {
        #[arg(long)]
        export: Option<PathBuf>,
    },
    /// Output the selected MPRIS player as Waybar-compatible JSON
    NowPlaying,
    /// Generate shell completions
    Completions {
        #[arg(value_enum)]
        shell: clap_complete::Shell,
    },
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum DiscordOperation {
    Test,
}

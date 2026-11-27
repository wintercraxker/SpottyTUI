use std::{collections::HashMap, time::Instant};

use zbus::{OwnedObjectPath, OwnedVariant};

use super::Command;

pub type Properties = HashMap<String, OwnedVariant>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Playback {
    Playing,
    Paused,
    Stopped,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Repeat {
    Off,
    Track,
    Playlist,
}

impl Repeat {
    pub fn next(self) -> Self {
        match self {
            Self::Off => Self::Playlist,
            Self::Playlist => Self::Track,
            Self::Track => Self::Off,
        }
    }

    pub fn mpris(self) -> &'static str {
        match self {
            Self::Off => "None",
            Self::Track => "Track",
            Self::Playlist => "Playlist",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Track {
    pub id: Option<OwnedObjectPath>,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub artwork: Option<String>,
    pub duration_us: Option<i64>,
}

#[derive(Clone, Debug)]
pub struct Snapshot {
    pub player: String,
    pub owner: String,
    pub track: Track,
    pub playback: Playback,
    pub volume: Option<f64>,
    pub shuffle: Option<bool>,
    pub repeat: Option<Repeat>,
    pub position_us: i64,
    pub rate: f64,
    pub sampled_at: Instant,
    can_control: bool,
    can_play: bool,
    can_pause: bool,
    can_next: bool,
    can_previous: bool,
    can_seek: bool,
}

impl Snapshot {
    #[cfg(test)]
    pub fn preview(now: Instant) -> Self {
        Self {
            player: "Preview".into(),
            owner: String::new(),
            track: Track {
                title: "Signal Gardens".into(),
                artist: "Lowlight Assembly".into(),
                album: "After the Rain".into(),
                duration_us: Some(213_000_000),
                ..Track::default()
            },
            playback: Playback::Paused,
            volume: Some(0.72),
            shuffle: None,
            repeat: None,
            position_us: 72_000_000,
            rate: 1.0,
            sampled_at: now,
            can_control: true,
            can_play: true,
            can_pause: true,
            can_next: true,
            can_previous: true,
            can_seek: false,
        }
    }

    pub fn from_properties(player: String, owner: String, mut properties: Properties) -> Self {
        let metadata = properties
            .remove("Metadata")
            .and_then(|value| Properties::try_from(value).ok())
            .unwrap_or_default();
        let track = Track {
            id: metadata
                .get("mpris:trackid")
                .and_then(track_path)
                .filter(|path| path.as_str() != "/org/mpris/MediaPlayer2/TrackList/NoTrack"),
            title: clean(string(&metadata, "xesam:title")),
            artist: metadata
                .get("xesam:artist")
                .and_then(|value| value.try_clone().ok())
                .and_then(|value| Vec::<String>::try_from(value).ok())
                .map(|artists| {
                    artists
                        .iter()
                        .map(|artist| clean(artist))
                        .filter(|artist| !artist.is_empty())
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .unwrap_or_else(|| clean(string(&metadata, "xesam:artist"))),
            album: clean(string(&metadata, "xesam:album")),
            artwork: Some(string(&metadata, "mpris:artUrl"))
                .filter(|url| !url.is_empty() && url.len() <= 8192)
                .map(str::to_owned),
            duration_us: metadata
                .get("mpris:length")
                .and_then(micros)
                .filter(|&us| us > 0),
        };
        let playback = match string(&properties, "PlaybackStatus") {
            "Playing" => Playback::Playing,
            "Paused" => Playback::Paused,
            "Stopped" => Playback::Stopped,
            _ => Playback::Unknown,
        };
        Self {
            player,
            owner,
            track,
            playback,
            volume: number::<f64>(&properties, "Volume").filter(|n| n.is_finite() && *n >= 0.0),
            shuffle: number(&properties, "Shuffle"),
            repeat: match string(&properties, "LoopStatus") {
                "None" => Some(Repeat::Off),
                "Track" => Some(Repeat::Track),
                "Playlist" => Some(Repeat::Playlist),
                _ => None,
            },
            position_us: properties
                .get("Position")
                .and_then(micros)
                .unwrap_or_default(),
            rate: number::<f64>(&properties, "Rate")
                .filter(|rate| rate.is_finite() && *rate != 0.0)
                .unwrap_or(1.0),
            sampled_at: Instant::now(),
            can_control: capability(&properties, "CanControl"),
            can_play: capability(&properties, "CanPlay"),
            can_pause: capability(&properties, "CanPause"),
            can_next: capability(&properties, "CanGoNext"),
            can_previous: capability(&properties, "CanGoPrevious"),
            can_seek: capability(&properties, "CanSeek"),
        }
    }

    /// Sparse property signals carry only changed values. Rebase the local
    /// clock before applying a change to playback state or playback rate.
    pub fn apply_changes(&mut self, changes: Properties) -> bool {
        const KNOWN: [&str; 13] = [
            "Metadata",
            "PlaybackStatus",
            "Volume",
            "Shuffle",
            "LoopStatus",
            "Position",
            "Rate",
            "CanControl",
            "CanPlay",
            "CanPause",
            "CanGoNext",
            "CanGoPrevious",
            "CanSeek",
        ];
        let mask = KNOWN.map(|key| changes.contains_key(key));
        if !mask.iter().any(|present| *present) {
            return false;
        }
        let clock = changes.get("Position").and_then(micros);
        let update = Self::from_properties(String::new(), String::new(), changes);
        let [
            track,
            playback,
            volume,
            shuffle,
            repeat,
            position,
            rate,
            control,
            play,
            pause,
            next,
            previous,
            seek,
        ] = mask;
        if track || playback || rate || position {
            let new_track = track
                && (self.track.id != update.track.id
                    || (self.track.id.is_none() && self.track != update.track));
            self.position_us = clock.unwrap_or_else(|| {
                if new_track {
                    0
                } else {
                    self.position(update.sampled_at)
                }
            });
            self.sampled_at = update.sampled_at;
        }
        if track {
            self.track = update.track;
        }
        if playback {
            self.playback = update.playback;
        }
        if volume {
            self.volume = update.volume;
        }
        if shuffle {
            self.shuffle = update.shuffle;
        }
        if repeat {
            self.repeat = update.repeat;
        }
        if rate {
            self.rate = update.rate;
        }
        if control {
            self.can_control = update.can_control;
        }
        if play {
            self.can_play = update.can_play;
        }
        if pause {
            self.can_pause = update.can_pause;
        }
        if next {
            self.can_next = update.can_next;
        }
        if previous {
            self.can_previous = update.can_previous;
        }
        if seek {
            self.can_seek = update.can_seek;
        }
        true
    }

    pub fn position(&self, now: Instant) -> i64 {
        let elapsed = if self.playback == Playback::Playing {
            (now.saturating_duration_since(self.sampled_at).as_secs_f64() * self.rate * 1_000_000.0)
                as i64
        } else {
            0
        };
        self.position_us
            .saturating_add(elapsed)
            .clamp(0, self.track.duration_us.unwrap_or(i64::MAX))
    }

    pub fn allowed(&self, command: Command) -> bool {
        self.can_control
            && match command {
                Command::Toggle if self.playback == Playback::Playing => self.can_pause,
                Command::Toggle => self.can_play,
                Command::Pause => self.can_pause,
                Command::Next => self.can_next,
                Command::Previous => self.can_previous,
                Command::VolumeUp | Command::VolumeDown | Command::Mute => self.volume.is_some(),
                Command::Shuffle => self.shuffle.is_some(),
                Command::Repeat => self.repeat.is_some(),
                Command::SeekBackward | Command::SeekForward | Command::Jump(_) => {
                    self.can_seek && self.track.id.is_some() && self.track.duration_us.is_some()
                }
            }
    }
}

fn track_path(value: &OwnedVariant) -> Option<OwnedObjectPath> {
    // Spotify encodes valid object paths as strings in Metadata.
    if let Ok(path) = <&str>::try_from(value) {
        return OwnedObjectPath::try_from(path).ok();
    }
    OwnedObjectPath::try_from(value.try_clone().ok()?).ok()
}

fn string<'a>(properties: &'a Properties, key: &str) -> &'a str {
    number(properties, key).unwrap_or_default()
}

fn number<'a, T: TryFrom<&'a OwnedVariant>>(properties: &'a Properties, key: &str) -> Option<T> {
    properties
        .get(key)
        .and_then(|value| T::try_from(value).ok())
}

// Spotify can send an unsigned duration where MPRIS specifies a signed value.
pub fn micros(value: &OwnedVariant) -> Option<i64> {
    i64::try_from(value).ok().or_else(|| {
        u64::try_from(value)
            .ok()
            .and_then(|n| i64::try_from(n).ok())
    })
}

fn capability(properties: &Properties, key: &str) -> bool {
    number(properties, key).unwrap_or(false)
}

pub(super) fn clean(value: &str) -> String {
    value
        .split(|c: char| c.is_control() || c.is_whitespace())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn clocks_pause_and_clamp() {
        let mut snapshot =
            Snapshot::from_properties("Spotify".into(), ":1.9".into(), Properties::new());
        snapshot.position_us = 5_000_000;
        snapshot.track.duration_us = Some(6_000_000);
        snapshot.playback = Playback::Playing;
        let later = snapshot.sampled_at + Duration::from_secs(3);
        assert_eq!(snapshot.position(later), 6_000_000);
        snapshot.playback = Playback::Paused;
        assert_eq!(snapshot.position(later), 5_000_000);
        snapshot.position_us = -1;
        assert_eq!(snapshot.position(later), 0);
        assert!(!snapshot.allowed(Command::SeekForward));
    }

    #[test]
    fn sparse_marks_keep_track_capabilities_and_rebase_the_clock() {
        let mut snapshot = Snapshot::preview(Instant::now() - Duration::from_secs(2));
        snapshot.playback = Playback::Playing;
        let changes = Properties::from([(
            "PlaybackStatus".into(),
            zbus::Variant::from("Paused").try_to_owned().unwrap(),
        )]);
        assert!(snapshot.apply_changes(changes));
        assert_eq!(snapshot.playback, Playback::Paused);
        assert_eq!(snapshot.track.title, "Signal Gardens");
        assert!(snapshot.allowed(Command::Next));
        assert!(snapshot.position_us >= 74_000_000);
        let paused = snapshot.position_us;
        assert_eq!(
            snapshot.position(Instant::now() + Duration::from_secs(2)),
            paused
        );
    }

    #[test]
    fn accepts_spotify_object_path_encoded_as_a_string() {
        let value = zbus::Variant::from("/com/spotify/track/example")
            .try_to_owned()
            .unwrap();
        assert_eq!(
            track_path(&value).unwrap().as_str(),
            "/com/spotify/track/example"
        );
        let value = zbus::Variant::from("spotify:track:example")
            .try_to_owned()
            .unwrap();
        assert!(track_path(&value).is_none());
    }

    #[test]
    fn accepts_spotify_unsigned_microseconds_without_wrapping() {
        assert_eq!(
            micros(&OwnedVariant::from(180_000_000_u64)),
            Some(180_000_000)
        );
        assert_eq!(
            micros(&OwnedVariant::from(180_000_000_i64)),
            Some(180_000_000)
        );
        assert_eq!(micros(&OwnedVariant::from(u64::MAX)), None);
    }

    #[test]
    fn metadata_strips_terminal_controls() {
        assert_eq!(
            clean(" First\nSecond\x1b[31m\u{0085}Last "),
            "First Second [31m Last"
        );
    }
}

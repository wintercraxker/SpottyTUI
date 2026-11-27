pub(crate) mod discovery;
mod metadata;
mod mpris;

pub use discovery::Policy;
pub use metadata::{Playback, Repeat, Snapshot, Track};
pub use mpris::{Available, Request, Worker, available, current};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Toggle,
    Pause,
    Next,
    Previous,
    VolumeUp,
    VolumeDown,
    SeekForward,
    SeekBackward,
    Jump(i64),
    Shuffle,
    Repeat,
    Mute,
}

#[derive(Clone, Debug, Default)]
pub enum State {
    #[default]
    Loading,
    SettingUp,
    Discovering,
    Disconnected,
    Connected(Box<Snapshot>),
    Error,
}

impl State {
    pub fn loading(&self) -> bool {
        matches!(self, Self::Loading | Self::SettingUp | Self::Discovering)
    }

    pub fn snapshot(&self) -> Option<&Snapshot> {
        match self {
            Self::Connected(snapshot) => Some(snapshot),
            _ => None,
        }
    }
}

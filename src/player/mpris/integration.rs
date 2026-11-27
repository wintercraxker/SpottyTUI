//! Exercise the live D-Bus transport on a private session with a test player.
use zbus::{Variant, connection::Builder, object_server::SignalEmitter};

use super::*;
use crate::player::{Playback, Repeat};

const NAME: &str = "org.mpris.MediaPlayer2.spotify.spotty_test";

struct TestPlayer {
    title: &'static str,
    paused: bool,
    volume: f64,
    shuffle: bool,
    repeat: String,
}

#[zbus::interface(name = "org.mpris.MediaPlayer2.Player")]
impl TestPlayer {
    #[zbus(property)]
    fn metadata(&self) -> Properties {
        [
            ("xesam:title", Variant::from(self.title)),
            ("xesam:artist", Variant::from(vec!["First", "Second"])),
            ("mpris:trackid", Variant::from("/track/active")),
            ("mpris:length", Variant::from(60_000_000_u64)),
        ]
        .into_iter()
        .map(|(name, value)| (name.to_owned(), value.try_to_owned().unwrap()))
        .collect()
    }

    #[zbus(property)]
    fn playback_status(&self) -> &str {
        if self.paused { "Paused" } else { "Playing" }
    }

    #[zbus(property)]
    fn volume(&self) -> f64 {
        self.volume
    }

    #[zbus(property)]
    fn set_volume(&mut self, value: f64) {
        self.volume = value;
    }

    #[zbus(property)]
    fn shuffle(&self) -> bool {
        self.shuffle
    }

    #[zbus(property)]
    fn set_shuffle(&mut self, value: bool) {
        self.shuffle = value;
    }

    #[zbus(property)]
    fn loop_status(&self) -> &str {
        &self.repeat
    }

    #[zbus(property)]
    fn set_loop_status(&mut self, value: &str) {
        self.repeat = value.into();
    }

    #[zbus(property)]
    fn can_control(&self) -> bool {
        true
    }
    #[zbus(property)]
    fn can_play(&self) -> bool {
        true
    }
    #[zbus(property)]
    fn can_pause(&self) -> bool {
        true
    }
    #[zbus(property)]
    fn can_seek(&self) -> bool {
        true
    }
    #[zbus(property)]
    fn can_go_next(&self) -> bool {
        true
    }
    #[zbus(property)]
    fn can_go_previous(&self) -> bool {
        true
    }

    async fn play_pause(
        &mut self,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> zbus::fdo::Result<()> {
        self.paused = !self.paused;
        self.playback_status_changed(&emitter)
            .await
            .map_err(|error| zbus::fdo::Error::Failed(error.to_string()))
    }

    async fn pause(
        &mut self,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> zbus::fdo::Result<()> {
        self.paused = true;
        self.playback_status_changed(&emitter)
            .await
            .map_err(|error| zbus::fdo::Error::Failed(error.to_string()))
    }

    async fn next(
        &mut self,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> zbus::fdo::Result<()> {
        self.title = "Second track";
        self.metadata_changed(&emitter)
            .await
            .map_err(|error| zbus::fdo::Error::Failed(error.to_string()))
    }

    async fn previous(
        &mut self,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> zbus::fdo::Result<()> {
        self.title = "First track";
        self.metadata_changed(&emitter)
            .await
            .map_err(|error| zbus::fdo::Error::Failed(error.to_string()))
    }

    async fn set_position(
        &self,
        track: OwnedObjectPath,
        position: i64,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> zbus::fdo::Result<()> {
        assert_eq!(track.as_str(), "/track/active");
        Self::seeked(&emitter, position)
            .await
            .map_err(|error| zbus::fdo::Error::Failed(error.to_string()))
    }

    #[zbus(signal)]
    async fn seeked(emitter: &SignalEmitter<'_>, position: i64) -> zbus::Result<()>;
}

async fn register(name: &str) -> Result<Connection> {
    Ok(Builder::session()
        .serve_at(
            PATH,
            TestPlayer {
                title: "First track",
                paused: false,
                volume: 0.5,
                shuffle: false,
                repeat: "None".into(),
            },
        )
        .name(name)
        .build()
        .await?)
}

async fn until(worker: &mut Worker, predicate: impl Fn(&State) -> bool) -> Result<State> {
    Ok(
        timeout(Duration::from_secs(4), worker.states.wait_for(predicate))
            .await??
            .clone(),
    )
}

async fn control(worker: &Worker, snapshot: &Snapshot, command: Command) -> Result<()> {
    assert!(snapshot.allowed(command));
    worker
        .actions
        .send(Request {
            command,
            owner: snapshot.owner.clone(),
            track: snapshot.track.id.clone(),
        })
        .await?;
    Ok(())
}

#[tokio::test]
#[ignore = "run on a private session with dbus-run-session"]
async fn keeps_an_explicit_player_and_recovers_to_the_highest_priority() -> Result<()> {
    use crate::config::{General, SelectionMode};
    const BROWSER: &str = "org.mpris.MediaPlayer2.brave.instance1";
    const VLC: &str = "org.mpris.MediaPlayer2.vlc";
    let general = General::default();
    let mut worker = Worker::start(Policy::new(&general, None), Controls::default());
    let browser = register(BROWSER).await?;
    let brave = until(&mut worker, |state| {
        state
            .snapshot()
            .is_some_and(|snapshot| snapshot.player == "brave.instance1")
    })
    .await?;
    let owner = &brave.snapshot().unwrap().owner;
    let alternative = register(VLC).await?;
    // Process the lower-priority owner event before checking that the current target stays put.
    tokio::time::sleep(Duration::from_millis(75)).await;
    assert_eq!(&worker.states.borrow().snapshot().unwrap().owner, owner);
    let spotify = register(NAME).await?;
    until(&mut worker, |state| {
        state.snapshot().is_some_and(|s| s.player == "Spotify")
    })
    .await?;
    let manual = General {
        player_selection: SelectionMode::Manual,
        ..general
    };
    worker.configure(
        Policy::new(&manual, None).with_choice(Some(BROWSER.into())),
        Controls::default(),
    );
    until(&mut worker, |state| {
        state.snapshot().is_some_and(|s| s.owner == *owner)
    })
    .await?;
    drop(browser);
    until(&mut worker, |state| matches!(state, State::Disconnected)).await?;
    worker.configure(Policy::new(&manual, None), Controls::default());
    let mut automatic = General {
        excluded_players: vec!["spotify".into()],
        ..manual
    };
    automatic.player_selection = SelectionMode::Automatic;
    worker.configure(Policy::new(&automatic, None), Controls::default());
    until(&mut worker, |state| {
        state.snapshot().is_some_and(|s| s.player == "vlc")
    })
    .await?;
    drop((spotify, alternative));
    Ok(())
}

#[tokio::test]
#[ignore = "run on a private session with dbus-run-session"]
async fn detects_reconnects_and_controls_player_over_dbus() -> Result<()> {
    let mut worker = Worker::start(
        Policy::new(&crate::config::General::default(), None),
        Controls {
            seek_step_seconds: 9,
            ..Controls::default()
        },
    );
    until(&mut worker, |state| matches!(state, State::Disconnected)).await?;
    let player = register(NAME).await?;
    let first = until(&mut worker, |state| state.snapshot().is_some()).await?;
    let first = first.snapshot().context("missing player")?;
    assert_eq!(first.player, "Spotify");
    assert_eq!(first.track.artist, "First, Second");
    assert_eq!(first.track.duration_us, Some(60_000_000));
    control(&worker, first, Command::Pause).await?;
    let paused = until(&mut worker, |state| {
        state
            .snapshot()
            .is_some_and(|s| s.playback == Playback::Paused)
    })
    .await?;
    let paused = paused.snapshot().context("missing player")?;
    control(&worker, paused, Command::Pause).await?;
    control(&worker, paused, Command::Toggle).await?;
    let playing = until(&mut worker, |state| {
        state
            .snapshot()
            .is_some_and(|s| s.playback == Playback::Playing)
    })
    .await?;
    control(
        &worker,
        playing.snapshot().context("missing player")?,
        Command::Pause,
    )
    .await?;
    let paused = until(&mut worker, |state| {
        state
            .snapshot()
            .is_some_and(|s| s.playback == Playback::Paused)
    })
    .await?;
    let paused = paused.snapshot().context("missing player")?;
    let expected_seek = paused.position_us + 9_000_000;
    control(&worker, paused, Command::SeekForward).await?;
    until(&mut worker, |state| {
        state
            .snapshot()
            .is_some_and(|s| s.position_us == expected_seek)
    })
    .await
    .context("configured nine-second seek was not reflected in the snapshot")?;
    control(&worker, paused, Command::Jump(14_500_000)).await?;
    until(&mut worker, |state| {
        state
            .snapshot()
            .is_some_and(|snapshot| snapshot.position_us == 14_500_000)
    })
    .await
    .context("absolute playback marker was not reflected in the snapshot")?;
    control(&worker, paused, Command::VolumeUp).await?;
    until(&mut worker, |state| {
        state.snapshot().is_some_and(|s| s.volume == Some(0.55))
    })
    .await?;
    worker.configure(
        Policy::new(&crate::config::General::default(), None),
        Controls {
            volume_step: 10,
            ..Controls::default()
        },
    );
    control(&worker, paused, Command::VolumeUp).await?;
    let updated = until(&mut worker, |state| {
        state
            .snapshot()
            .and_then(|s| s.volume)
            .is_some_and(|v| (v - 0.65).abs() < 0.0001)
    })
    .await?;
    assert_eq!(updated.snapshot().unwrap().owner, first.owner);
    control(&worker, paused, Command::Shuffle).await?;
    until(&mut worker, |state| {
        state.snapshot().and_then(|s| s.shuffle) == Some(true)
    })
    .await?;
    control(&worker, paused, Command::Repeat).await?;
    until(&mut worker, |state| {
        state.snapshot().and_then(|s| s.repeat) == Some(Repeat::Playlist)
    })
    .await?;
    control(&worker, paused, Command::Mute).await?;
    until(&mut worker, |state| {
        state.snapshot().and_then(|s| s.volume) == Some(0.)
    })
    .await?;
    control(&worker, paused, Command::Mute).await?;
    until(&mut worker, |state| {
        state
            .snapshot()
            .and_then(|s| s.volume)
            .is_some_and(|v| (v - 0.65).abs() < 0.0001)
    })
    .await?;
    let listed = available(&Policy::new(&crate::config::General::default(), None)).await?;
    assert!(
        listed
            .iter()
            .any(|p| p.name == NAME && p.snapshot.is_some())
    );
    control(&worker, paused, Command::Next).await?;
    until(&mut worker, |state| {
        state
            .snapshot()
            .is_some_and(|s| s.track.title == "Second track")
    })
    .await?;
    control(&worker, paused, Command::Previous).await?;
    until(&mut worker, |state| {
        state
            .snapshot()
            .is_some_and(|s| s.track.title == "First track")
    })
    .await?;
    player.release_name(NAME).await?;
    until(&mut worker, |state| matches!(state, State::Disconnected)).await?;
    let replacement = register(NAME).await?;
    let next = until(&mut worker, |state| state.snapshot().is_some()).await?;
    assert_ne!(
        next.snapshot().context("missing replacement")?.owner,
        first.owner
    );
    replacement.release_name(NAME).await?;
    Ok(())
}

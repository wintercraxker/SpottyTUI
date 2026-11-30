use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use futures_util::StreamExt;
use tokio::{
    sync::{mpsc, watch},
    task::JoinHandle,
    time::{sleep, timeout},
};
use zbus::{
    Connection, MatchRule, Message, MessageStream, OwnedObjectPath, OwnedVariant, Proxy,
    fdo::DBusProxy, message::Type,
};

use super::{
    Command, Policy, Snapshot, State, discovery,
    metadata::{Properties, clean, micros},
};

const PATH: &str = "/org/mpris/MediaPlayer2";
const PLAYER: &str = "org.mpris.MediaPlayer2.Player";
const DBUS: &str = "org.freedesktop.DBus";
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";
const CALL_TIMEOUT: Duration = Duration::from_secs(2);
const RECONNECT: Duration = Duration::from_secs(1);
const IDLE_RESYNC: Duration = Duration::from_secs(45);
const RESYNC: Duration = Duration::from_secs(10);
use crate::config::Controls;

pub struct Request {
    pub command: Command,
    pub owner: String,
    pub track: Option<OwnedObjectPath>,
}

pub struct Worker {
    pub actions: mpsc::Sender<Request>,
    pub states: watch::Receiver<State>,
    pub errors: mpsc::Receiver<()>,
    options: watch::Sender<(Policy, Controls)>,
    task: JoinHandle<()>,
}

impl Worker {
    pub fn start(policy: Policy, controls: Controls) -> Self {
        let (actions, mut commands) = mpsc::channel(4);
        let (updates, states) = watch::channel(State::Loading);
        let (errors, error_rx) = mpsc::channel(2);
        let (options, mut settings) = watch::channel((policy, controls));
        let task = tokio::spawn(async move {
            let mut delay = RECONNECT;
            loop {
                let started = Instant::now();
                let result = run_bus(&mut settings, &mut commands, &updates, &errors).await;
                if result.is_ok() {
                    return;
                }
                if !matches!(*updates.borrow(), State::Error) {
                    tracing::warn!("MPRIS session unavailable");
                    updates.send_replace(State::Error);
                }
                while commands.try_recv().is_ok() {}
                if started.elapsed() >= IDLE_RESYNC {
                    delay = RECONNECT;
                }
                sleep(delay).await;
                delay = (delay * 2).min(Duration::from_secs(30));
            }
        });
        Self {
            actions,
            states,
            errors: error_rx,
            options,
            task,
        }
    }
    pub fn configure(&self, policy: Policy, controls: Controls) {
        self.options.send_if_modified(|current| {
            if current.0 == policy && current.1 == controls {
                return false;
            }
            *current = (policy, controls);
            true
        });
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.task.abort();
    }
}

async fn run_bus(
    settings: &mut watch::Receiver<(Policy, Controls)>,
    commands: &mut mpsc::Receiver<Request>,
    updates: &watch::Sender<State>,
    errors: &mpsc::Sender<()>,
) -> Result<()> {
    let (connection, mut owners, mut changes) = timeout(CALL_TIMEOUT, async {
        let connection = Connection::session().await?;
        updates.send_if_modified(|state| {
            if matches!(state, State::Loading) {
                *state = State::SettingUp;
                true
            } else {
                false
            }
        });
        let owner_rule = MatchRule::builder()
            .msg_type(Type::Signal)
            .sender(DBUS)
            .interface(DBUS)
            .member("NameOwnerChanged")
            .build()?;
        let player_rule = MatchRule::builder()
            .msg_type(Type::Signal)
            .path(PATH)
            .build()?;
        let owners =
            MessageStream::for_match_rule(owner_rule, &connection, std::num::NonZeroUsize::new(64))
                .await?;
        let changes = MessageStream::for_match_rule(
            player_rule,
            &connection,
            std::num::NonZeroUsize::new(32),
        )
        .await?;
        Ok::<_, zbus::Error>((connection, owners, changes))
    })
    .await??;
    let bus = DBusProxy::new(&connection).await?;
    updates.send_if_modified(|state| {
        if state.loading() {
            *state = State::Discovering;
            true
        } else {
            false
        }
    });
    let mut policy = settings.borrow_and_update().0.clone();
    let (mut target, mut state) = select_player(&connection, &bus, &policy).await?;
    updates.send_replace(state.clone());
    let mut muted = std::collections::HashMap::<String, f64>::new();
    let refresh = sleep(resync_period(&state));
    tokio::pin!(refresh);
    loop {
        tokio::select! {
            change = settings.changed() => {
                change.context("Player settings channel closed")?;
                let next = settings.borrow_and_update().0.clone();
                if next != policy {
                    policy = next;
                    (target, state) = select_player(&connection, &bus, &policy).await?;
                    updates.send_replace(state.clone());
                }
            }
            signal = owners.next() => {
                let signal = signal.context("D-Bus owner stream closed")??;
                if signal.body().deserialize::<(&str, &str, &str)>().is_ok_and(
                    |(name, _, new_owner)| policy.reacts_to_owner(
                        target.as_ref().map(|target| target.name.as_str()),
                        name, new_owner, state.snapshot().is_some(),
                    ))
                {
                    (target, state) = select_player(&connection, &bus, &policy).await?;
                    updates.send_replace(state.clone());
                }
            }
            signal = changes.next() => {
                let signal = signal.context("MPRIS signal stream closed")??;
                if let Some(active) = &target
                    && let Some(change) = player_change(&signal, &active.owner)
                {
                    let changed = match (change, &mut state) {
                        (Change::Seeked(position), State::Connected(snapshot)) => {
                            snapshot.position_us = position.max(0);
                            snapshot.sampled_at = Instant::now();
                            true
                        }
                        (Change::Properties(properties, invalid), State::Connected(snapshot)) if !invalid => {
                            snapshot.apply_changes(properties)
                        }
                        _ => {
                            state = refresh_player(active, &state).await;
                            true
                        }
                    };
                    if changed {
                        refresh.as_mut().reset(tokio::time::Instant::now() + resync_period(&state));
                        updates.send_replace(state.clone());
                    }
                }
            }
            request = commands.recv() => {
                let Some(request) = request else { return Ok(()) };
                if let (Some(active), Some(snapshot)) = (&target, state.snapshot())
                    && request.owner == active.owner
                    && snapshot.allowed(request.command)
                    && (!matches!(request.command, Command::SeekBackward | Command::SeekForward | Command::Jump(_))
                        || request.track == snapshot.track.id)
                {
                    let controls = settings.borrow().1;
                    let saved = muted.get(&snapshot.owner).copied();
                    let result = timeout(CALL_TIMEOUT, active.command(snapshot, request.command, &controls, saved)).await;
                    if matches!(result, Ok(Ok(()))) {
                        if request.command == Command::Mute {
                            if let Some(volume) = snapshot.volume.filter(|volume| *volume > 0.) {
                                muted.insert(snapshot.owner.clone(), volume);
                            } else { muted.remove(&snapshot.owner); }
                        }
                    } else {
                        tracing::warn!("MPRIS control failed");
                        let _ = errors.try_send(());
                    }
                    state = refresh_player(active, &state).await;
                    updates.send_replace(state.clone());
                }
            }
            _ = &mut refresh => {
                if let Some(active) = &target && state.snapshot().is_some() {
                    state = refresh_player(active, &state).await;
                } else {
                    (target, state) = select_player(&connection, &bus, &policy).await?;
                }
                refresh.as_mut().reset(tokio::time::Instant::now() + resync_period(&state));
                if !matches!((&state, &*updates.borrow()), (State::Disconnected, State::Disconnected) | (State::Error, State::Error)) {
                    updates.send_replace(state.clone());
                }
            }
        }
    }
}

fn resync_period(state: &State) -> Duration {
    if state
        .snapshot()
        .is_some_and(|s| s.playback == super::Playback::Playing)
    {
        RESYNC
    } else {
        IDLE_RESYNC
    }
}

enum Change {
    Properties(Properties, bool),
    Seeked(i64),
}

fn player_change(signal: &Message, owner: &str) -> Option<Change> {
    let header = signal.header();
    if !header
        .sender()
        .is_some_and(|sender| sender.as_str() == owner)
    {
        return None;
    }
    let interface = header.interface().map(|value| value.as_str());
    let member = header.member().map(|value| value.as_str());
    match (interface, member) {
        (Some(PLAYER), Some("Seeked")) => {
            signal.body().deserialize::<i64>().ok().map(Change::Seeked)
        }
        (Some(PROPERTIES), Some("PropertiesChanged")) => signal
            .body()
            .deserialize::<(&str, Properties, Vec<String>)>()
            .ok()
            .filter(|(interface, _, _)| *interface == PLAYER)
            .map(|(_, properties, invalid)| Change::Properties(properties, !invalid.is_empty())),
        _ => None,
    }
}

async fn select_player(
    connection: &Connection,
    bus: &DBusProxy<'_>,
    policy: &Policy,
) -> Result<(Option<Target>, State)> {
    let names = timeout(CALL_TIMEOUT, discovery::candidates(bus, policy, false)).await??;
    let failed = !names.is_empty();
    let mut probes = futures_util::stream::iter(names.into_iter().map(|name| async move {
        timeout(CALL_TIMEOUT, async {
            let owner = bus.get_name_owner(name.inner().clone()).await?.to_string();
            let active = Target::new(connection, name.to_string(), owner).await?;
            let snapshot = active.snapshot(None).await?;
            anyhow::Ok((active, snapshot))
        })
        .await
    }))
    .buffered(4);
    while let Some(result) = probes.next().await {
        if let Ok(Ok((active, snapshot))) = result {
            return Ok((Some(active), State::Connected(Box::new(snapshot))));
        }
    }
    Ok((
        None,
        if failed {
            State::Error
        } else {
            State::Disconnected
        },
    ))
}

async fn refresh_player(active: &Target, old: &State) -> State {
    if let Ok(Ok(snapshot)) = timeout(CALL_TIMEOUT, active.snapshot(old.snapshot())).await {
        State::Connected(Box::new(snapshot))
    } else {
        if !matches!(old, State::Error) {
            tracing::warn!("Could not read MPRIS player properties");
        }
        State::Error
    }
}

fn midpoint(sent: Instant, received: Instant) -> Instant {
    // Estimate when the remote player sampled Position from the round trip.
    sent + received.saturating_duration_since(sent) / 2
}

#[cfg(test)]
#[test]
fn estimates_the_sampling_instant_from_the_observed_round_trip() {
    let sent = Instant::now();
    assert_eq!(
        midpoint(sent, sent + Duration::from_millis(100)),
        sent + Duration::from_millis(50)
    );
    assert_eq!(midpoint(sent, sent), sent);
}

struct Target {
    name: String,
    owner: String,
    label: String,
    player: Proxy<'static>,
    props: Proxy<'static>,
}

impl Target {
    async fn new(connection: &Connection, name: String, owner: String) -> Result<Self> {
        let player = Proxy::new_owned(connection.clone(), owner.clone(), PATH, PLAYER).await?;
        let props = Proxy::new_owned(connection.clone(), owner.clone(), PATH, PROPERTIES).await?;
        let identity = timeout(
            Duration::from_millis(250),
            props.call::<_, _, OwnedVariant>("Get", &("org.mpris.MediaPlayer2", "Identity")),
        )
        .await
        .ok()
        .and_then(Result::ok)
        .and_then(|value| <&str>::try_from(&value).ok().map(clean))
        .filter(|label| !label.is_empty())
        .unwrap_or_else(|| discovery::label(&name));
        Ok(Self {
            name,
            owner,
            label: identity,
            player,
            props,
        })
    }

    async fn snapshot(&self, old: Option<&Snapshot>) -> Result<Snapshot> {
        let sent = Instant::now();
        let mut properties: Properties = self.props.call("GetAll", &(PLAYER,)).await?;
        let mut sampled_at = midpoint(sent, Instant::now());
        anyhow::ensure!(!properties.is_empty(), "Empty MPRIS Player interface");
        let mut has_position = properties.get("Position").and_then(micros).is_some();
        let position_sent = Instant::now();
        if !has_position
            && let Ok(Ok(position)) = timeout(
                Duration::from_millis(250),
                self.props
                    .call::<_, _, OwnedVariant>("Get", &(PLAYER, "Position")),
            )
            .await
            && micros(&position).is_some()
        {
            properties.insert("Position".into(), position);
            has_position = true;
            sampled_at = midpoint(position_sent, Instant::now());
        }
        let mut snapshot =
            Snapshot::from_properties(self.label.clone(), self.owner.clone(), properties);
        snapshot.sampled_at = sampled_at;
        let track = &snapshot.track;
        let same_track = old.filter(|before| {
            before.track.id == track.id
                && before.track.title == track.title
                && before.track.artist == track.artist
                && before.track.album == track.album
        });
        if !has_position {
            snapshot.position_us =
                same_track.map_or(0, |before| before.position(snapshot.sampled_at));
        }
        Ok(snapshot)
    }

    async fn command(
        &self,
        snapshot: &Snapshot,
        command: Command,
        controls: &Controls,
        saved_volume: Option<f64>,
    ) -> Result<()> {
        match command {
            Command::Toggle => self.player.call("PlayPause", &()).await?,
            Command::Pause => self.player.call("Pause", &()).await?,
            Command::Next => self.player.call("Next", &()).await?,
            Command::Previous => self.player.call("Previous", &()).await?,
            Command::VolumeUp | Command::VolumeDown => {
                let step = f64::from(controls.volume_step) / 100.0;
                let delta = if command == Command::VolumeUp {
                    step
                } else {
                    -step
                };
                let volume = snapshot.volume.context("Volume is unavailable")?;
                self.player
                    .set_property("Volume", (volume + delta).clamp(0.0, 1.0))
                    .await?;
            }
            Command::Shuffle => {
                let value = snapshot.shuffle.context("Shuffle is unavailable")?;
                self.player.set_property("Shuffle", !value).await?;
            }
            Command::Repeat => {
                let value = snapshot.repeat.context("Repeat is unavailable")?.next();
                self.player
                    .set_property("LoopStatus", value.mpris())
                    .await?;
            }
            Command::Mute => {
                let volume = snapshot.volume.context("Volume is unavailable")?;
                let value = if volume > 0. {
                    0.
                } else {
                    saved_volume.context("No volume to restore")?
                };
                self.player.set_property("Volume", value).await?;
            }
            Command::SeekForward | Command::SeekBackward | Command::Jump(_) => {
                let step = i64::from(controls.seek_step_seconds) * 1_000_000;
                let current = snapshot.position(Instant::now());
                let position = match command {
                    Command::Jump(target) => target,
                    Command::SeekForward => current.saturating_add(step),
                    _ => current.saturating_sub(step),
                };
                let track = snapshot
                    .track
                    .id
                    .as_ref()
                    .context("Track ID is unavailable")?;
                let duration = snapshot
                    .track
                    .duration_us
                    .context("Track duration is unavailable")?;
                let position = position.clamp(0, duration - 1);
                self.player.call("SetPosition", &(track, position)).await?
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug)]
pub struct Available {
    pub name: String,
    pub label: String,
    pub snapshot: Option<Snapshot>,
}

pub async fn current(policy: &Policy) -> Result<State> {
    timeout(Duration::from_secs(5), async {
        let connection = Connection::session().await?;
        let bus = DBusProxy::new(&connection).await?;
        Ok(select_player(&connection, &bus, policy).await?.1)
    })
    .await?
}

pub async fn available(policy: &Policy) -> Result<Vec<Available>> {
    timeout(Duration::from_secs(5), async {
        let connection = Connection::session().await?;
        let bus = DBusProxy::new(&connection).await?;
        let names = discovery::candidates(&bus, policy, true).await?;
        let players = futures_util::stream::iter(names.into_iter().map(|name| {
            let connection = &connection;
            let bus = &bus;
            async move {
                let label = discovery::label(name.as_str());
                let snapshot = timeout(CALL_TIMEOUT, async {
                    let owner = bus.get_name_owner(name.inner().clone()).await?.to_string();
                    Target::new(connection, name.to_string(), owner)
                        .await?
                        .snapshot(None)
                        .await
                })
                .await
                .ok()
                .and_then(Result::ok);
                let label = snapshot
                    .as_ref()
                    .map_or(label, |snapshot| snapshot.player.clone());
                Available {
                    name: name.to_string(),
                    label,
                    snapshot,
                }
            }
        }))
        .buffered(8)
        .collect()
        .await;
        Ok(players)
    })
    .await?
}

#[cfg(test)]
mod integration;

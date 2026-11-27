use std::{
    env,
    future::pending,
    path::PathBuf,
    time::{Duration, Instant},
};

use anyhow::{Result, anyhow, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{
        UnixStream,
        unix::{OwnedReadHalf, OwnedWriteHalf},
    },
    sync::watch,
    task::JoinHandle,
    time::{sleep, timeout},
};

use crate::player::{Playback, Snapshot};

#[derive(Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct Options {
    pub enabled: bool,
    pub application_id: String,
    pub skip_spotify: bool,
    pub show_title: bool,
    pub show_artist: bool,
    pub show_album: bool,
    pub show_state: bool,
    pub show_timing: bool,
    pub show_cover: bool,
    pub show_when_paused: bool,
    pub brand_asset: String,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            enabled: false,
            application_id: String::new(),
            skip_spotify: false,
            show_title: true,
            show_artist: true,
            show_album: true,
            show_state: true,
            show_timing: true,
            show_cover: false,
            show_when_paused: true,
            brand_asset: String::new(),
        }
    }
}

impl Options {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.application_id.is_empty() || valid_id(&self.application_id),
            "Discord application ID must be a numeric snowflake"
        );
        ensure!(
            self.brand_asset.len() <= 64
                && self
                    .brand_asset
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase()
                        || byte.is_ascii_digit()
                        || matches!(byte, b'_' | b'-')),
            "Discord asset name must be up to 64 lowercase characters"
        );
        Ok(())
    }

    pub fn configured(&self) -> bool {
        valid_id(&self.id())
    }

    fn id(&self) -> String {
        if self.application_id.is_empty() {
            env::var("SPOTTY_DISCORD_APP_ID").unwrap_or_default()
        } else {
            self.application_id.clone()
        }
    }
}

fn valid_id(value: &str) -> bool {
    (16..=20).contains(&value.len()) && value.bytes().all(|byte| byte.is_ascii_digit())
}

fn fields(options: &Options, current: &Snapshot, now: Instant) -> Option<Value> {
    if current.track.title.is_empty()
        || (options.skip_spotify && current.player.eq_ignore_ascii_case("spotify"))
    {
        return None;
    }
    if current.playback != Playback::Playing
        && !(options.show_when_paused && current.playback == Playback::Paused)
    {
        return None;
    }
    let mut activity = json!({"type": 2, "instance": false});
    let trim = |value: &str| {
        value
            .chars()
            .filter(|c| !c.is_control())
            .take(120)
            .collect::<String>()
    };
    if options.show_title {
        activity["details"] = json!(trim(&current.track.title));
    }
    let mut details = Vec::new();
    for (enabled, value) in [
        (options.show_artist, current.track.artist.as_str()),
        (options.show_album, current.track.album.as_str()),
        (
            options.show_state,
            if current.playback == Playback::Paused {
                "Paused"
            } else {
                "Playing"
            },
        ),
    ] {
        if enabled && !value.is_empty() {
            details.push(value);
        }
    }
    if !details.is_empty() {
        activity["state"] = json!(trim(&details.join(" · ")));
    }
    if options.show_timing && current.playback == Playback::Playing && current.rate > 0. {
        let elapsed_ms = (current.position(now) as f64 / current.rate / 1_000.) as i64;
        let start = chrono::Utc::now()
            .timestamp_millis()
            .saturating_sub(elapsed_ms)
            .div_euclid(1_000);
        activity["timestamps"] = json!({"start": start});
        if let Some(duration) = current.track.duration_us {
            activity["timestamps"]["end"] =
                json!(start.saturating_add((duration as f64 / current.rate / 1_000_000.0) as i64));
        }
    }
    if options.show_cover
        && let Some(url) = &current.track.artwork
        && let Ok(parsed) = reqwest::Url::parse(url)
        && parsed.scheme() == "https"
        && parsed.host().is_some()
        && parsed.username().is_empty()
        && parsed.password().is_none()
        && parsed.query().is_none()
        && parsed.fragment().is_none()
        && url.len() <= 256
    {
        activity["assets"] = json!({"large_image": url});
    }
    if !options.brand_asset.is_empty() {
        if activity.get("assets").is_some() {
            activity["assets"]["small_image"] = json!(options.brand_asset);
        } else {
            activity["assets"] = json!({"large_image": options.brand_asset});
        }
    }
    Some(activity)
}

pub struct Discord {
    options: Options,
    change: Option<watch::Sender<Option<Value>>>,
    worker: Option<JoinHandle<()>>,
    state: Option<watch::Receiver<&'static str>>,
    sampled: Option<Instant>,
    timeline: Option<(Instant, i64, f64)>,
    test_until: Option<Instant>,
    spotify_suppressed: bool,
}

impl Discord {
    pub fn new(options: Options) -> Self {
        let mut instance = Self {
            options: Options::default(),
            change: None,
            worker: None,
            state: None,
            sampled: None,
            timeline: None,
            test_until: None,
            spotify_suppressed: false,
        };
        instance.configure(options);
        instance
    }

    pub fn configure(&mut self, options: Options) {
        if self.options == options {
            return;
        }
        self.change = None;
        self.state = None;
        self.sampled = None;
        self.timeline = None;
        self.test_until = None;
        self.spotify_suppressed = false;
        self.options = options;
        if self.options.enabled {
            let (change, updates) = watch::channel(None);
            let (status, state) = watch::channel("Discord connecting");
            let id = self.options.id();
            let previous = self.worker.take();
            self.worker = Some(tokio::spawn(async move {
                if let Some(mut task) = previous
                    && timeout(Duration::from_millis(350), &mut task)
                        .await
                        .is_err()
                {
                    task.abort();
                }
                run(id, updates, status).await;
            }));
            self.change = Some(change);
            self.state = Some(state);
        }
    }

    pub fn sample(&mut self, snapshot: Option<&Snapshot>, now: Instant) {
        let Some(changes) = &self.change else {
            return;
        };
        if self.test_until.is_some_and(|deadline| now < deadline) {
            return;
        }
        if self.test_until.take().is_some() {
            self.sampled = None;
            self.timeline = None;
            changes.send_replace(None);
        }
        self.spotify_suppressed = self.options.skip_spotify
            && snapshot.is_some_and(|snapshot| {
                snapshot.player.eq_ignore_ascii_case("spotify") && !snapshot.track.title.is_empty()
            });
        let sampled = snapshot.map(|snapshot| snapshot.sampled_at);
        if self.sampled == sampled {
            return;
        }
        self.sampled = sampled;
        let timeline = snapshot
            .filter(|player| player.playback == Playback::Playing)
            .map(|player| (now, player.position(now), player.rate));
        let continuous = timeline.zip(self.timeline).is_some_and(
            |((now, position, rate), (then, previous, prior_rate))| {
                let expected = previous
                    + (now.saturating_duration_since(then).as_secs_f64() * prior_rate * 1_000_000.)
                        as i64;
                (rate - prior_rate).abs() <= f64::EPSILON && expected.abs_diff(position) < 400_000
            },
        );
        self.timeline = timeline;
        let mut next = snapshot.and_then(|snapshot| fields(&self.options, snapshot, now));
        changes.send_if_modified(|previous| {
            if continuous && let (Some(before), Some(after)) = (previous.as_ref(), next.as_mut()) {
                let key = "/timestamps/start";
                if let (Some(old), Some(new)) = (
                    before.pointer(key).and_then(Value::as_i64),
                    after.pointer(key).and_then(Value::as_i64),
                ) && old.abs_diff(new) <= 1
                    && before["details"] == after["details"]
                    && before["state"] == after["state"]
                    && before["assets"] == after["assets"]
                    && before["timestamps"]["end"]
                        .as_i64()
                        .zip(after["timestamps"]["end"].as_i64())
                        .is_none_or(|(old, new)| old.abs_diff(new) <= 1)
                {
                    after["timestamps"] = before["timestamps"].clone();
                }
            }
            if *previous == next {
                return false;
            }
            *previous = next;
            true
        });
    }

    pub fn status(&self) -> &'static str {
        let status = self
            .state
            .as_ref()
            .map_or("Discord disabled", |state| *state.borrow());
        if self.spotify_suppressed && self.test_until.is_none() && status == "Discord connected" {
            "Discord connected · Spotify skipped by settings"
        } else {
            status
        }
    }

    pub fn test(&mut self, now: Instant) -> Result<(), &'static str> {
        if !self.options.configured() {
            return Err("Set the Discord application ID first");
        }
        let Some(changes) = &self.change else {
            return Err("Enable Discord presence first");
        };
        self.test_until = Some(now + Duration::from_secs(12));
        changes.send_replace(Some(test_activity()));
        Ok(())
    }

    pub fn test_confirmed(&self) -> bool {
        self.status() == TEST_ACK
    }

    pub fn deadline(&self) -> Option<Instant> {
        self.test_until
    }

    pub async fn changed(&mut self) {
        if let Some(state) = &mut self.state
            && state.changed().await.is_ok()
        {
            return;
        }
        pending::<()>().await;
    }

    pub async fn finish(&mut self) {
        self.change = None;
        if let Some(mut task) = self.worker.take()
            && timeout(Duration::from_millis(450), &mut task)
                .await
                .is_err()
        {
            task.abort();
        }
    }
}

const LIMIT: usize = 256 * 1024;
struct Reader {
    half: OwnedReadHalf,
    pending: Vec<u8>,
}

impl Reader {
    async fn frame(&mut self) -> Result<(u32, Value)> {
        loop {
            if self.pending.len() >= 8 {
                let op = u32::from_le_bytes(self.pending[..4].try_into()?);
                let len = u32::from_le_bytes(self.pending[4..8].try_into()?) as usize;
                ensure!(len <= LIMIT, "Discord frame too large");
                if self.pending.len() >= 8 + len {
                    let value = serde_json::from_slice(&self.pending[8..8 + len])?;
                    self.pending.drain(..8 + len);
                    return Ok((op, value));
                }
            }
            let mut chunk = [0; 4096];
            let n = self.half.read(&mut chunk).await?;
            ensure!(n > 0, "Discord socket disconnected");
            self.pending.extend_from_slice(&chunk[..n]);
        }
    }
}

async fn write(half: &mut OwnedWriteHalf, op: u32, value: &Value) -> Result<()> {
    let payload = serde_json::to_vec(value)?;
    ensure!(payload.len() <= LIMIT, "Discord frame too large");
    half.write_all(&op.to_le_bytes()).await?;
    half.write_all(&(payload.len() as u32).to_le_bytes())
        .await?;
    half.write_all(&payload).await?;
    Ok(())
}

fn socket_dirs() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    for base in ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"]
        .into_iter()
        .filter_map(env::var_os)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .chain([PathBuf::from("/tmp")])
    {
        for suffix in [
            "",
            "app/com.discordapp.Discord",
            "app/com.discordapp.DiscordCanary",
            "app/com.discordapp.DiscordPTB",
            "snap.discord",
            "snap.discord-canary",
        ] {
            let dir = base.join(suffix);
            if !paths.contains(&dir) {
                paths.push(dir);
            }
        }
    }
    paths
}

pub fn socket_summary() -> &'static str {
    use std::os::unix::fs::FileTypeExt;
    for dir in socket_dirs() {
        if (0..10).any(|id| {
            std::fs::metadata(dir.join(format!("discord-ipc-{id}")))
                .is_ok_and(|metadata| metadata.file_type().is_socket())
        }) {
            return if dir.parent().is_some_and(|parent| parent.ends_with("app")) {
                "Flatpak socket found"
            } else if dir
                .file_name()
                .is_some_and(|name| name.to_string_lossy().starts_with("snap.discord"))
            {
                "Snap socket found"
            } else {
                "Desktop socket found"
            };
        }
    }
    "Discord not detected"
}

#[derive(Debug)]
enum IpcError {
    NotDetected,
    Permissions,
    Handshake,
    Rejected(Option<i64>),
    NoAcknowledgement,
}

impl std::fmt::Display for IpcError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Rejected(Some(code)) => write!(f, "Discord rejected the activity (code {code})"),
            other => f.write_str(other.label()),
        }
    }
}
impl std::error::Error for IpcError {}

impl IpcError {
    fn label(&self) -> &'static str {
        match self {
            Self::NotDetected => "Discord not detected",
            Self::Permissions => "Discord connection error · IPC permission denied",
            Self::Handshake => "Discord connection error · handshake rejected",
            Self::Rejected(_) => "Discord rejected the activity",
            Self::NoAcknowledgement => {
                "Discord connection error · activity acknowledgement timed out"
            }
        }
    }
}

async fn connect() -> Result<UnixStream> {
    let mut denied = false;
    for dir in socket_dirs() {
        for id in 0..10 {
            match UnixStream::connect(dir.join(format!("discord-ipc-{id}"))).await {
                Ok(stream) => return Ok(stream),
                Err(error) => denied |= error.kind() == std::io::ErrorKind::PermissionDenied,
            }
        }
    }
    Err(if denied {
        IpcError::Permissions
    } else {
        IpcError::NotDetected
    }
    .into())
}

fn test_activity() -> Value {
    json!({"type": 0, "instance": false, "details": "Spotty TUI Rich Presence test"})
}

const TEST_ACK: &str = "Discord test activity published";

pub async fn test_once(options: &Options) -> Result<()> {
    let id = options.id();
    ensure!(valid_id(&id), "Set the Discord application ID first");
    let (changes, mut updates) = watch::channel(Some(test_activity()));
    let (status, mut state) = watch::channel("Discord connecting");
    let session = connection(&id, &mut updates, &status);
    tokio::pin!(session);
    tokio::select! {
        result = &mut session => return result,
        result = state.wait_for(|value| *value == TEST_ACK) => { result?; }
    }
    println!("Discord acknowledged the test activity. Check the Discord profile for visibility.");
    tokio::select! {
        result = &mut session => return result,
        _ = sleep(Duration::from_secs(8)) => {},
    }
    drop(changes);
    timeout(Duration::from_millis(450), session).await?
}

async fn run(
    application_id: String,
    mut updates: watch::Receiver<Option<Value>>,
    status: watch::Sender<&'static str>,
) {
    if !valid_id(&application_id) {
        status.send_replace("Discord application ID required");
        return;
    }
    let mut delay = Duration::from_secs(2);
    loop {
        if updates.has_changed().is_err() {
            return;
        }
        status.send_replace("Discord connecting");
        let Err(error) = connection(&application_id, &mut updates, &status).await else {
            return;
        };
        if updates.has_changed().is_err() {
            return;
        }
        if matches!(
            *status.borrow(),
            "Discord connected" | "Discord activity published" | TEST_ACK
        ) {
            delay = Duration::from_secs(2);
        }
        let label = error
            .downcast_ref::<IpcError>()
            .map_or("Discord connection error", IpcError::label);
        status.send_replace(label);
        tracing::debug!(%error, "Discord IPC");
        tokio::select! {
            _ = sleep(delay) => {},
            change = updates.changed() => if change.is_err() { return; },
        }
        delay = (delay * 2).min(Duration::from_secs(30));
    }
}

async fn connection(
    id: &str,
    updates: &mut watch::Receiver<Option<Value>>,
    status: &watch::Sender<&'static str>,
) -> Result<()> {
    let stream = timeout(Duration::from_secs(2), connect()).await??;
    serve(id, stream, updates, status).await
}

async fn serve(
    id: &str,
    stream: UnixStream,
    updates: &mut watch::Receiver<Option<Value>>,
    status: &watch::Sender<&'static str>,
) -> Result<()> {
    let (half, mut writer) = stream.into_split();
    let mut reader = Reader {
        half,
        pending: Vec::new(),
    };
    timeout(
        Duration::from_secs(2),
        write(&mut writer, 0, &json!({"v":1,"client_id":id})),
    )
    .await??;
    let (op, ready) = timeout(Duration::from_secs(3), reader.frame()).await??;
    if op != 1 || ready.get("evt").and_then(Value::as_str) != Some("READY") {
        return Err(IpcError::Handshake.into());
    }
    status.send_replace("Discord connected");
    let mut sequence = 0u64;
    let mut previously_published = false;
    loop {
        let activity = updates.borrow_and_update().clone();
        sequence = sequence.wrapping_add(1);
        let nonce = format!("spotty-{}-{sequence}", std::process::id());
        let data = json!({"cmd":"SET_ACTIVITY","args":{"pid":std::process::id(),"activity":activity},"nonce":nonce});
        let publishes = activity.is_some() || previously_published;
        if publishes {
            timeout(Duration::from_secs(2), write(&mut writer, 1, &data)).await??;
            previously_published = activity.is_some();
        }
        let ack = sleep(Duration::from_secs(3));
        tokio::pin!(ack);
        let mut confirmed = !publishes;
        loop {
            tokio::select! {
                changed = updates.changed() => {
                    if changed.is_err() {
                        if previously_published {
                            let _ = timeout(Duration::from_millis(300), clear_activity(&mut writer, &mut reader)).await;
                        }
                        return Ok(());
                    }
                    break;
                }
                _ = &mut ack, if !confirmed => return Err(IpcError::NoAcknowledgement.into()),
                frame = reader.frame() => {
                    let (op, value) = frame?;
                    if op == 3 {
                        timeout(Duration::from_secs(2), write(&mut writer, 4, &value)).await??;
                    } else if op == 2 {
                        return Err(anyhow!("Discord closed the session"));
                    } else if op == 1 && value.get("nonce").and_then(Value::as_str) == Some(nonce.as_str()) {
                        if value.get("evt").and_then(Value::as_str) == Some("ERROR") {
                            return Err(IpcError::Rejected(value.pointer("/data/code").and_then(Value::as_i64)).into());
                        }
                        if value.get("cmd").and_then(Value::as_str) == Some("SET_ACTIVITY") {
                            confirmed = true;
                            let label = match &activity {
                                Some(value) if *value == test_activity() => TEST_ACK,
                                Some(_) => "Discord activity published",
                                None => "Discord connected",
                            };
                            status.send_replace(label);
                        }
                    }
                }
            }
        }
    }
}

async fn clear_activity(writer: &mut OwnedWriteHalf, reader: &mut Reader) -> Result<()> {
    let nonce = "spotty-close";
    let clean = json!({"cmd":"SET_ACTIVITY","args":{"pid":std::process::id(),"activity":null},"nonce":nonce});
    write(writer, 1, &clean).await?;
    loop {
        let (opcode, value) = reader.frame().await?;
        if opcode == 3 {
            write(writer, 4, &value).await?;
        } else if opcode == 1 && value.get("nonce").and_then(Value::as_str) == Some(nonce) {
            ensure!(
                value.get("cmd").and_then(Value::as_str) == Some("SET_ACTIVITY")
                    && value.get("evt").and_then(Value::as_str) != Some("ERROR"),
                "Discord rejected the activity cleanup"
            );
            return Ok(());
        } else if opcode == 2 {
            return Err(anyhow!("Discord closed during activity cleanup"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disabled_options_create_no_channels_or_worker() {
        let client = Discord::new(Options {
            show_cover: true,
            ..Options::default()
        });
        assert!(client.worker.is_none() && client.change.is_none() && client.state.is_none());
    }

    #[tokio::test]
    async fn distinguishes_rejection_from_an_acknowledged_activity() -> Result<()> {
        let (client, peer) = UnixStream::pair()?;
        let (_changes, mut updates) = watch::channel(Some(test_activity()));
        let sender = watch::channel("Discord connecting").0;
        let server = async move {
            let (half, mut writer) = peer.into_split();
            let mut reader = Reader {
                half,
                pending: Vec::new(),
            };
            reader.frame().await?;
            write(&mut writer, 1, &json!({"evt":"READY"})).await?;
            let (_, command) = reader.frame().await?;
            write(&mut writer, 1, &json!({"cmd":"SET_ACTIVITY","evt":"ERROR","nonce":command["nonce"],"data":{"code":4000}})).await
        };
        let (result, sent) = tokio::join!(
            serve("123456789012345678", client, &mut updates, &sender),
            server
        );
        sent?;
        assert!(matches!(
            result.unwrap_err().downcast_ref::<IpcError>(),
            Some(IpcError::Rejected(Some(4000)))
        ));
        assert_ne!(*sender.borrow(), TEST_ACK);
        Ok(())
    }

    #[test]
    fn older_settings_keep_the_id_and_album_art_with_pause_visibility_enabled() -> Result<()> {
        let config = crate::config::Config::parse(
            "[discord]\napplication_id = '123456789012345678'\nshow_cover = true\nshow_layout = true\n",
        )?;
        let now = Instant::now();
        let mut paused = Snapshot::preview(now);
        paused.track.artwork = Some("https://i.scdn.co/image/public-cover".into());
        assert_eq!(config.discord.application_id, "123456789012345678");
        let activity = fields(&config.discord, &paused, now).unwrap();
        assert_eq!(
            activity["assets"]["large_image"],
            paused.track.artwork.as_deref().unwrap()
        );
        assert!(!activity["state"].as_str().unwrap().contains("view"));
        assert!(
            fields(
                &Options {
                    show_when_paused: false,
                    ..config.discord
                },
                &paused,
                now
            )
            .is_none()
        );
        Ok(())
    }

    #[tokio::test]
    async fn publishes_responds_to_ping_and_clears_activity() -> Result<()> {
        let (client, peer) = UnixStream::pair()?;
        let now = Instant::now();
        let mut current = Snapshot::preview(now);
        current.player = "Spotify".into();
        assert!(
            fields(
                &Options {
                    skip_spotify: true,
                    ..Options::default()
                },
                &current,
                now
            )
            .is_none()
        );
        current.player = "Other player".into();
        current.track.artwork = Some("file:///tmp/private-cover.png".into());
        let options = Options {
            show_title: false,
            show_cover: true,
            ..Options::default()
        };
        let (sender, mut updates) = watch::channel(fields(&options, &current, now));
        let (status, state) = watch::channel("starting");
        let server = async move {
            let (half, mut writer) = peer.into_split();
            let mut reader = Reader {
                half,
                pending: Vec::new(),
            };
            let (opcode, handshake) = reader.frame().await?;
            assert_eq!(opcode, 0);
            assert_eq!(handshake["client_id"], "123456789012345678");
            write(&mut writer, 1, &json!({"evt":"READY"})).await?;
            let (opcode, activity) = reader.frame().await?;
            assert_eq!(opcode, 1);
            assert_eq!(activity["cmd"], "SET_ACTIVITY");
            let fields = &activity["args"]["activity"];
            assert_eq!(fields["type"], 2);
            assert!(fields["state"].as_str().unwrap().contains("Paused"));
            assert!(fields.get("details").is_none());
            assert!(fields.get("timestamps").is_none());
            assert!(fields.get("assets").is_none());
            write(
                &mut writer,
                1,
                &json!({"cmd":"SET_ACTIVITY","nonce":activity["nonce"]}),
            )
            .await?;
            let content = json!({"probe":true});
            write(&mut writer, 3, &content).await?;
            assert_eq!(reader.frame().await?, (4, content));
            assert_eq!(*state.borrow(), "Discord activity published");
            drop(sender);
            let (opcode, clear) = reader.frame().await?;
            assert_eq!(opcode, 1);
            assert!(clear["args"]["activity"].is_null());
            write(
                &mut writer,
                1,
                &json!({"cmd":"SET_ACTIVITY","nonce":clear["nonce"]}),
            )
            .await?;
            Ok(())
        };
        timeout(Duration::from_secs(2), async {
            tokio::try_join!(
                serve("123456789012345678", client, &mut updates, &status),
                server
            )
        })
        .await??;
        Ok(())
    }
}

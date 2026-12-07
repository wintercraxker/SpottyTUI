mod account;
mod keyring;
mod storage;
pub(crate) async fn open_project_link(uri: &str) -> bool {
    account::open_browser(uri).await.is_ok()
}
pub use account::{AccountAction, AccountView, Enrollment, SecretField};

use std::{
    collections::{BTreeMap, VecDeque},
    env, fs,
    future::pending,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};

use std::fmt::Write as _;

use anyhow::{Result, anyhow, ensure};
use md5::{Digest, Md5};
use reqwest::{Client, Url};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::{
    sync::{mpsc, watch},
    task::{JoinHandle, JoinSet},
    time::{sleep, sleep_until},
};

use crate::player::{Playback, Snapshot};
use storage::{Error, Vault};

const ENDPOINT: &str = "https://ws.audioscrobbler.com/2.0/";
const QUEUE_LIMIT: usize = 100;
const CHART_TTL: Duration = Duration::from_secs(120);
const CHART_CACHE_LIMIT: u64 = 256 * 1024;

#[derive(Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct Options {
    pub enabled: bool,
    pub storage: Storage,
    pub now_playing: bool,
    pub scrobbling: bool,
    pub persistent_queue: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            enabled: false,
            storage: Storage::Local,
            now_playing: true,
            scrobbling: true,
            persistent_queue: true,
        }
    }
}

#[derive(Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Storage {
    #[default]
    Local,
    SecretService,
}

#[derive(Clone, Copy, Debug, clap::ValueEnum)]
pub enum Operation {
    Auth,
    Status,
    Logout,
    Charts,
}

#[derive(Clone, Deserialize, Serialize)]
struct Session {
    name: String,
    key: String,
}

#[derive(Clone, PartialEq, Eq)]
struct Credentials {
    key: String,
    secret: String,
}

impl Credentials {
    fn from_env() -> Option<std::result::Result<Self, Error>> {
        let key = env::var("SPOTTY_LASTFM_KEY").ok();
        let secret = env::var("SPOTTY_LASTFM_SECRET").ok();
        if key.is_none() && secret.is_none() {
            return None;
        }
        Some((|| {
            let key = key.ok_or(Error::MissingKey)?.trim().to_owned();
            let secret = secret.ok_or(Error::MissingSecret)?.trim().to_owned();
            storage::validate_field(SecretField::Key, &key)?;
            storage::validate_field(SecretField::SharedSecret, &secret)?;
            Ok(Self { key, secret })
        })())
    }
}

fn valid_key(value: &str) -> bool {
    value.len() == 32 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

pub async fn credentials_diagnostic(path: PathBuf, options: Options) -> String {
    if !options.enabled {
        return "Disabled".into();
    }
    let method = match options.storage {
        Storage::Local => "Local file",
        Storage::SecretService => "Secret Service",
    };
    match Vault::new(path).read(options.storage).await {
        Ok(record) => {
            let view = account::view_from_record(&record);
            if view.environment {
                format!(
                    "{method} · API credentials from environment · {}",
                    view.status
                )
            } else {
                let key = if view.stored_key { "set" } else { "missing" };
                let secret = if view.stored_secret { "set" } else { "missing" };
                format!(
                    "{method} · API Key {key} · Shared Secret {secret} · {}",
                    view.status
                )
            }
        }
        Err(error) => format!("{method} · {error}"),
    }
}

async fn credentials_status_from_vault(vault: &Vault, options: Options) -> &'static str {
    if !options.enabled {
        return "Disabled";
    }
    match vault.read(options.storage).await {
        Ok(record) => account::view_from_record(&record).status,
        Err(error) => error.label(),
    }
}

// Last.fm tokens and session keys are opaque. API application credentials
// use a separate hexadecimal validator.
fn valid_opaque_key(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 256
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

#[derive(Debug, PartialEq, Eq)]
enum Failure {
    Transport,
    Http(u16),
    UnexpectedReply(&'static str),
    Service {
        code: u64,
        status: u16,
        label: &'static str,
    },
    Rejected,
}

impl Failure {
    fn service(method: &str, code: u64, status: u16, message: Option<&str>) -> Self {
        let explanation = match code {
            4 if method.eq_ignore_ascii_case("auth.getSession") => {
                "Invalid authentication token · start authorization again"
            }
            4 => "Last.fm authorization required",
            8 => "Last.fm could not complete the request · try again",
            9 => "Invalid session key · authorize the account again",
            10 => "Invalid API Key · check the key in Settings",
            11 | 16 => "Last.fm temporarily unavailable · try again",
            13 => "Invalid method signature · check the API Key and Shared Secret",
            14 => "Token not authorized · approve in the browser and confirm again",
            15 if method.eq_ignore_ascii_case("auth.getSession") => {
                "Expired token · start authorization again"
            }
            26 => "Last.fm API Key suspended",
            29 => "Rate limit exceeded · wait before retrying",
            _ => safe_service_message(message).unwrap_or("Last.fm API error"),
        };
        Self::Service {
            code,
            label: explanation,
            status,
        }
    }

    fn label(&self) -> &'static str {
        match self {
            Self::Transport => "Network error · could not reach Last.fm",
            Self::Http(429) => "Rate limit exceeded · wait before retrying",
            Self::Http(500..=599) => "Last.fm temporarily unavailable · try again",
            Self::Http(_) => "Unexpected HTTP response from Last.fm",
            Self::UnexpectedReply(label) | Self::Service { label, .. } => label,
            Self::Rejected => "Last.fm rejected the scrobble",
        }
    }

    fn needs_attention(&self) -> bool {
        matches!(
            self,
            Self::Service {
                code: 4 | 9 | 10 | 13 | 26,
                ..
            }
        )
    }

    fn retry_scrobble(&self) -> bool {
        matches!(
            self,
            Self::Transport
                | Self::Http(429 | 500..=599)
                | Self::Service {
                    code: 11 | 16 | 29,
                    ..
                }
                | Self::Service {
                    status: 429 | 500..=599,
                    ..
                }
        )
    }

    fn discards_token(&self) -> bool {
        matches!(self, Self::Service { code: 4 | 15, .. })
    }
}

fn safe_service_message(message: Option<&str>) -> Option<&'static str> {
    // A provider error can echo request data. Only display recognized text.
    [
        "Invalid method",
        "Invalid format",
        "Invalid parameters",
        "Invalid resource specified",
        "This service does not exist",
        "This item is not available for streaming",
    ]
    .into_iter()
    .find(|known| {
        message.is_some_and(|message| {
            message
                .trim()
                .trim_end_matches('.')
                .eq_ignore_ascii_case(known)
        })
    })
}

impl std::fmt::Display for Failure {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Service { code, label, .. } => write!(out, "Last.fm {code} · {label}"),
            Self::Http(code) => write!(out, "HTTP {code} · {}", self.label()),
            _ => out.write_str(self.label()),
        }
    }
}
impl std::error::Error for Failure {}

fn parse_reply(
    method: &str,
    status: reqwest::StatusCode,
    data: &[u8],
) -> std::result::Result<Value, Failure> {
    if let Ok(result) = serde_json::from_slice::<Value>(data) {
        if let Some(error) = result.get("error") {
            let code = error.as_u64().or_else(|| error.as_str()?.parse().ok());
            if let Some(code) = code {
                return Err(Failure::service(
                    method,
                    code,
                    status.as_u16(),
                    result.get("message").and_then(Value::as_str),
                ));
            }
        } else if status.is_success() && result.is_object() {
            return Ok(result);
        }
    }
    if !status.is_success() {
        return Err(Failure::Http(status.as_u16()));
    }
    Err(Failure::UnexpectedReply(
        "Last.fm returned an invalid API response",
    ))
}

#[derive(Clone)]
struct Api {
    http: Client,
    credentials: Credentials,
}

impl Api {
    fn new(credentials: Credentials) -> Result<Self> {
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
        let http = Client::builder()
            .timeout(Duration::from_secs(8))
            .connect_timeout(Duration::from_secs(3))
            .redirect(reqwest::redirect::Policy::none())
            .user_agent(concat!("Spotty-TUI/", env!("CARGO_PKG_VERSION")))
            .build()?;
        Ok(Self { http, credentials })
    }

    fn request(
        &self,
        method: &str,
        params: &[(&str, &str)],
        signed: bool,
        write: bool,
    ) -> std::result::Result<reqwest::RequestBuilder, Failure> {
        let mut values: BTreeMap<&str, String> = params
            .iter()
            .map(|&(key, value)| (key, value.to_owned()))
            .collect();
        values.insert("method", method.into());
        values.insert("api_key", self.credentials.key.clone());
        if signed {
            values.insert("api_sig", signature(&values, &self.credentials.secret));
        }
        values.insert("format", "json".into());
        let mut url = Url::parse(ENDPOINT).map_err(|_| Failure::Transport)?;
        url.query_pairs_mut().extend_pairs(values);
        Ok(if write {
            let body = url.query().unwrap_or_default().to_owned();
            url.set_query(None);
            self.http
                .post(url)
                .header(
                    reqwest::header::CONTENT_TYPE,
                    "application/x-www-form-urlencoded",
                )
                .body(body)
        } else {
            self.http.get(url)
        })
    }
    async fn call(
        &self,
        method: &str,
        params: &[(&str, &str)],
        signed: bool,
        write: bool,
    ) -> std::result::Result<Value, Failure> {
        let request = self.request(method, params, signed, write)?;
        let mut answer = request.send().await.map_err(|_| Failure::Transport)?;
        let mut data = Vec::new();
        while let Some(chunk) = answer.chunk().await.map_err(|_| Failure::Transport)? {
            if data.len() + chunk.len() > 512 * 1024 {
                return Err(Failure::UnexpectedReply(
                    "Last.fm response exceeded the size limit",
                ));
            }
            data.extend_from_slice(&chunk);
        }
        parse_reply(method, answer.status(), &data)
    }

    async fn profile(&self, name: &str, period: ChartPeriod) -> Result<Dashboard> {
        let top = [
            ("user", name),
            ("limit", "50"),
            ("period", period.parameter()),
        ];
        let user = [("user", name)];
        let newest = [("user", name), ("limit", "50")];
        let (profile, tracks, artists, albums, recent) = tokio::try_join!(
            self.call("user.getInfo", &user, false, false),
            self.call("user.getTopTracks", &top, false, false),
            self.call("user.getTopArtists", &top, false, false),
            self.call("user.getTopAlbums", &top, false, false),
            self.call("user.getRecentTracks", &newest, false, false),
        )?;
        Ok(Dashboard {
            name: safe_text(
                profile
                    .pointer("/user/name")
                    .and_then(Value::as_str)
                    .unwrap_or(name),
            ),
            totals: number(profile.pointer("/user/playcount")),
            registered: number(profile.pointer("/user/registered/unixtime"))
                .and_then(|value| i64::try_from(value).ok()),
            period,
            updated: chrono::Utc::now().timestamp(),
            weekly: Vec::new(),
            total_pages: [
                result_pages(&tracks, "/toptracks/@attr"),
                result_pages(&artists, "/topartists/@attr"),
                result_pages(&albums, "/topalbums/@attr"),
                result_pages(&recent, "/recenttracks/@attr"),
            ],
            lists: [
                chart_rows(&tracks, "/toptracks/track"),
                chart_rows(&artists, "/topartists/artist"),
                chart_rows(&albums, "/topalbums/album"),
                chart_rows(&recent, "/recenttracks/track"),
            ],
        })
    }

    async fn chart_page(
        &self,
        name: &str,
        period: ChartPeriod,
        section: usize,
        page: u32,
    ) -> Result<ChartPage> {
        let page_number = page.to_string();
        let mut params = vec![("user", name), ("limit", "50"), ("page", &page_number)];
        if section != 3 {
            params.push(("period", period.parameter()));
        }
        let (method, path, meta) = [
            ("user.getTopTracks", "/toptracks/track", "/toptracks/@attr"),
            (
                "user.getTopArtists",
                "/topartists/artist",
                "/topartists/@attr",
            ),
            ("user.getTopAlbums", "/topalbums/album", "/topalbums/@attr"),
            (
                "user.getRecentTracks",
                "/recenttracks/track",
                "/recenttracks/@attr",
            ),
        ][section];
        let data = self.call(method, &params, false, false).await?;
        Ok(ChartPage {
            section,
            page,
            total: result_pages(&data, meta).unwrap_or(page),
            rows: chart_rows(&data, path),
        })
    }

    async fn weekly(&self, name: &str, duration: ChartPeriod) -> Result<Vec<Week>> {
        use futures_util::{StreamExt, TryStreamExt};
        let data = self
            .call("user.getWeeklyChartList", &[("user", name)], false, false)
            .await?;
        let weeks = week_ranges(&data, duration, chrono::Utc::now().timestamp());
        futures_util::stream::iter(weeks.into_iter().map(|(from, to)| async move {
            let start = from.to_string();
            let end = to.to_string();
            let params = [
                ("user", name),
                ("from", start.as_str()),
                ("to", end.as_str()),
            ];
            let data = self
                .call("user.getWeeklyTrackChart", &params, false, false)
                .await?;
            let scrobbles = data
                .pointer("/weeklytrackchart/track")
                .and_then(Value::as_array)
                .and_then(|tracks| {
                    tracks.iter().try_fold(0u64, |sum, track| {
                        sum.checked_add(number(track.get("playcount"))?)
                    })
                });
            Ok::<_, Failure>(Week {
                from,
                to,
                scrobbles,
            })
        }))
        .buffered(2)
        .try_collect()
        .await
        .map_err(Into::into)
    }

    async fn submit(
        &self,
        session: &Session,
        track: &Play,
        is_scrobble: bool,
    ) -> std::result::Result<(), Failure> {
        let duration = track.duration.to_string();
        let timestamp = track.timestamp.to_string();
        let mut params = vec![
            ("artist", track.artist.as_str()),
            ("track", track.title.as_str()),
            ("duration", duration.as_str()),
            ("sk", session.key.as_str()),
        ];
        if !track.album.is_empty() {
            params.push(("album", &track.album));
        }
        let method = if is_scrobble {
            params.push(("timestamp", &timestamp));
            "track.scrobble"
        } else {
            "track.updateNowPlaying"
        };
        let result = self.call(method, &params, true, true).await?;
        if is_scrobble {
            let accepted = result
                .pointer("/scrobbles/@attr/accepted")
                .is_some_and(|value| value.as_u64() == Some(1) || value.as_str() == Some("1"));
            if !accepted {
                return Err(Failure::Rejected);
            }
        }
        Ok(())
    }
}

fn signature(params: &BTreeMap<&str, String>, secret: &str) -> String {
    let mut hash = Md5::new();
    for (&key, value) in params {
        if !matches!(key, "format" | "callback" | "api_sig") {
            hash.update(key);
            hash.update(value);
        }
    }
    hash.update(secret);
    let mut signature = String::with_capacity(32);
    for byte in hash.finalize() {
        let _ = write!(signature, "{byte:02x}");
    }
    signature
}

fn safe_text(value: &str) -> String {
    value
        .chars()
        .filter(|c| !c.is_control())
        .take(120)
        .collect()
}

pub async fn cli(operation: Operation, options: Options, path: PathBuf) -> Result<()> {
    let vault = Vault::new(path);
    if matches!(operation, Operation::Status) {
        println!(
            "Last.fm · {}",
            credentials_status_from_vault(&vault, options).await
        );
        return Ok(());
    }
    if matches!(operation, Operation::Logout) {
        vault.disconnect(options.storage).await?;
        println!("Stored Last.fm credentials and session removed");
        return Ok(());
    }
    ensure!(
        options.enabled,
        "Enable Last.fm in Settings before connecting"
    );
    let record = vault.read(options.storage).await?;
    let credentials = record.credentials()?;
    match operation {
        Operation::Auth => {
            use std::io::IsTerminal;
            ensure!(
                std::io::stdin().is_terminal(),
                "Last.fm authorization needs an interactive terminal"
            );
            let api = Api::new(credentials)?;
            let token = account::open_authorization(&api)
                .await
                .map_err(|error| anyhow!(error.message()))?;
            println!("Approve access in your browser, then press Enter here.");
            let input = tokio::task::spawn_blocking(|| {
                let mut text = String::new();
                std::io::stdin().read_line(&mut text)
            })
            .await??;
            ensure!(input > 0, "Last.fm authorization cancelled");
            let session = account::complete_authorization(&api, &token).await?;
            let name = safe_text(&session.name);
            account::save_session(&vault, options.storage, api.credentials, session).await?;
            println!("Last.fm connected as {name}");
        }
        Operation::Charts => {
            let session = record.session(&credentials)?;
            let dashboard = Api::new(credentials)?
                .profile(&session.name, ChartPeriod::Overall)
                .await?;
            let lists = dashboard.lists.map(|rows| {
                rows.into_iter()
                    .take(10)
                    .map(|row| {
                        let count = row.count.map(|value| value.to_string()).unwrap_or_default();
                        [row.name, row.artist, count]
                            .into_iter()
                            .filter(|part| !part.is_empty())
                            .collect::<Vec<_>>()
                            .join(" · ")
                    })
                    .collect::<Vec<_>>()
            });
            let output = serde_json::json!({
                "name": dashboard.name,
                "totals": dashboard.totals.map_or_else(|| "—".into(), |value| value.to_string()),
                "lists": lists,
            });
            println!("{}", serde_json::to_string_pretty(&output)?);
        }
        Operation::Status | Operation::Logout => unreachable!(),
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
pub enum ChartPeriod {
    Week,
    Month,
    Quarter,
    HalfYear,
    Year,
    #[default]
    Overall,
}

impl ChartPeriod {
    pub(crate) const PERIODS: [(Self, &'static str, &'static str); 6] = [
        (Self::Week, "7day", "7 days"),
        (Self::Month, "1month", "1 month"),
        (Self::Quarter, "3month", "3 months"),
        (Self::HalfYear, "6month", "6 months"),
        (Self::Year, "12month", "12 months"),
        (Self::Overall, "overall", "Overall"),
    ];

    #[cfg(test)]
    pub fn next(self) -> Self {
        Self::PERIODS[(self as usize + 1) % Self::PERIODS.len()].0
    }

    fn parameter(self) -> &'static str {
        Self::PERIODS[self as usize].1
    }

    pub fn label(self) -> &'static str {
        Self::PERIODS[self as usize].2
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ChartRow {
    pub name: String,
    pub artist: String,
    pub album: String,
    pub count: Option<u64>,
    pub timestamp: Option<i64>,
    pub now_playing: bool,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct Dashboard {
    pub name: String,
    pub totals: Option<u64>,
    pub registered: Option<i64>,
    pub period: ChartPeriod,
    pub updated: i64,
    pub lists: [Vec<ChartRow>; 4],
    #[serde(default)]
    pub total_pages: [Option<u32>; 4],
    #[serde(default)]
    pub weekly: Vec<Week>,
}

#[derive(Clone)]
pub struct ChartPage {
    pub section: usize,
    pub page: u32,
    pub total: u32,
    pub rows: Vec<ChartRow>,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct Week {
    pub from: i64,
    pub to: i64,
    pub scrobbles: Option<u64>,
}

fn result_pages(value: &Value, path: &str) -> Option<u32> {
    u32::try_from(number(value.pointer(path)?.get("totalPages"))?)
        .ok()
        .filter(|count| *count > 0)
}

fn week_ranges(data: &Value, period: ChartPeriod, now: i64) -> Vec<(i64, i64)> {
    let days = match period {
        ChartPeriod::Week => 7,
        ChartPeriod::Month => 30,
        ChartPeriod::Quarter => 90,
        ChartPeriod::HalfYear => 180,
        ChartPeriod::Year => 365,
        ChartPeriod::Overall => i64::MAX / 86_400,
    };
    let earliest = now.saturating_sub(days * 86_400);
    let mut weeks: Vec<_> = data
        .pointer("/weeklychartlist/chart")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|item| {
            let from = i64::try_from(number(item.get("from"))?).ok()?;
            let to = i64::try_from(number(item.get("to"))?).ok()?;
            (from < to && to <= now && to > earliest).then_some((from, to))
        })
        .collect();
    weeks.sort_unstable();
    weeks.dedup();
    weeks.into_iter().rev().take(8).rev().collect()
}

fn number(input: Option<&Value>) -> Option<u64> {
    let input = input?;
    input.as_u64().or_else(|| input.as_str()?.parse().ok())
}

fn chart_rows(data: &Value, path: &str) -> Vec<ChartRow> {
    data.pointer(path)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .take(50)
        .filter_map(|item| {
            let name = safe_text(item.get("name")?.as_str()?);
            if name.trim().is_empty() {
                return None;
            }
            let text = |paths: &[&str]| {
                paths
                    .iter()
                    .find_map(|path| item.pointer(path)?.as_str())
                    .map(safe_text)
                    .unwrap_or_default()
            };
            let flag = item.pointer("/@attr/nowplaying");
            let now_playing = flag.is_some_and(|value| {
                value.as_bool() == Some(true) || value.as_str() == Some("true")
            });
            Some(ChartRow {
                name,
                artist: text(&["/artist/name", "/artist/#text"]),
                album: text(&["/album/#text", "/album/name"]),
                count: number(item.get("playcount")).filter(|_| !now_playing),
                timestamp: number(item.pointer("/date/uts"))
                    .and_then(|value| i64::try_from(value).ok())
                    .filter(|_| !now_playing),
                now_playing,
            })
        })
        .collect()
}

#[derive(Clone)]
pub struct Status {
    pub label: String,
    pub problem: Option<&'static str>,
    ready: bool,
    pub dashboard: Option<Dashboard>,
    pub chart_label: String,
    pub chart_page: Option<ChartPage>,
    pub queued: usize,
    pub last_confirmed: Option<chrono::DateTime<chrono::Utc>>,
}

#[derive(Clone, PartialEq, Eq, Deserialize, Serialize)]
struct Play {
    title: String,
    artist: String,
    album: String,
    duration: u64,
    timestamp: i64,
}

impl Play {
    fn from(snapshot: &Snapshot) -> Self {
        Self {
            title: snapshot.track.title.clone(),
            artist: snapshot.track.artist.clone(),
            album: snapshot.track.album.clone(),
            duration: snapshot.track.duration_us.unwrap_or_default().max(0) as u64 / 1_000_000,
            timestamp: chrono::Utc::now().timestamp(),
        }
    }
}

enum Job {
    Now(Play),
    Scrobble(Play),
    Charts(Option<ChartPeriod>, bool),
    ChartPage(ChartPeriod, usize, u32),
    Weekly(ChartPeriod),
}

#[derive(Default)]
struct Clock {
    track: Option<Current>,
}

struct Current {
    identity: (String, crate::player::Track),
    play: Play,
    heard_us: i64,
    started: bool,
    submitted: bool,
    previous: Option<(Instant, i64, bool, f64)>,
}

impl Clock {
    fn sample(
        &mut self,
        snapshot: Option<&Snapshot>,
        now: Instant,
        out: &mpsc::Sender<Job>,
        options: Options,
    ) {
        let Some(snapshot) =
            snapshot.filter(|s| !s.track.title.is_empty() && !s.track.artist.is_empty())
        else {
            if let Some(track) = &mut self.track {
                track.previous = None;
            }
            return;
        };
        if self.track.as_ref().is_none_or(|track| {
            let (player, old) = &track.identity;
            *player != snapshot.player
                || old.id != snapshot.track.id
                || old.title != snapshot.track.title
                || old.artist != snapshot.track.artist
                || old.album != snapshot.track.album
        }) {
            self.track = Some(Current {
                identity: (snapshot.player.clone(), snapshot.track.clone()),
                play: Play::from(snapshot),
                heard_us: 0,
                started: false,
                submitted: false,
                previous: None,
            });
        }
        let track = self.track.as_mut().expect("track installed");
        let playing = snapshot.playback == Playback::Playing;
        let position = snapshot.position(now);
        if playing && !track.started {
            track.play.timestamp = chrono::Utc::now().timestamp();
            track.started =
                !options.now_playing || out.try_send(Job::Now(track.play.clone())).is_ok();
        }
        if let Some((before, previous, was_playing, rate)) = track.previous
            && was_playing
            && rate > 0.
        {
            let elapsed = now
                .saturating_duration_since(before)
                .as_micros()
                .min(5_000_000) as i64;
            let advanced = position.saturating_sub(previous);
            if advanced > 0 && advanced as f64 <= elapsed as f64 * rate + 750_000. {
                track.heard_us = track
                    .heard_us
                    .saturating_add(((advanced as f64 / rate) as i64).min(elapsed));
            }
        }
        track.previous = Some((now, position, playing, snapshot.rate));
        let duration = snapshot.track.duration_us.unwrap_or_default();
        if options.scrobbling
            && !track.submitted
            && duration > 30_000_000
            && track.heard_us >= (duration / 2).min(240_000_000)
        {
            track.play.duration = duration as u64 / 1_000_000;
            track.submitted = out.try_send(Job::Scrobble(track.play.clone())).is_ok();
        }
    }
}

pub struct LastFm {
    options: Options,
    directory: PathBuf,
    vault: Vault,
    worker: Option<JoinHandle<()>>,
    sender: Option<mpsc::Sender<Job>>,
    state: Option<watch::Receiver<Status>>,
    clock: Clock,
}

impl LastFm {
    pub fn new(directory: PathBuf, credentials: PathBuf, options: Options) -> Self {
        let mut client = Self {
            options: Options::default(),
            directory,
            vault: Vault::new(credentials),
            worker: None,
            sender: None,
            state: None,
            clock: Clock::default(),
        };
        client.configure(options);
        client
    }

    pub fn configure(&mut self, options: Options) {
        if options == self.options {
            return;
        }
        let clock =
            (self.options.enabled && options.enabled && self.options.storage == options.storage)
                .then(|| std::mem::take(&mut self.clock));
        self.stop();
        if let Some(clock) = clock {
            self.clock = clock;
        }
        self.options = options;
        self.start_worker();
    }

    fn start_worker(&mut self) {
        if self.options.enabled {
            let (sender, jobs) = mpsc::channel(32);
            let (send, state) = watch::channel(Status {
                label: "Checking Last.fm authorization…".into(),
                problem: None,
                ready: false,
                dashboard: None,
                chart_label: String::new(),
                chart_page: None,
                queued: 0,
                last_confirmed: None,
            });
            let directory = self.directory.clone();
            self.worker = Some(tokio::spawn(run(
                directory,
                self.vault.clone(),
                self.options,
                jobs,
                send,
            )));
            self.sender = Some(sender);
            self.state = Some(state);
        }
    }

    fn stop(&mut self) {
        if let Some(task) = self.worker.take() {
            task.abort();
        }
        self.sender = None;
        self.state = None;
        self.clock = Clock::default();
    }

    pub fn reload_account(&mut self) {
        self.stop();
        self.start_worker();
    }

    fn active(&self) -> bool {
        self.sender.as_ref().is_some_and(|queue| !queue.is_closed())
            && self
                .state
                .as_ref()
                .is_some_and(|state| state.borrow().ready)
    }

    pub fn tracking(&self) -> bool {
        self.options.scrobbling && self.active()
    }

    pub fn status(&self) -> Option<Status> {
        self.state.as_ref().map(|state| state.borrow().clone())
    }

    pub async fn changed(&mut self) {
        if let Some(state) = &mut self.state
            && state.changed().await.is_ok()
        {
            return;
        }
        pending::<()>().await;
    }

    pub fn charts(&self, period: Option<ChartPeriod>, refresh: bool) {
        if let Some(queue) = &self.sender {
            let _ = queue.try_send(Job::Charts(period, refresh));
        }
    }

    pub fn chart_page(&self, period: ChartPeriod, section: usize, page: u32) {
        if let Some(queue) = &self.sender {
            let _ = queue.try_send(Job::ChartPage(period, section, page));
        }
    }

    pub fn weekly(&self, period: ChartPeriod) {
        if let Some(queue) = &self.sender {
            let _ = queue.try_send(Job::Weekly(period));
        }
    }

    pub fn sample(&mut self, snapshot: Option<&Snapshot>, now: Instant) {
        if self.active()
            && let Some(queue) = &self.sender
        {
            self.clock.sample(snapshot, now, queue, self.options);
        }
    }
}

impl Drop for LastFm {
    fn drop(&mut self) {
        self.stop();
    }
}

#[derive(Deserialize, Serialize)]
struct CachedChart {
    account: String,
    data: Dashboard,
}

fn chart_path(directory: &Path, period: ChartPeriod) -> PathBuf {
    directory.join(format!("charts-v1-{}.json", period.parameter()))
}

fn read_chart(path: &Path, account: &str, period: ChartPeriod) -> Option<Dashboard> {
    let mut bytes = Vec::new();
    fs::File::open(path)
        .ok()?
        .take(CHART_CACHE_LIMIT + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 > CHART_CACHE_LIMIT {
        return None;
    }
    let cached: CachedChart = serde_json::from_slice(&bytes).ok()?;
    (cached.account == account && cached.data.period == period).then_some(cached.data)
}

fn save_chart(path: &Path, cached: CachedChart) -> Result<()> {
    let data = serde_json::to_vec(&cached)?;
    ensure!(
        data.len() as u64 <= CHART_CACHE_LIMIT,
        "Last.fm chart cache entry exceeds limit"
    );
    let directory = path
        .parent()
        .ok_or_else(|| anyhow!("Missing chart cache directory"))?;
    fs::create_dir_all(directory)?;
    let mut file = tempfile::NamedTempFile::new_in(directory)?;
    file.write_all(&data)?;
    file.persist(path)?;
    Ok(())
}

fn fetch_charts(
    tasks: &mut JoinSet<(ChartPeriod, Result<Dashboard>)>,
    api: &Api,
    name: &str,
    period: ChartPeriod,
) {
    let api = api.clone();
    let name = name.to_owned();
    tasks.spawn(async move { (period, api.profile(&name, period).await) });
}

fn chart_rate_limited(error: &anyhow::Error) -> bool {
    error.downcast_ref::<Failure>().is_some_and(|failure| {
        matches!(
            failure,
            Failure::Service { code: 29, .. } | Failure::Http(429)
        )
    })
}

async fn chart_deadline(deadline: Option<Instant>) {
    if let Some(deadline) = deadline {
        sleep_until(deadline.into()).await;
    } else {
        pending::<()>().await;
    }
}

async fn run(
    directory: PathBuf,
    vault: Vault,
    options: Options,
    mut jobs: mpsc::Receiver<Job>,
    state: watch::Sender<Status>,
) {
    let update = |label: &str| {
        state.send_modify(|status| status.label = label.to_owned());
    };
    let problem = |error: &Failure| {
        state.send_modify(|status| {
            status.label = error.to_string();
            status.problem = Some(error.label());
        });
    };
    let setup = async {
        let record = vault.read(options.storage).await?;
        let credentials = record.credentials()?;
        let session = record.session(&credentials)?;
        let api = Api::new(credentials)?;
        Ok::<_, anyhow::Error>((api, session))
    }
    .await;
    let (api, session) = match setup {
        Ok(value) => value,
        Err(error) => {
            update(&error.to_string());
            return;
        }
    };
    let account =
        crate::artwork::checksum(format!("{}:{}", api.credentials.key, session.name).as_bytes());
    let directory = directory.join("lastfm");
    let file = directory.join(format!("{account}.json"));
    let listener = crate::artwork::checksum(session.name.to_ascii_lowercase().as_bytes());
    let lease = directory.join(format!("{listener}.lock"));
    let lease = loop {
        let path = lease.clone();
        match tokio::task::spawn_blocking(move || storage::lock_file(&path)).await {
            Ok(Ok(file)) => break Arc::new(file),
            Ok(Err(Error::Busy)) => {
                state.send_if_modified(|status| {
                    let message = "Last.fm playback is active in another Spotty instance";
                    if status.problem == Some(message) {
                        return false;
                    }
                    status.problem = Some(message);
                    status.label = message.into();
                    true
                });
                sleep(Duration::from_secs(2)).await;
            }
            _ => {
                update("Unable to lock private Last.fm playback state");
                return;
            }
        }
    };
    let mut queued = if options.persistent_queue {
        let file = file.clone();
        tokio::task::spawn_blocking(move || load_queue(&file))
            .await
            .unwrap_or_default()
    } else {
        VecDeque::new()
    };
    state.send_modify(|status| {
        status.ready = true;
        status.queued = queued.len();
        status.problem = None;
        status.label = format!("Last.fm connected · {} pending", queued.len());
    });
    let mut next = Instant::now();
    let mut charts = JoinSet::new();
    let mut pages = JoinSet::new();
    let mut weekly = JoinSet::new();
    let mut page_cache = BTreeMap::<(ChartPeriod, usize, u32), (Instant, ChartPage)>::new();
    let mut weekly_cache = BTreeMap::<ChartPeriod, (Instant, Vec<Week>)>::new();
    let mut selected_period = None;
    let mut in_flight = None;
    let mut cache = BTreeMap::<ChartPeriod, Option<Dashboard>>::new();
    let mut chart_requests = BTreeMap::<ChartPeriod, Instant>::new();
    let mut chart_backoff = None;
    let mut refresh_at = None;
    let mut delay = Duration::from_secs(5);
    loop {
        let retry = async {
            if !options.scrobbling || queued.is_empty() {
                pending::<()>().await;
            } else {
                sleep_until(next.into()).await;
            }
        };
        tokio::select! {
            job = jobs.recv() => match job {
                None => break,
                Some(Job::Now(track)) if chrono::Utc::now().timestamp().saturating_sub(track.timestamp) <= 30 => {
                    if let Err(error) = api.submit(&session, &track, false).await {
                        problem(&error);
                        if error.needs_attention() { break; }
                    } else {
                        state.send_if_modified(|status| status.problem.take().is_some());
                    }
                }
                Some(Job::Now(_)) => {}
                Some(Job::Charts(period, refresh)) => {
                    if period != selected_period {
                        charts = JoinSet::new();
                        pages = JoinSet::new();
                        weekly = JoinSet::new();
                        state.send_modify(|status| status.chart_page = None);
                        in_flight = None;
                    }
                    selected_period = period;
                    if let Some(period) = period {
                        if let std::collections::btree_map::Entry::Vacant(slot) = cache.entry(period) {
                            let path = chart_path(&directory, period);
                            let account = account.clone();
                            let stored = tokio::task::spawn_blocking(move || read_chart(&path, &account, period))
                                .await.ok().flatten();
                            slot.insert(stored);
                        }
                        let cached = cache.get(&period).and_then(Option::as_ref);
                        let fresh = cached.is_some_and(|data| {
                            (0..CHART_TTL.as_secs() as i64)
                                .contains(&chrono::Utc::now().timestamp().saturating_sub(data.updated))
                        });
                        state.send_modify(|status| {
                            status.dashboard = cached.cloned();
                            status.chart_label = if fresh && !refresh {
                                "Showing cached Last.fm charts"
                            } else if cached.is_some() {
                                "Refreshing Last.fm charts · showing cached data"
                            } else {
                                "Loading Last.fm charts…"
                            }.into();
                        });
                        if in_flight.is_none() && (refresh || !fresh) {
                            if chart_backoff.is_some_and(|until| Instant::now() < until) {
                                state.send_modify(|status| status.chart_label = "Last.fm is rate limiting requests · try again shortly".into());
                            } else if chart_requests.get(&period).is_none_or(|at| at.elapsed() >= Duration::from_secs(5)) {
                                chart_requests.insert(period, Instant::now());
                                fetch_charts(&mut charts, &api, &session.name, period);
                                in_flight = Some(period);
                            } else {
                                state.send_modify(|status| status.chart_label = "Last.fm was contacted recently · wait before refreshing".into());
                            }
                        }
                        refresh_at = Some(Instant::now() + CHART_TTL);
                    } else {
                        refresh_at = None;
                    }
                }
                Some(Job::ChartPage(period, section, page)) if Some(period) == selected_period => {
                    pages = JoinSet::new();
                    if page == 1 {
                        state.send_modify(|status| {
                            status.chart_page = None;
                            status.chart_label = "Last.fm charts ready".into();
                        });
                    } else if let Some((time, chart)) = page_cache.get(&(period, section, page))
                        && time.elapsed() < CHART_TTL
                    {
                        state.send_modify(|status| {
                            status.chart_page = Some(chart.clone());
                            status.chart_label = "Showing cached page".into();
                        });
                    } else if chart_backoff.is_some_and(|until| Instant::now() < until) {
                        state.send_modify(|status| status.chart_label = "Last.fm is rate limiting requests".into());
                    } else {
                        let api = api.clone();
                        let name = session.name.clone();
                        pages.spawn(async move { (period, api.chart_page(&name, period, section, page).await) });
                        state.send_modify(|status| status.chart_label = "Loading page…".into());
                    }
                }
                Some(Job::Weekly(period)) if Some(period) == selected_period => {
                    if let Some((time, weeks)) = weekly_cache.get(&period)
                        && time.elapsed() < CHART_TTL
                    {
                        state.send_modify(|status| {
                            if let Some(chart) = &mut status.dashboard { chart.weekly.clone_from(weeks); }
                            status.chart_label = "Showing cached weekly charts".into();
                        });
                    } else if weekly.is_empty() && chart_backoff.is_none_or(|until| Instant::now() >= until) {
                        let api = api.clone();
                        let name = session.name.clone();
                        weekly.spawn(async move { (period, api.weekly(&name, period).await) });
                        state.send_modify(|status| status.chart_label = "Loading weekly charts…".into());
                    }
                }
                Some(Job::ChartPage(..) | Job::Weekly(_)) => {}
                Some(Job::Scrobble(track)) => {
                    if queued.len() == QUEUE_LIMIT { queued.pop_front(); }
                    if !queued.contains(&track) { queued.push_back(track); }
                    persist_queue(options, &file, &queued, &lease).await;
                    state.send_modify(|status| {
                        status.queued = queued.len();
                        status.label = format!("Last.fm · {} pending", status.queued);
                    });
                }
            },
            response = pages.join_next(), if !pages.is_empty() => {
                if let Some(Ok((period, result))) = response && Some(period) == selected_period {
                    match result {
                        Ok(chart) => {
                            if page_cache.len() >= 16 {
                                page_cache.retain(|_, (at, _)| at.elapsed() < CHART_TTL);
                                if page_cache.len() >= 16 { page_cache.pop_first(); }
                            }
                            page_cache.insert((period, chart.section, chart.page), (Instant::now(), chart.clone()));
                            state.send_modify(|status| {
                                status.chart_page = Some(chart);
                                status.chart_label = "Last.fm charts ready".into();
                            });
                        }
                        Err(error) => {
                            if chart_rate_limited(&error) { chart_backoff = Some(Instant::now() + Duration::from_secs(60)); }
                            state.send_modify(|status| {
                                status.chart_label = if status.dashboard.is_some() {
                                    format!("{error} · showing cached data")
                                } else {
                                    error.to_string()
                                };
                            });
                        }
                    }
                }
            }
            response = weekly.join_next(), if !weekly.is_empty() => {
                if let Some(Ok((period, result))) = response && Some(period) == selected_period {
                    match result {
                        Ok(weeks) => {
                            weekly_cache.insert(period, (Instant::now(), weeks.clone()));
                            if let Some(Some(dashboard)) = cache.get_mut(&period) {
                                dashboard.weekly.clone_from(&weeks);
                                let path = chart_path(&directory, period);
                                let stored = CachedChart { account: account.clone(), data: dashboard.clone() };
                                let _ = tokio::task::spawn_blocking(move || save_chart(&path, stored)).await;
                            }
                            state.send_modify(|status| {
                                if let Some(chart) = &mut status.dashboard { chart.weekly = weeks; }
                                status.chart_label = "Last.fm weekly charts ready".into();
                            });
                        }
                        Err(error) => {
                            if chart_rate_limited(&error) { chart_backoff = Some(Instant::now() + Duration::from_secs(60)); }
                            state.send_modify(|status| {
                                status.chart_label = if status.dashboard.is_some() {
                                    format!("{error} · showing cached data")
                                } else {
                                    error.to_string()
                                };
                            });
                        }
                    }
                }
            }
            response = charts.join_next(), if !charts.is_empty() => {
                if let Some(Ok((period, response))) = response && Some(period) == selected_period {
                    in_flight = None;
                    match response {
                        Ok(mut dashboard) => {
                            if let Some((_, weeks)) = weekly_cache.get(&period) {
                                dashboard.weekly.clone_from(weeks);
                            }
                            cache.insert(period, Some(dashboard.clone()));
                            let path = chart_path(&directory, period);
                            let cached = CachedChart { account: account.clone(), data: dashboard.clone() };
                            let _ = tokio::task::spawn_blocking(move || save_chart(&path, cached)).await;
                            state.send_modify(|status| {
                                status.chart_label = "Last.fm charts ready".into();
                                status.dashboard = Some(dashboard);
                            });
                        }
                        Err(error) => {
                            if chart_rate_limited(&error) {
                                chart_backoff = Some(Instant::now() + Duration::from_secs(60));
                            }
                            state.send_modify(|status| {
                                status.chart_label = if status.dashboard.is_some() {
                                    format!("{error} · showing cached data")
                                } else {
                                    error.to_string()
                                };
                            });
                        }
                    }
                }
            }
            _ = chart_deadline(refresh_at) => {
                refresh_at = Some(Instant::now() + CHART_TTL);
                if let Some(period) = selected_period
                    && in_flight.is_none()
                    && chart_backoff.is_none_or(|until| Instant::now() >= until)
                {
                    fetch_charts(&mut charts, &api, &session.name, period);
                    in_flight = Some(period);
                }
            }
            _ = retry => {
                let Some(track) = queued.front() else { continue; };
                match api.submit(&session, track, true).await {
                    Err(error) if error.needs_attention() => { problem(&error); break; }
                    Err(error) if error.retry_scrobble() => {
                        problem(&error);
                        next = Instant::now() + delay;
                        delay = (delay * 2).min(Duration::from_secs(300));
                    }
                    result => {
                        queued.pop_front();
                        delay = Duration::from_secs(5);
                        next = Instant::now() + Duration::from_secs(1);
                        persist_queue(options, &file, &queued, &lease).await;
                        state.send_modify(|status| {
                            status.queued = queued.len();
                            if result.is_ok() {
                                status.problem = None;
                                status.label = "Last.fm scrobble delivered".into();
                                status.last_confirmed = Some(chrono::Utc::now());
                            } else {
                                status.label = "Last.fm rejected a queued scrobble".into();
                            }
                        });
                    }
                }
            }
        }
    }
}

fn load_queue(path: &Path) -> VecDeque<Play> {
    let mut bytes = Vec::new();
    let Ok(file) = fs::File::open(path) else {
        return VecDeque::new();
    };
    if file.take(128 * 1024 + 1).read_to_end(&mut bytes).is_err() || bytes.len() > 128 * 1024 {
        return VecDeque::new();
    }
    let Ok(mut queue) = serde_json::from_slice::<VecDeque<Play>>(&bytes) else {
        return VecDeque::new();
    };
    let now = chrono::Utc::now().timestamp();
    queue.retain(|entry| (0..=14 * 24 * 60 * 60).contains(&now.saturating_sub(entry.timestamp)));
    queue.truncate(QUEUE_LIMIT);
    queue
}

async fn persist_queue(
    options: Options,
    path: &Path,
    queue: &VecDeque<Play>,
    lease: &Arc<fs::File>,
) {
    if !options.persistent_queue {
        return;
    }
    let path = path.to_path_buf();
    let Ok(data) = serde_json::to_vec(queue) else {
        return;
    };
    let lease = Arc::clone(lease);
    let _ = tokio::task::spawn_blocking(move || -> Result<()> {
        let _lease = lease;
        let Some(parent) = path.parent() else {
            return Ok(());
        };
        let mut file = tempfile::NamedTempFile::new_in(parent)?;
        file.write_all(&data)?;
        file.as_file().sync_all()?;
        file.persist(&path)?;
        fs::File::open(parent)?.sync_all()?;
        Ok(())
    })
    .await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn dropping_the_old_chart_tasks_cancels_an_obsolete_request() {
        let (ready, started) = tokio::sync::oneshot::channel();
        let (mut reply, response) = tokio::sync::oneshot::channel::<()>();
        let mut tasks = JoinSet::new();
        tasks.spawn(async {
            let _ = ready.send(());
            response.await.ok();
            ChartPeriod::Week
        });
        started.await.unwrap();
        tasks = JoinSet::new();
        tasks.spawn(async { ChartPeriod::Month });
        assert_eq!(
            tasks.join_next().await.unwrap().unwrap(),
            ChartPeriod::Month
        );
        tokio::time::timeout(Duration::from_secs(1), reply.closed())
            .await
            .unwrap();
    }
    #[test]
    fn chart_cache_is_private_bounded_and_scoped_to_account_and_period() {
        use std::os::unix::fs::PermissionsExt as _;
        let dir = tempfile::tempdir().unwrap();
        let path = chart_path(dir.path(), ChartPeriod::Week);
        let data = Dashboard {
            name: "Listener".into(),
            totals: Some(123),
            registered: None,
            period: ChartPeriod::Week,
            updated: 10,
            lists: Default::default(),
            total_pages: Default::default(),
            weekly: Vec::new(),
        };
        save_chart(
            &path,
            CachedChart {
                account: "account".into(),
                data,
            },
        )
        .unwrap();
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert_eq!(
            read_chart(&path, "account", ChartPeriod::Week)
                .unwrap()
                .totals,
            Some(123)
        );
        assert!(read_chart(&path, "other", ChartPeriod::Week).is_none());
        assert!(read_chart(&path, "account", ChartPeriod::Overall).is_none());
        fs::write(&path, vec![0u8; CHART_CACHE_LIMIT as usize + 1]).unwrap();
        assert!(read_chart(&path, "account", ChartPeriod::Week).is_none());
    }
    #[test]
    fn weekly_charts_require_completed_ranges_and_remote_page_counts_are_bounded() {
        let now = 123 * 86_400;
        let response = serde_json::json!({"weeklychartlist":{"chart":[
            {"from": now - 600_000, "to": now - 1},
            {"from": now - 600_000, "to": now - 1},
            {"from": now - 1, "to": now + 86_400},
            {"from": now - 3_000_000, "to": now - 2_000_000},
            {"from": now - 1, "to": now - 1}
        ]}});
        assert_eq!(
            week_ranges(&response, ChartPeriod::Week, now),
            [(now - 600_000, now - 1)]
        );
        assert_eq!(week_ranges(&response, ChartPeriod::Overall, now).len(), 2);
        assert_eq!(
            result_pages(
                &serde_json::json!({"toptracks":{"@attr":{"totalPages":"45"}}}),
                "/toptracks/@attr"
            ),
            Some(45)
        );
        assert!(
            result_pages(
                &serde_json::json!({"@attr":{"totalPages":"100000000000"}}),
                "/@attr"
            )
            .is_none()
        );
    }
    #[test]
    fn chart_periods_wrap_and_match_all_three_top_endpoints() {
        let mut period = ChartPeriod::Overall;
        for parameter in ["7day", "1month", "3month", "6month", "12month", "overall"] {
            period = period.next();
            assert_eq!(period.parameter(), parameter);
        }
    }

    #[test]
    fn chart_rows_keep_scrobbles_and_now_playing_distinct() {
        let result = serde_json::json!({ "recenttracks": { "track": [
            {"name":"Live","artist":{"#text":"Singer"},"album":{"#text":"Album"},
             "@attr":{"nowplaying":"true"},"date":{"uts":"42"},"playcount":"8"},
            {"name":"Previous","artist":{"name":"Singer"},"date":{"uts":"123"}},
            {"name":"Bad date","date":{"uts":"nope"}},
            {"name":""}
        ]}});
        let rows = chart_rows(&result, "/recenttracks/track");
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].artist, "Singer");
        assert_eq!(rows[0].album, "Album");
        assert_eq!(
            (rows[0].now_playing, rows[0].timestamp, rows[0].count),
            (true, None, None)
        );
        assert_eq!(rows[1].timestamp, Some(123));
        assert_eq!(rows[2].timestamp, None);
        assert!(chart_rows(&result, "/unknown").is_empty());
        assert_eq!(number(Some(&Value::from(500))), Some(500));
    }

    #[test]
    fn disabled_options_create_no_channels_or_worker() {
        let client = LastFm::new(
            PathBuf::new(),
            PathBuf::new(),
            Options {
                now_playing: false,
                ..Options::default()
            },
        );
        assert!(!client.active());
        assert!(client.worker.is_none() && client.state.is_none());
    }

    #[test]
    fn signature_sorts_and_excludes_transport_parameters() {
        let params = [
            ("track", "Heart"),
            ("method", "track.scrobble"),
            ("api_key", "sample"),
            ("format", "json"),
            ("callback", "c"),
            ("api_sig", "previous"),
        ]
        .map(|(key, value)| (key, value.into()))
        .into();
        assert_eq!(
            signature(&params, "secret"),
            "b211189531658ac5423d3d42e783d222"
        );
    }

    #[test]
    fn authentication_signature_preserves_leading_zero_bytes() {
        let api = Api::new(Credentials {
            key: "test-key".into(),
            secret: "test-secret-96".into(),
        })
        .unwrap();
        let request = api
            .request("auth.getToken", &[], true, false)
            .unwrap()
            .build()
            .unwrap();
        let fields: BTreeMap<_, _> = request.url().query_pairs().collect();
        assert_eq!(fields["api_sig"], "008cb24040bdd1948fe10fe973393304");
    }

    #[test]
    fn authentication_requests_sign_the_unencoded_parameters_in_order() {
        let api = Api::new(Credentials {
            key: "test-key".into(),
            secret: "test-secret".into(),
        })
        .unwrap();
        let request = api
            .request("auth.getToken", &[], true, false)
            .unwrap()
            .build()
            .unwrap();
        assert_eq!(*request.method(), reqwest::Method::GET);
        assert_eq!(request.url().scheme(), "https");
        assert_eq!(request.url().host_str(), Some("ws.audioscrobbler.com"));
        assert_eq!(request.url().path(), "/2.0/");
        let fields: BTreeMap<_, _> = request.url().query_pairs().collect();
        assert_eq!(fields["api_sig"], "39bae77d40858d61e776b52ae9d3120a");
        assert_eq!(fields["method"], "auth.getToken");
        assert_eq!(fields["format"], "json");
        assert_eq!(fields.len(), 4);

        let request = api
            .request(
                "auth.getSession",
                &[("token", "Opaque-Token_42")],
                true,
                true,
            )
            .unwrap()
            .build()
            .unwrap();
        assert_eq!(*request.method(), reqwest::Method::POST);
        assert_eq!(request.url().as_str(), ENDPOINT);
        assert_eq!(
            request.headers()[reqwest::header::CONTENT_TYPE],
            "application/x-www-form-urlencoded"
        );
        let body = request.body().and_then(reqwest::Body::as_bytes).unwrap();
        let fields: BTreeMap<_, _> = url_fields(body);
        assert_eq!(fields["api_sig"], "ae89948887daf690492a318b0c1079c8");
        assert_eq!(fields["method"], "auth.getSession");
        assert_eq!(fields["token"], "Opaque-Token_42");
        assert_eq!(fields.len(), 5);
    }

    fn url_fields(body: &[u8]) -> BTreeMap<String, String> {
        Url::parse(&format!(
            "{ENDPOINT}?{}",
            std::str::from_utf8(body).unwrap()
        ))
        .unwrap()
        .query_pairs()
        .into_owned()
        .collect()
    }

    #[test]
    fn signatures_hash_utf8_before_form_encoding() {
        let api = Api::new(Credentials {
            key: "test-key".into(),
            secret: "test-secret".into(),
        })
        .unwrap();
        let request = api
            .request("track.scrobble", &[("artist", "Björk + 日本")], true, true)
            .unwrap()
            .build()
            .unwrap();
        let fields = url_fields(request.body().and_then(reqwest::Body::as_bytes).unwrap());
        assert_eq!(fields["artist"], "Björk + 日本");
        assert_eq!(fields["api_sig"], "9d5a9885ffce7082c65e438ceb7968b5");
    }

    #[test]
    fn provider_errors_keep_the_code_and_never_echo_untrusted_text() {
        for (code, expected) in [
            (4, "Invalid authentication token"),
            (9, "Invalid session key"),
            (10, "Invalid API Key"),
            (13, "Invalid method signature"),
            (14, "Token not authorized"),
            (15, "Expired token"),
            (29, "Rate limit exceeded"),
        ] {
            let body =
                serde_json::json!({"error": code, "message": "must-not-echo-sensitive-request"});
            let failure = parse_reply(
                "auth.getSession",
                reqwest::StatusCode::FORBIDDEN,
                body.to_string().as_bytes(),
            )
            .unwrap_err();
            let message = failure.to_string();
            assert!(message.contains(expected) && message.starts_with(&format!("Last.fm {code}")));
            assert!(!message.contains("must-not-echo-sensitive-request"));
            assert_eq!(failure.discards_token(), matches!(code, 4 | 15));
        }
        let body = br#"{"error":"14","message":"This token has not been authorized"}"#;
        assert!(
            parse_reply("auth.getSession", reqwest::StatusCode::OK, body)
                .unwrap_err()
                .to_string()
                .starts_with("Last.fm 14")
        );
        assert_eq!(
            parse_reply(
                "auth.getToken",
                reqwest::StatusCode::TOO_MANY_REQUESTS,
                b"<html>"
            ),
            Err(Failure::Http(429))
        );
        assert!(Failure::Transport.to_string().contains("Network error"));
    }

    #[test]
    fn played_time_excludes_seeks_and_disconnects() {
        let start = Instant::now();
        let mut snapshot = Snapshot::preview(start);
        snapshot.track.duration_us = Some(40_000_000);
        snapshot.playback = Playback::Playing;
        let (sender, mut jobs) = mpsc::channel(8);
        let mut clock = Clock::default();
        let options = Options::default();
        let mut play = |clock: &mut Clock, tick, position| {
            let time = start + Duration::from_secs(tick);
            snapshot.sampled_at = time;
            snapshot.position_us = position * 1_000_000;
            clock.sample(Some(&snapshot), time, &sender, options);
        };
        play(&mut clock, 0, 0);
        assert!(matches!(jobs.try_recv(), Ok(Job::Now(_))));
        play(&mut clock, 1, 29);
        clock.sample(None, start + Duration::from_secs(2), &sender, options);
        play(&mut clock, 3, 0);
        for tick in 4..23 {
            play(&mut clock, tick, tick as i64 - 3);
        }
        assert!(jobs.try_recv().is_err());
        play(&mut clock, 23, 20);
        assert!(matches!(jobs.try_recv(), Ok(Job::Scrobble(play)) if play.duration == 40));
        play(&mut clock, 24, 19);
        clock.sample(None, start + Duration::from_secs(25), &sender, options);
        play(&mut clock, 26, 22);
        assert!(jobs.try_recv().is_err());
    }
    #[test]
    fn pauses_and_seeks_do_not_qualify_a_track_and_track_changes_report_once() {
        let start = Instant::now();
        let mut snapshot = Snapshot::preview(start);
        snapshot.track.duration_us = Some(40_000_000);
        let mut clock = Clock::default();
        let options = Options::default();
        let (out, mut jobs) = mpsc::channel(8);
        let mut sample = |second, position, status, title: &str| {
            let now = start + Duration::from_secs(second);
            snapshot.sampled_at = now;
            snapshot.position_us = position * 1_000_000;
            snapshot.playback = status;
            snapshot.track.title = title.into();
            clock.sample(Some(&snapshot), now, &out, options);
        };
        sample(0, 0, Playback::Playing, "First track");
        assert!(matches!(jobs.try_recv(), Ok(Job::Now(_))));
        for second in 1..=10 {
            sample(second, second as i64, Playback::Playing, "First track");
        }
        sample(11, 10, Playback::Paused, "First track");
        sample(50, 10, Playback::Paused, "First track");
        sample(51, 27, Playback::Paused, "First track");
        sample(52, 27, Playback::Playing, "First track");
        for second in 53..62 {
            sample(second, second as i64 - 25, Playback::Playing, "First track");
        }
        assert!(jobs.try_recv().is_err());
        sample(62, 37, Playback::Playing, "First track");
        assert!(
            matches!(jobs.try_recv(), Ok(Job::Scrobble(track)) if track.title == "First track")
        );
        sample(63, 17, Playback::Playing, "First track");
        sample(64, 18, Playback::Playing, "First track");
        assert!(jobs.try_recv().is_err());
        sample(65, 0, Playback::Playing, "Next track");
        assert!(matches!(jobs.try_recv(), Ok(Job::Now(track)) if track.title == "Next track"));
    }

    #[test]
    fn scrobbling_respects_the_duration_floor_and_four_minute_cap() {
        let start = Instant::now();
        let mut snapshot = Snapshot::preview(start);
        snapshot.playback = Playback::Playing;
        let (out, mut jobs) = mpsc::channel(8);
        for (duration, final_tick) in [(30, 30), (800, 240)] {
            let mut clock = Clock::default();
            snapshot.track.duration_us = Some(duration * 1_000_000);
            let options = Options {
                now_playing: false,
                ..Options::default()
            };
            for tick in 0..=final_tick {
                let now = start + Duration::from_secs(tick);
                snapshot.sampled_at = now;
                snapshot.position_us = tick as i64 * 1_000_000;
                clock.sample(Some(&snapshot), now, &out, options);
                if duration > 30 && tick == final_tick {
                    assert!(matches!(jobs.try_recv(), Ok(Job::Scrobble(_))));
                } else {
                    assert!(jobs.try_recv().is_err());
                }
            }
        }
    }
}

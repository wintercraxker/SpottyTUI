use std::{
    future::pending,
    io::{Read, Write},
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime},
};

use anyhow::{Context, Result, ensure};
use reqwest::{Client, StatusCode, Url};
use serde::{Deserialize, Serialize};
use tokio::task::JoinHandle;

use crate::player::Track;

const MAX_BYTES: usize = 256 * 1024;
const MAX_SEARCH_BYTES: usize = 2 * 1024 * 1024;
const MISSING_TTL: Duration = Duration::from_secs(24 * 60 * 60);
const MAX_OFFSET: i64 = 30_000;

#[derive(Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum View {
    #[default]
    Auto,
    Full,
    Focus,
    Karaoke,
    Compact,
}

#[derive(Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct Options {
    pub view: View,
    pub center_percent: u8,
    pub timestamps: bool,
    pub left_aligned: bool,
    pub offset_ms: i64,
    pub follow_after_seconds: u16,
    pub cache_entries: u16,
    pub cache_days: u16,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            view: View::Auto,
            center_percent: 45,
            timestamps: false,
            left_aligned: false,
            offset_ms: 0,
            follow_after_seconds: 8,
            cache_entries: 256,
            cache_days: 30,
        }
    }
}

impl Options {
    pub fn validate(self) -> Result<()> {
        ensure!(
            self.center_percent <= 90 && self.offset_ms.abs_diff(0) <= MAX_OFFSET as u64,
            "Lyrics center must be 0–90 and offset must be within ±30000 ms"
        );
        ensure!(
            self.cache_entries <= 4096
                && self.cache_days <= 365
                && self.follow_after_seconds <= 120,
            "Lyrics cache and follow limits are out of range"
        );
        Ok(())
    }

    fn ttl(self) -> Duration {
        Duration::from_secs(u64::from(self.cache_days) * 24 * 60 * 60)
    }

    fn cache(self) -> bool {
        self.cache_entries != 0 && self.cache_days != 0
    }
}

#[derive(Clone, PartialEq, Eq, Serialize)]
struct Query {
    track_name: String,
    artist_name: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    album_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    duration: Option<i64>,
}

impl Query {
    fn for_track(track: &Track) -> Option<Self> {
        let title = track.title.trim();
        let artist = track.artist.trim();
        if title.is_empty() || artist.is_empty() {
            return None;
        }
        Some(Self {
            track_name: title.into(),
            artist_name: artist.into(),
            album_name: track.album.trim().into(),
            duration: Self::duration(track),
        })
    }

    fn matches_track(&self, track: &Track) -> bool {
        self.track_name == track.title.trim()
            && self.artist_name == track.artist.trim()
            && self.album_name == track.album.trim()
            && self.duration == Self::duration(track)
    }

    fn duration(track: &Track) -> Option<i64> {
        track.duration_us.and_then(|us| {
            let seconds = us.saturating_add(500_000) / 1_000_000;
            (1..=3600).contains(&seconds).then_some(seconds)
        })
    }

    fn key(&self) -> Result<String> {
        Ok(crate::artwork::checksum(&serde_json::to_vec(self)?))
    }

    fn url(&self) -> Result<Url> {
        let mut url = Url::parse("https://lrclib.net/api/get")?;
        if self.duration.is_none() || self.album_name.is_empty() {
            url.set_path("/api/search");
        }
        let mut query = url.query_pairs_mut();
        query.append_pair("track_name", &self.track_name);
        query.append_pair("artist_name", &self.artist_name);
        if !self.album_name.is_empty() {
            query.append_pair("album_name", &self.album_name);
        }
        if let Some(seconds) = self.duration.filter(|_| !self.album_name.is_empty()) {
            query.append_pair("duration", &seconds.to_string());
        }
        drop(query);
        Ok(url)
    }
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Reply {
    instrumental: bool,
    plain_lyrics: Option<String>,
    synced_lyrics: Option<String>,
    track_name: Option<String>,
    artist_name: Option<String>,
    album_name: Option<String>,
    duration: Option<f64>,
}

pub enum Status {
    Idle,
    Loading,
    Missing,
    Instrumental,
    Error,
    LocalError,
    Limited,
    Ready(Lines),
    Matches(Vec<Alternative>),
}

pub struct Alternative {
    pub label: String,
    reply: Reply,
}

#[derive(Clone, Copy)]
pub enum Source {
    Local,
    Lrclib,
    Selected,
}

impl Source {
    pub fn label(self) -> &'static str {
        match self {
            Self::Local => "Local LRC",
            Self::Lrclib => "LRCLIB",
            Self::Selected => "User-selected LRCLIB result",
        }
    }
}

pub struct Lines {
    pub source: Source,
    pub rows: Vec<String>,
    timestamps: Vec<i64>,
    words: std::collections::BTreeMap<usize, Vec<(i64, usize)>>,
}

impl Lines {
    pub fn timestamp(&self, index: usize) -> Option<i64> {
        self.timestamps.get(index).copied()
    }

    pub fn current(&self, position_us: i64) -> Option<usize> {
        self.timestamps
            .partition_point(|ms| ms.saturating_mul(1000) <= position_us)
            .checked_sub(1)
    }

    pub fn word_at(&self, index: usize, position_us: i64) -> Option<std::ops::Range<usize>> {
        let cues = self.words.get(&index)?;
        let current = cues.partition_point(|(ms, _)| ms.saturating_mul(1000) <= position_us);
        let (_, start) = cues.get(current.checked_sub(1)?)?;
        let end = cues
            .get(current)
            .map_or(self.rows[index].len(), |(_, byte)| *byte);
        (*start < end).then_some(*start..end)
    }

    fn next_word(&self, position_us: i64) -> Option<i64> {
        let index = self.current(position_us)?;
        let cues = self.words.get(&index)?;
        let next = cues.partition_point(|(ms, _)| ms.saturating_mul(1000) <= position_us);
        cues.get(next).map(|(time, _)| *time)
    }

    pub fn synced(&self) -> bool {
        !self.timestamps.is_empty()
    }
}

#[derive(Serialize, Deserialize)]
struct TrackSettings {
    offset_ms: i64,
    view: View,
    left_aligned: bool,
}

pub(crate) struct Editor {
    pub rows: Vec<(Option<i64>, String)>,
    pub selected: usize,
}

impl Editor {
    fn lrc(&self) -> Result<String> {
        let mut result = String::new();
        let mut previous = 0;
        for (timestamp, line) in &self.rows {
            let timestamp = timestamp.context("Timestamp every line before exporting")?;
            ensure!(timestamp >= previous, "Timestamps must follow line order");
            use std::fmt::Write as _;
            for line in line.split('\n') {
                writeln!(
                    &mut result,
                    "[{:02}:{:02}.{:03}]{line}",
                    timestamp / 60_000,
                    timestamp / 1000 % 60,
                    timestamp % 1000
                )?;
            }
            previous = timestamp;
        }
        Ok(result)
    }
}

pub struct Lyrics {
    pub status: Status,
    pub manual: Option<usize>,
    pub(crate) start: usize,
    pub offset_ms: i64,
    pub view: View,
    pub left_aligned: bool,
    pub editor: Option<Editor>,
    options: Options,
    follow_at: Option<Instant>,
    local: PathBuf,
    directory: PathBuf,
    client: Option<Client>,
    query: Option<Query>,
    request: Option<JoinHandle<Result<Status>>>,
}

impl Lyrics {
    pub fn new(directory: PathBuf, state: &Path, options: Options) -> Self {
        Self {
            status: Status::Idle,
            manual: None,
            start: 0,
            directory: directory.join("lyrics-v1"),
            local: state.join("lyrics-local"),
            offset_ms: options.offset_ms,
            view: options.view,
            left_aligned: options.left_aligned,
            editor: None,
            options,
            follow_at: None,
            client: None,
            query: None,
            request: None,
        }
    }

    pub fn select(&mut self, track: Option<&Track>) {
        if let (Some(query), Some(track)) = (&self.query, track)
            && query.matches_track(track)
        {
            if matches!(self.status, Status::Idle) {
                self.load(false);
            }
            return;
        }
        let query = track.and_then(Query::for_track);
        if query == self.query {
            return;
        }
        self.query = query;
        self.follow();
        self.start = 0;
        self.editor = None;
        self.load_settings();
        self.load(false);
    }

    pub fn hide(&mut self) {
        self.editor = None;
        if let Some(task) = self.request.take() {
            task.abort();
            self.status = Status::Idle;
        }
        if self.manual.is_some() {
            self.follow();
        }
    }

    pub fn refresh(&mut self) {
        self.load(true);
    }

    pub fn configure(&mut self, options: Options) {
        if self.options != options {
            self.options = options;
            self.view = options.view;
            self.load_settings();
            self.load(false);
        }
    }

    pub fn follow(&mut self) {
        self.manual = None;
        self.follow_at = None;
    }

    pub fn rotate_view(&mut self) {
        self.view = match self.view {
            View::Auto => View::Full,
            View::Full => View::Focus,
            View::Focus => View::Karaoke,
            View::Karaoke => View::Compact,
            View::Compact => View::Auto,
        };
    }

    fn settings_path(&self) -> Result<PathBuf> {
        let key = self
            .query
            .as_ref()
            .context("A named track is required")?
            .key()?;
        Ok(self.local.join(format!("{key}.settings.json")))
    }

    fn load_settings(&mut self) {
        self.offset_ms = self.options.offset_ms;
        self.view = self.options.view;
        self.left_aligned = self.options.left_aligned;
        if let Ok(path) = self.settings_path()
            && path
                .metadata()
                .is_ok_and(|data| data.is_file() && data.len() <= 1024)
            && let Ok(bytes) = std::fs::read(path)
            && let Ok(saved) = serde_json::from_slice::<TrackSettings>(&bytes)
        {
            self.offset_ms = saved.offset_ms.clamp(-MAX_OFFSET, MAX_OFFSET);
            self.view = saved.view;
            self.left_aligned = saved.left_aligned;
        }
    }

    pub fn save_settings(&self) -> Result<()> {
        let data = serde_json::to_vec(&TrackSettings {
            offset_ms: self.offset_ms,
            view: self.view,
            left_aligned: self.left_aligned,
        })?;
        write_file(&self.local, &self.settings_path()?, &data)
    }

    pub fn toggle_editor(&mut self) -> Result<()> {
        if self.editor.take().is_none() {
            let Status::Ready(lines) = &self.status else {
                anyhow::bail!("Load or import lyrics before opening the LRC editor");
            };
            let rows = lines
                .rows
                .iter()
                .enumerate()
                .map(|(index, text)| (lines.timestamp(index), text.clone()))
                .collect();
            self.editor = Some(Editor { rows, selected: 0 });
        }
        Ok(())
    }

    pub fn stamp(&mut self, position_us: i64) {
        if let Some(edit) = &mut self.editor
            && let Some((stamp, _)) = edit.rows.get_mut(edit.selected)
        {
            *stamp = Some(position_us.max(0) / 1000);
            edit.selected = (edit.selected + 1).min(edit.rows.len() - 1);
        }
    }

    pub fn replace_line(&mut self, text: String) {
        if let Some(edit) = &mut self.editor
            && let Some((_, line)) = edit.rows.get_mut(edit.selected)
        {
            *line = text;
        }
    }

    pub fn export_editor(&self, path: &Path) -> Result<()> {
        let content = self
            .editor
            .as_ref()
            .context("Open the LRC editor first")?
            .lrc()?;
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let mut output = tempfile::NamedTempFile::new_in(parent)?;
        output.write_all(content.as_bytes())?;
        output.as_file().sync_all()?;
        output
            .persist_noclobber(path)
            .context("Use a new writable LRC path")?;
        Ok(())
    }

    pub fn offset(&mut self, delta: Option<i64>) {
        self.offset_ms = delta.map_or(self.options.offset_ms, |step| {
            (self.offset_ms + step).clamp(-MAX_OFFSET, MAX_OFFSET)
        });
    }

    pub fn player_context(
        &self,
        snapshot: &crate::player::Snapshot,
        now: Instant,
    ) -> [Option<&str>; 3] {
        let Status::Ready(lines) = &self.status else {
            return [
                None,
                match self.status {
                    Status::Loading => Some("Looking up lyrics…"),
                    Status::Missing => Some("No lyrics found"),
                    Status::Instrumental => Some("Instrumental track"),
                    Status::Error | Status::LocalError | Status::Limited => {
                        Some("Lyrics unavailable")
                    }
                    _ => None,
                },
                None,
            ];
        };
        if !lines.synced() {
            return [None, Some("Plain lyrics available in Lyrics"), None];
        }
        let Some(line) = lines.current(self.position(snapshot.position(now))) else {
            return [None; 3];
        };
        let at = |index| lines.rows.get(index).map(String::as_str);
        [line.checked_sub(1).and_then(at), at(line), at(line + 1)]
    }

    pub fn offset_label(&self) -> String {
        match self.offset_ms {
            0 => "Lyrics sync: 0 ms".into(),
            offset => format!(
                "Lyrics {}: {} ms",
                if offset > 0 { "earlier" } else { "later" },
                offset.unsigned_abs()
            ),
        }
    }

    pub fn position(&self, position_us: i64) -> i64 {
        position_us.saturating_add(self.offset_ms * 1000)
    }

    pub fn next_update(
        &self,
        snapshot: Option<&crate::player::Snapshot>,
        now: Instant,
    ) -> Option<Instant> {
        let next = snapshot
            .filter(|snapshot| {
                snapshot.playback == crate::player::Playback::Playing && snapshot.rate > 0.0
            })
            .and_then(|snapshot| {
                let Status::Ready(lines) = &self.status else {
                    return None;
                };
                let position = self.position(snapshot.position(now));
                let next_line = lines
                    .timestamps
                    .get(
                        lines
                            .timestamps
                            .partition_point(|ms| ms.saturating_mul(1000) <= position),
                    )
                    .copied();
                let next_word = (self.view == View::Karaoke && self.manual.is_none())
                    .then(|| lines.next_word(position))
                    .flatten();
                let next = next_line.into_iter().chain(next_word).min()?;
                let delay =
                    next.saturating_mul(1000).saturating_sub(position) as f64 / snapshot.rate;
                now.checked_add(Duration::from_micros(
                    delay.ceil().clamp(1., 86_400_000_000.) as u64,
                ))
            });
        self.follow_at.into_iter().chain(next).min()
    }

    pub fn tick(&mut self, now: Instant) {
        if self.follow_at.is_some_and(|when| when <= now) {
            self.follow();
        }
    }

    pub fn search(&mut self, text: String) {
        let query = text.trim();
        if query.is_empty() || query.len() > 200 {
            return;
        }
        let query = query.to_owned();
        if let Some(task) = self.request.take() {
            task.abort();
        }
        self.follow();
        self.status = Status::Loading;
        if self.client.is_none() {
            self.client = crate::artwork::download::client().ok();
        }
        let client = self.client.clone();
        self.request = Some(tokio::spawn(async move {
            let client =
                client.ok_or_else(|| anyhow::anyhow!("Cannot initialize lyrics client"))?;
            let mut url = Url::parse("https://lrclib.net/api/search")?;
            url.query_pairs_mut().append_pair("q", &query);
            let response = match fetch(&client, url, MAX_SEARCH_BYTES).await {
                Ok(Some(bytes)) => bytes,
                Ok(None) => return Ok(Status::Missing),
                Err(error)
                    if error.downcast_ref::<reqwest::Error>().is_some_and(|error| {
                        error.status() == Some(StatusCode::TOO_MANY_REQUESTS)
                    }) =>
                {
                    return Ok(Status::Limited);
                }
                Err(error) => return Err(error),
            };
            let replies: Vec<Reply> = serde_json::from_slice(&response)?;
            let items: Vec<Alternative> = replies
                .into_iter()
                .filter_map(|reply| {
                    let name = clean(reply.track_name.as_deref()?);
                    let artist = clean(reply.artist_name.as_deref()?);
                    let album = clean(reply.album_name.as_deref().unwrap_or_default());
                    let seconds = reply
                        .duration
                        .filter(|n| n.is_finite() && *n > 0.)
                        .unwrap_or(0.) as u64;
                    let kind = if reply.instrumental {
                        "Instrumental"
                    } else if reply.synced_lyrics.is_some() {
                        "Synced"
                    } else {
                        "Plain"
                    };
                    let label = format!(
                        "{name} · {artist} · {album} · {}:{:02} · {kind}",
                        seconds / 60,
                        seconds % 60
                    );
                    Some(Alternative { label, reply })
                })
                .take(12)
                .collect();
            Ok(if items.is_empty() {
                Status::Missing
            } else {
                Status::Matches(items)
            })
        }));
    }

    pub fn pick(&mut self, index: usize) {
        let Status::Matches(matches) = &mut self.status else {
            return;
        };
        if index >= matches.len() {
            return;
        }
        let reply = matches.swap_remove(index).reply;
        self.status = decode(Some(reply));
        if let Status::Ready(lines) = &mut self.status {
            lines.source = Source::Selected;
        }
    }

    pub fn import(&mut self, source: PathBuf) {
        let Some(query) = self.query.clone() else {
            return;
        };
        if let Some(task) = self.request.take() {
            task.abort();
        }
        let local = self.local.clone();
        self.status = Status::Loading;
        self.follow();
        self.request = Some(tokio::spawn(async move {
            tokio::task::spawn_blocking(move || -> Result<Status> {
                let text = read_lrc(&source).ok();
                let lines = text.as_deref().and_then(parse_lrc);
                match (text, lines) {
                    (Some(text), Some(lines)) => {
                        let path = local.join(format!("{}.lrc", query.key()?));
                        write_file(&local, &path, text.as_bytes())?;
                        Ok(Status::Ready(lines))
                    }
                    _ => Ok(Status::LocalError),
                }
            })
            .await?
        }));
    }

    fn load(&mut self, refresh: bool) {
        if let Some(task) = self.request.take() {
            task.abort();
        }
        self.status = Status::Idle;
        if let Some(query) = self.query.clone() {
            let directory = self.directory.clone();
            let local = self.local.clone();
            let options = self.options;
            if self.client.is_none() {
                self.client = crate::artwork::download::client().ok();
            }
            let client = self.client.clone();
            self.status = Status::Loading;
            self.request = Some(tokio::spawn(async move {
                let key = query.key()?;
                let path = directory.join(format!("{key}.json"));
                let read_path = path.clone();
                let local = local.join(format!("{key}.lrc"));
                if let Some(status) = tokio::task::spawn_blocking(move || {
                    if let Ok(text) = read_lrc(&local)
                        && let Some(lines) = parse_lrc(&text)
                    {
                        return Some(Status::Ready(lines));
                    }
                    (options.cache() && !refresh)
                        .then(|| cached(&read_path, options))
                        .flatten()
                        .map(decode)
                })
                .await?
                {
                    return Ok(status);
                }
                let client =
                    client.ok_or_else(|| anyhow::anyhow!("Cannot initialize LRCLIB client"))?;
                let reply = match lookup(&client, &query).await {
                    Ok(reply) => reply,
                    Err(error)
                        if error
                            .downcast_ref::<reqwest::Error>()
                            .is_some_and(|e| e.status() == Some(StatusCode::TOO_MANY_REQUESTS)) =>
                    {
                        return Ok(Status::Limited);
                    }
                    Err(error) => return Err(error),
                };
                let bytes = serde_json::to_vec(&reply)?;
                if options.cache() && bytes.len() <= MAX_BYTES {
                    let _ = tokio::task::spawn_blocking(move || {
                        save(&directory, &path, &bytes, options)
                    })
                    .await;
                }
                Ok(decode(reply))
            }));
        }
    }

    pub async fn received(&mut self) {
        let Some(task) = self.request.as_mut() else {
            return pending().await;
        };
        let result = task.await;
        self.request = None;
        self.status = match result {
            Ok(Ok(status)) => status,
            _ => Status::Error,
        };
    }

    pub fn scroll(&mut self, delta: isize) {
        if let Some(edit) = &mut self.editor {
            edit.selected = edit
                .selected
                .saturating_add_signed(delta)
                .min(edit.rows.len().saturating_sub(1));
            return;
        }
        if let Status::Ready(lines) = &self.status {
            let current = self.manual.unwrap_or(self.start);
            self.follow_at = (self.options.follow_after_seconds > 0 && lines.synced()).then(|| {
                Instant::now() + Duration::from_secs(self.options.follow_after_seconds.into())
            });
            self.manual = Some(
                current
                    .saturating_add_signed(delta)
                    .min(lines.rows.len().saturating_sub(1)),
            );
        }
    }
}

impl Drop for Lyrics {
    fn drop(&mut self) {
        if let Some(task) = self.request.take() {
            task.abort();
        }
    }
}

async fn lookup(client: &Client, query: &Query) -> Result<Option<Reply>> {
    let mut url = query.url()?;
    if url.path() == "/api/get" {
        if let Some(bytes) = fetch(client, url.clone(), MAX_BYTES).await? {
            let reply: Reply = serde_json::from_slice(&bytes)?;
            if rank(query, &reply).is_some() {
                return Ok(Some(reply));
            }
        }
        url.set_path("/api/search");
    }
    let title = query.track_name.to_lowercase();
    let artist = query.artist_name.to_lowercase();
    let tight = query.duration.is_some() && !query.album_name.is_empty();
    let search_title = version(&title).map_or_else(|| edition(&title), |(base, _)| base);
    url.query_pairs_mut()
        .clear()
        .append_pair("track_name", if tight { search_title } else { &title })
        .append_pair(
            "artist_name",
            if tight { lead_artist(&artist) } else { &artist },
        );
    let Some(bytes) = fetch(client, url, MAX_SEARCH_BYTES).await? else {
        return Ok(None);
    };
    let replies: Vec<Reply> = serde_json::from_slice(&bytes)?;
    Ok(replies
        .into_iter()
        .filter_map(|reply| rank(query, &reply).map(|score| (score, reply)))
        .max_by_key(|(score, _)| *score)
        .map(|(_, reply)| reply))
}

fn rank(query: &Query, reply: &Reply) -> Option<(bool, bool, bool, bool, bool, i64)> {
    let title = reply.track_name.as_ref()?.trim().to_lowercase();
    let artist = reply.artist_name.as_ref()?.trim().to_lowercase();
    let expected_title = query.track_name.to_lowercase();
    let expected_artist = query.artist_name.to_lowercase();
    let album = !query.album_name.is_empty()
        && reply.album_name.as_deref().is_some_and(|name| {
            edition(&name.trim().to_lowercase()) == edition(&query.album_name.to_lowercase())
        });
    let difference = match query.duration {
        Some(seconds) => (reply.duration? - seconds as f64).abs(),
        None => 0.,
    };
    if !difference.is_finite() || difference > 4. {
        return None;
    }
    let exact_title = title == expected_title;
    let exact_artist = artist == expected_artist;
    // Alias and collaboration matches require confirmation from the album and duration.
    let verified = query.duration.is_some() && album;
    let equivalent = match (version(&title), version(&expected_title)) {
        (Some(candidate), Some(expected)) => candidate == expected,
        (None, None) => edition(&title) == edition(&expected_title),
        _ => false,
    };
    if !(exact_title || verified && equivalent)
        || !(exact_artist || verified && lead_artist(&artist) == lead_artist(&expected_artist))
        || (query.duration.is_none() && !query.album_name.is_empty() && !album)
    {
        return None;
    }
    Some((
        exact_title,
        exact_artist,
        album,
        reply.synced_lyrics.is_some(),
        reply.plain_lyrics.is_some() || reply.instrumental,
        -(difference * 1000.) as i64,
    ))
}

fn version(title: &str) -> Option<(&str, &str)> {
    [" - ", " (", " ["].into_iter().find_map(|separator| {
        let (name, suffix) = edition(title).rsplit_once(separator)?;
        let suffix = suffix.trim_end_matches([')', ']']).trim();
        let kind = suffix.split_whitespace().next()?;
        (matches!(kind, "live" | "acoustic" | "remix") || suffix.ends_with(" remix"))
            .then_some((name.trim(), suffix))
    })
}

fn edition(title: &str) -> &str {
    for separator in [" - ", " (", " ["] {
        if let Some((base, suffix)) = title.rsplit_once(separator)
            && (suffix.starts_with("remaster")
                || suffix.starts_with("feat.")
                || suffix.starts_with("ft.")
                || suffix.split_once(' ').is_some_and(|(year, text)| {
                    year.len() == 4
                        && year.bytes().all(|byte| byte.is_ascii_digit())
                        && text.starts_with("remaster")
                }))
        {
            return base.trim();
        }
    }
    title
}

fn lead_artist(artist: &str) -> &str {
    [", ", " feat. ", " ft. "]
        .into_iter()
        .filter_map(|separator| artist.find(separator))
        .min()
        .map_or(artist, |end| artist[..end].trim())
}

async fn fetch(client: &Client, url: Url, limit: usize) -> Result<Option<Vec<u8>>> {
    let mut response = client.get(url).send().await?;
    if response.status() == StatusCode::NOT_FOUND {
        return Ok(None);
    }
    response = response.error_for_status()?;
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        ensure!(
            bytes.len() + chunk.len() <= limit,
            "Lyrics response too large"
        );
        bytes.extend_from_slice(&chunk);
    }
    Ok(Some(bytes))
}

fn cached(path: &Path, options: Options) -> Option<Option<Reply>> {
    let file = std::fs::File::open(path).ok()?;
    let age = SystemTime::now()
        .duration_since(file.metadata().ok()?.modified().ok()?)
        .ok()?;
    if age > options.ttl() {
        return None;
    }
    let mut data = Vec::new();
    file.take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut data)
        .ok()?;
    if data.len() > MAX_BYTES {
        return None;
    }
    let reply: Option<Reply> = serde_json::from_slice(&data).ok()?;
    if reply.is_none() && age > MISSING_TTL {
        return None;
    }
    Some(reply)
}

fn read_lrc(path: &Path) -> Result<String> {
    let file = std::fs::File::open(path)?;
    let mut text = String::new();
    file.take(MAX_BYTES as u64 + 1).read_to_string(&mut text)?;
    ensure!(text.len() <= MAX_BYTES, "LRC file too large");
    Ok(text)
}

fn write_file(directory: &Path, path: &Path, bytes: &[u8]) -> Result<()> {
    std::fs::create_dir_all(directory)?;
    let mut file = tempfile::NamedTempFile::new_in(directory)?;
    file.write_all(bytes)?;
    file.persist(path)?;
    Ok(())
}

fn save(directory: &Path, path: &Path, bytes: &[u8], options: Options) -> Result<()> {
    write_file(directory, path, bytes)?;
    let mut entries: Vec<_> = std::fs::read_dir(directory)?
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let path = entry.path();
            if path.extension()? != "json"
                || path.file_stem()?.len() != 64
                || !entry.file_type().ok()?.is_file()
            {
                return None;
            }
            Some((entry.metadata().ok()?.modified().ok()?, path))
        })
        .collect();
    entries.sort_unstable_by(|a, b| b.cmp(a));
    for (index, (modified, path)) in entries.into_iter().enumerate() {
        if index >= usize::from(options.cache_entries)
            || modified.elapsed().is_ok_and(|age| age > options.ttl())
        {
            let _ = std::fs::remove_file(path);
        }
    }
    Ok(())
}

fn decode(reply: Option<Reply>) -> Status {
    let Some(reply) = reply else {
        return Status::Missing;
    };
    if reply.instrumental {
        return Status::Instrumental;
    }
    if let Some(mut lines) = reply.synced_lyrics.as_deref().and_then(parse_lrc) {
        lines.source = Source::Lrclib;
        return Status::Ready(lines);
    }
    if let Some(plain) = reply
        .plain_lyrics
        .as_deref()
        .filter(|text| !text.trim().is_empty())
    {
        return Status::Ready(Lines {
            source: Source::Lrclib,
            rows: plain.lines().map(clean).collect(),
            timestamps: Vec::new(),
            words: Default::default(),
        });
    }
    Status::Missing
}

fn clean(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

fn parse_lrc(text: &str) -> Option<Lines> {
    let text = text.trim_start_matches('\u{feff}');
    let offset = text
        .lines()
        .find_map(|line| {
            line.trim()
                .strip_prefix("[offset:")?
                .strip_suffix(']')?
                .trim()
                .parse::<i64>()
                .ok()
        })
        .unwrap_or(0);
    let mut lines = Vec::new();
    for mut line in text.lines().map(str::trim_start) {
        let mut timestamps = Vec::new();
        while let Some((label, rest)) = line.strip_prefix('[').and_then(|body| body.split_once(']'))
        {
            let Some(ms) = timestamp(label) else {
                break;
            };
            timestamps.push(ms.saturating_add(offset));
            line = rest;
        }
        if timestamps.is_empty() {
            continue;
        }
        let (text, mut cues) = enhanced_words(line.trim(), offset);
        if timestamps.len() != 1 || cues.first().is_some_and(|(ms, _)| *ms < timestamps[0]) {
            cues.clear();
        }
        for &time in &timestamps[..timestamps.len() - 1] {
            lines.push((time, text.clone(), Vec::new()));
        }
        lines.push((*timestamps.last()?, text, cues));
    }
    if lines.is_empty() {
        return None;
    }
    lines.sort_by_key(|(ms, _, _)| *ms);
    let mut timestamps = Vec::with_capacity(lines.len());
    let mut rows: Vec<String> = Vec::with_capacity(lines.len());
    let mut words = std::collections::BTreeMap::new();
    let mut unique = std::collections::HashSet::new();
    for (time, line, cues) in &lines {
        if timestamps.last() == Some(time) {
            if !line.is_empty() && unique.insert(line.as_str()) {
                let text = rows.last_mut()?;
                if !text.is_empty() {
                    text.push('\n');
                }
                text.push_str(line);
                words.remove(&(rows.len() - 1));
            }
        } else {
            unique.clear();
            unique.insert(line.as_str());
            if !cues.is_empty() {
                words.insert(rows.len(), cues.clone());
            }
            timestamps.push(*time);
            rows.push(line.clone());
        }
    }
    for (&row, cues) in &mut words {
        if let Some(next) = timestamps.get(row + 1) {
            cues.retain(|(ms, _)| ms < next);
        }
    }
    words.retain(|_, cues| !cues.is_empty());
    Some(Lines {
        source: Source::Local,
        rows,
        timestamps,
        words,
    })
}

fn enhanced_words(text: &str, offset: i64) -> (String, Vec<(i64, usize)>) {
    let mut output = String::new();
    let mut cues = Vec::new();
    let mut rest = text;
    while let Some((prefix, candidate)) = rest.split_once('<') {
        output.push_str(&clean(prefix));
        if let Some(end) = candidate.find(['<', '>'])
            && candidate.as_bytes()[end] == b'>'
            && let Some(time) = timestamp(&candidate[..end])
        {
            cues.push((time.saturating_add(offset), output.len()));
            rest = &candidate[end + 1..];
        } else {
            output.push('<');
            rest = candidate;
        }
    }
    output.push_str(&clean(rest));
    if cues
        .windows(2)
        .any(|pair| pair[0].0 >= pair[1].0 || pair[0].1 >= pair[1].1)
    {
        cues.clear();
    }
    if !cues.iter().any(|(_, byte)| *byte < output.len()) {
        cues.clear();
    }
    (output, cues)
}

fn timestamp(label: &str) -> Option<i64> {
    let (minutes, seconds) = label.split_once(':')?;
    let (seconds, fraction) = seconds.split_once('.').unwrap_or((seconds, ""));
    let minutes = minutes.parse::<u32>().ok()?;
    let seconds = seconds.parse::<u32>().ok()?;
    if seconds >= 60 || !fraction.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let millis = fraction
        .bytes()
        .take(3)
        .zip([100, 10, 1])
        .map(|(digit, place)| i64::from(digit - b'0') * place)
        .sum::<i64>();
    Some(i64::from(minutes) * 60_000 + i64::from(seconds) * 1_000 + millis)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn matches_only_the_verified_performance_version() {
        let query = Query {
            track_name: "Signal (Live at the theatre)".into(),
            artist_name: "Singer".into(),
            album_name: "Tour".into(),
            duration: Some(120),
        };
        let mut reply = Reply {
            instrumental: false,
            plain_lyrics: Some("Words".into()),
            synced_lyrics: None,
            track_name: Some("Signal - Live at the theatre".into()),
            artist_name: Some("Singer".into()),
            album_name: Some("Tour".into()),
            duration: Some(120.0),
        };
        assert!(rank(&query, &reply).is_some());
        reply.track_name = Some("Signal (Live at the stadium)".into());
        assert!(rank(&query, &reply).is_none());
        reply.track_name = Some("Signal".into());
        assert!(rank(&query, &reply).is_none());
    }
    #[test]
    fn enhanced_lrc_uses_only_supplied_word_boundaries() {
        let content = "[offset:100]\n[00:01.000]<00:01.200>明日 <00:01.500>sun<00:01.800>\n[00:02.000]Plain <tag>";
        let lines = parse_lrc(content).unwrap();
        assert_eq!(lines.rows, ["明日 sun", "Plain <tag>"]);
        assert!(lines.word_at(0, 1_299_999).is_none());
        assert_eq!(
            &lines.rows[0][lines.word_at(0, 1_300_000).unwrap()],
            "明日 "
        );
        assert_eq!(&lines.rows[0][lines.word_at(0, 1_650_000).unwrap()], "sun");
        assert!(lines.word_at(0, 1_900_000).is_none());
        assert!(lines.word_at(1, 2_100_000).is_none());
        assert_eq!(lines.next_word(1_400_000), Some(1_600));
    }
    #[test]
    fn exact_verse_deadlines_follow_playback_rate_seeks_and_user_offset() {
        let folder = tempfile::tempdir().unwrap();
        let mut lyrics = Lyrics::new(folder.path().into(), folder.path(), Options::default());
        let now = Instant::now();
        let mut player = crate::player::Snapshot::preview(now);
        player.playback = crate::player::Playback::Playing;
        player.position_us = 1_899_500;
        player.rate = 2.;
        lyrics.status = Status::Ready(
            parse_lrc("[00:01.000]Previous\n[00:02.000]Current\n[00:03.000]Next").unwrap(),
        );

        lyrics.offset(Some(100));
        let at = now + Duration::from_micros(250);
        assert_eq!(lyrics.next_update(Some(&player), now), Some(at));
        assert_eq!(
            lyrics.player_context(&player, at - Duration::from_micros(1))[1],
            Some("Previous")
        );
        assert_eq!(
            lyrics.player_context(&player, at),
            [Some("Previous"), Some("Current"), Some("Next")]
        );

        player.playback = crate::player::Playback::Paused;
        player.position_us = 800_000;
        assert_eq!(lyrics.next_update(Some(&player), now), None);
        assert_eq!(
            lyrics.player_context(&player, now + Duration::from_secs(90)),
            [None; 3]
        );
        lyrics.offset(None);
        assert_eq!(lyrics.position(7), 7);
    }

    #[test]
    fn preserves_distinct_verses_with_the_same_timestamp_and_round_trips_the_editor() {
        let lines = parse_lrc(
            "\u{feff}[00:01.200]第一行\n[00:01.200]Second\n[00:01.200]Second\n[00:02.000]Third",
        )
        .unwrap();
        assert_eq!(lines.rows, ["第一行\nSecond", "Third"]);
        let editor = Editor {
            rows: vec![(Some(1200), lines.rows[0].clone())],
            selected: 0,
        };
        assert_eq!(
            parse_lrc(&editor.lrc().unwrap()).unwrap().rows,
            [lines.rows[0].as_str()]
        );
    }

    #[test]
    fn sorts_repeated_tags_and_applies_offsets_and_seek() {
        let lines =
            parse_lrc("[offset:-100]\n[00:02.50][00:04.0]Second\n[00:01.234]First").unwrap();
        assert_eq!(lines.rows, ["First", "Second", "Second"]);
        assert_eq!(lines.current(1_133_999), None);
        assert_eq!(lines.current(2_400_000), Some(1));
        assert_eq!(lines.current(3_900_000), Some(2));
        assert_eq!(lines.current(1_260_000), Some(0));
        assert!(parse_lrc("[ar:Metadata]\nplain text").is_none());
    }
}

#[cfg(test)]
mod studio_tests {
    use super::*;

    #[test]
    fn editor_exports_only_ordered_real_line_timestamps() {
        let mut editor = Editor {
            rows: vec![(Some(1200), "First".into()), (None, "Second".into())],
            selected: 1,
        };
        assert!(editor.lrc().is_err());
        editor.rows[1].0 = Some(700);
        assert!(editor.lrc().is_err());
        editor.rows[1].0 = Some(3600);
        let content = editor.lrc().unwrap();
        let parsed = parse_lrc(&content).unwrap();
        assert_eq!(parsed.timestamp(1), Some(3600));
        assert_eq!(parsed.rows, ["First", "Second"]);
    }
}

use std::{
    collections::BTreeMap,
    fs,
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use tokio::sync::{mpsc, watch};

use crate::player::{Playback, Snapshot};

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Options {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mode: Option<Tracking>,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Tracking {
    Automatic,
    Manual,
    Disabled,
}

impl Tracking {
    pub fn next(self) -> Self {
        match self {
            Self::Automatic => Self::Manual,
            Self::Manual => Self::Disabled,
            Self::Disabled => Self::Automatic,
        }
    }
}

impl Options {
    pub fn tracking(&self) -> Tracking {
        self.mode.unwrap_or(if self.enabled.unwrap_or(true) {
            Tracking::Automatic
        } else {
            Tracking::Disabled
        })
    }

    pub fn uses_default(&self) -> bool {
        self.mode.is_none() && self.enabled.is_none()
    }

    pub fn set_tracking(&mut self, mode: Tracking) {
        self.mode = Some(mode);
        self.enabled = Some(mode == Tracking::Automatic);
    }

    pub fn recording(&self, manual: bool) -> bool {
        match self.tracking() {
            Tracking::Automatic => true,
            Tracking::Manual => manual,
            Tracking::Disabled => false,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Entry {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub date: String,
    pub listened_ms: u64,
    #[serde(default)]
    pub starts: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub events: Option<Events>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    session: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Events {
    pub completed: u64,
    pub skipped: u64,
    pub paused: u64,
    pub resumed: u64,
}

impl Events {
    fn add(&mut self, other: &Self) {
        self.completed = self.completed.saturating_add(other.completed);
        self.skipped = self.skipped.saturating_add(other.skipped);
        self.paused = self.paused.saturating_add(other.paused);
        self.resumed = self.resumed.saturating_add(other.resumed);
    }
}

fn merge_events(target: &mut Option<Events>, source: &Option<Events>) {
    if let Some(events) = source {
        target.get_or_insert_with(Events::default).add(events);
    }
}

#[derive(Clone, Default)]
pub struct Summary {
    pub total_ms: u64,
    pub tracks: Vec<(String, u64)>,
    pub artists: Vec<(String, u64)>,
    pub albums: Vec<(String, u64)>,
    pub unique_tracks: usize,
    pub unique_artists: usize,
    pub unique_albums: usize,
    pub peak_day: Option<chrono::NaiveDate>,
    pub peak_hour: Option<usize>,
    pub events: Option<Events>,
    pub average_session_ms: Option<u64>,
    pub sessions: Option<usize>,
    pub starts: u64,
    pub hours: [u64; 24],
    pub observed_hours: u32,
    pub activity: Vec<(chrono::NaiveDate, u64)>,
    pub calendar_days: u64,
    pub recent: Vec<Entry>,
    pub favorites: Vec<(String, u64)>,
    pub streak: u32,
    pub longest_streak: u32,
    pub previous_ms: Option<u64>,
}

#[derive(Clone, Default)]
pub struct Report {
    summaries: [Summary; 6],
    pub notice: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Period {
    All,
    Today,
    Week,
    Month,
    Quarter,
    Year,
}

impl Period {
    pub(crate) const ALL: [Self; 6] = [
        Self::All,
        Self::Today,
        Self::Week,
        Self::Month,
        Self::Quarter,
        Self::Year,
    ];

    pub fn label(self) -> &'static str {
        [
            "All time",
            "Today",
            "Last 7 days",
            "Last 30 days",
            "Last 90 days",
            "Last 365 days",
        ][self as usize]
    }

    pub(crate) fn days(self) -> Option<u64> {
        [None, Some(0), Some(6), Some(29), Some(89), Some(364)][self as usize]
    }
}

impl Report {
    pub fn get(&self, period: Period) -> &Summary {
        &self.summaries[period as usize]
    }
}

enum Job {
    Record(Entry),
    Export(PathBuf),
    Clear,
    Visible(bool),
    Writer(bool),
}

pub struct History {
    jobs: mpsc::UnboundedSender<Job>,
    pub report: watch::Receiver<Report>,
    previous: Option<Sample>,
    pending: Option<Entry>,
    recorded_track: bool,
    heard_ms: u64,
    session: Option<String>,
    last_listened: Option<Instant>,
    pub(crate) writer: watch::Receiver<bool>,
    writer_requested: Option<Instant>,
}

#[derive(Clone)]
struct Sample {
    clock: Instant,
    playing: bool,
    track: (String, String, String),
    position: i64,
    rate: f64,
    owner: String,
    id: Option<String>,
    duration: Option<i64>,
    playback: Playback,
}

impl Sample {
    fn same_track(&self, other: &Self) -> bool {
        self.owner == other.owner
            && match (self.id.as_ref(), other.id.as_ref()) {
                (Some(left), Some(right)) => left == right,
                _ => self.track == other.track,
            }
    }
}

impl History {
    pub fn new(directory: PathBuf) -> Self {
        let (jobs, mut queue) = mpsc::unbounded_channel();
        let (reports, report) = watch::channel(Report::default());
        let (write_status, writer) = watch::channel(false);
        tokio::task::spawn_blocking(move || {
            let path = directory.join("history.jsonl");
            let mut records = None;
            let mut visible = false;
            let mut lease = None;
            while let Some(message) = queue.blocking_recv() {
                if let Job::Writer(requested) = message {
                    if requested && lease.is_none() {
                        lease = history_lease(&directory);
                    } else if !requested {
                        lease = None;
                    }
                    write_status.send_if_modified(|granted| {
                        let changed = *granted != lease.is_some();
                        *granted = lease.is_some();
                        changed
                    });
                    continue;
                }
                if let Job::Visible(show) = message {
                    if show == visible {
                        continue;
                    }
                    visible = show;
                    if !visible {
                        records = None;
                        reports.send_replace(Report::default());
                        continue;
                    }
                }
                let mut warning = None;
                if visible {
                    records.get_or_insert_with(|| match read(&path) {
                        Ok(records) => records,
                        Err(error) => {
                            warning = Some(format!("Could not read history · {error}"));
                            Records::default()
                        }
                    });
                }
                let notice = match message {
                    Job::Visible(_) => warning,
                    Job::Writer(_) => unreachable!(),
                    Job::Record(_) if lease.is_none() => continue,
                    Job::Record(entry) => match append(&path, &entry) {
                        Ok(()) => {
                            if let Some(records) = &mut records {
                                records.add(entry);
                            }
                            None
                        }
                        Err(error) => Some(format!("Could not record history · {error}")),
                    },
                    Job::Clear => match fs::remove_file(&path) {
                        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                            Some(error.to_string())
                        }
                        _ => {
                            records = visible.then(Records::default);
                            Some("History deleted".into())
                        }
                    },
                    Job::Export(destination) => match export(&path, &destination) {
                        Ok(()) => Some(format!("Exported to {}", destination.display())),
                        Err(error) => Some(format!("Could not export history · {error}")),
                    },
                };
                if let Some(records) = &records {
                    reports.send_replace(records.report(notice));
                } else if let Some(message) = notice {
                    tracing::warn!(%message, "History update");
                }
            }
        });
        Self {
            jobs,
            report,
            previous: None,
            pending: None,
            recorded_track: false,
            heard_ms: 0,
            session: None,
            last_listened: None,
            writer,
            writer_requested: None,
        }
    }

    pub fn writer_active(&self) -> bool {
        *self.writer.borrow()
    }

    pub fn sample(&mut self, enabled: bool, player: Option<&Snapshot>, now: Instant) {
        if !enabled || player.is_none() {
            self.flush();
            if self.writer_requested.take().is_some() {
                let _ = self.jobs.send(Job::Writer(false));
            }
            self.previous = None;
            self.recorded_track = false;
            self.heard_ms = 0;
            self.session = None;
            self.last_listened = None;
            return;
        }
        if !self.writer_active() {
            if player.is_some_and(|snapshot| snapshot.playback == Playback::Playing)
                && self.writer_requested.is_none_or(|last| {
                    now.saturating_duration_since(last) >= Duration::from_secs(5)
                })
            {
                self.writer_requested = Some(now);
                let _ = self.jobs.send(Job::Writer(true));
            }
            self.previous = None;
            return;
        }
        let next = player
            .filter(|s| !s.track.title.is_empty())
            .map(|player| Sample {
                clock: now,
                playing: player.playback == Playback::Playing,
                track: (
                    player.track.title.clone(),
                    player.track.artist.clone(),
                    player.track.album.clone(),
                ),
                position: player.position(now),
                rate: player.rate.abs(),
                owner: player.owner.clone(),
                id: player
                    .track
                    .id
                    .as_ref()
                    .map(ToString::to_string)
                    .filter(|id| id != "/org/mpris/MediaPlayer2/TrackList/NoTrack"),
                duration: player.track.duration_us,
                playback: player.playback,
            });
        let previous = self.previous.take();
        if let Some(before) = &previous {
            let changed = next.as_ref().is_none_or(|after| !before.same_track(after));
            if let Some(after) = &next {
                if let Some(ms) = listened(before, after).filter(|ms| *ms > 0) {
                    if self
                        .last_listened
                        .is_none_or(|last| now.saturating_duration_since(last).as_secs() >= 30 * 60)
                    {
                        self.session = Some(format!(
                            "{}-{}",
                            std::process::id(),
                            chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default()
                        ));
                    }
                    self.last_listened = Some(now);
                    self.heard_ms = self.heard_ms.saturating_add(ms);
                    let started = !self.recorded_track;
                    self.recorded_track = true;
                    let entry = self.entry(before);
                    entry.starts = entry.starts.saturating_add(u32::from(started));
                    entry.listened_ms = entry.listened_ms.saturating_add(ms);
                    if entry.listened_ms >= 10_000 {
                        self.flush();
                    }
                }
                if self.recorded_track
                    && now.saturating_duration_since(before.clock).as_secs() < 5
                    && before.owner == after.owner
                    && let Some(event) = playback_event(before, after, self.heard_ms)
                {
                    self.entry(before)
                        .events
                        .get_or_insert_with(Events::default)
                        .add(&event);
                }
            }
            if changed || next.as_ref().is_none_or(|after| !after.playing) {
                self.flush();
            }
            if changed
                || next
                    .as_ref()
                    .is_some_and(|after| after.playback == Playback::Stopped)
            {
                self.recorded_track = false;
                self.heard_ms = 0;
            }
        }
        self.previous = next;
    }

    fn entry(&mut self, sample: &Sample) -> &mut Entry {
        let date = chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false);
        let (title, artist, album) = &sample.track;
        if self.pending.as_ref().is_some_and(|entry| {
            entry.date.get(..13) != date.get(..13)
                || &entry.title != title
                || &entry.artist != artist
                || &entry.album != album
                || entry.session != self.session
        }) {
            self.flush();
        }
        let entry = self.pending.get_or_insert_with(|| Entry {
            title: title.clone(),
            artist: artist.clone(),
            album: album.clone(),
            events: Some(Events::default()),
            session: self.session.clone(),
            ..Entry::default()
        });
        entry.date = date;
        entry
    }

    pub fn flush(&mut self) {
        if let Some(entry) = self.pending.take() {
            let _ = self.jobs.send(Job::Record(entry));
        }
    }

    pub fn set_visible(&self, visible: bool) {
        let _ = self.jobs.send(Job::Visible(visible));
    }

    pub fn clear(&mut self) {
        self.pending = None;
        self.previous = None;
        self.recorded_track = false;
        self.heard_ms = 0;
        self.session = None;
        self.last_listened = None;
        let _ = self.jobs.send(Job::Clear);
    }

    pub fn export(&mut self, path: PathBuf) {
        self.flush();
        let _ = self.jobs.send(Job::Export(path));
    }
}

fn listened(before: &Sample, after: &Sample) -> Option<u64> {
    let wall = after
        .clock
        .saturating_duration_since(before.clock)
        .as_micros()
        .min(5_000_000) as i64;
    let advanced = after.position.saturating_sub(before.position);
    let expected = wall as f64 * before.rate;
    if !before.playing
        || !before.same_track(after)
        || wall == 0
        || advanced <= 0
        || advanced as f64 > expected + 700_000.
    {
        return None;
    }
    Some(((advanced as f64 / before.rate.max(0.01)) as u64).min(wall as u64) / 1000)
}

fn playback_event(before: &Sample, after: &Sample, heard_ms: u64) -> Option<Events> {
    let mut events = Events::default();
    if before.same_track(after) {
        match (before.playback, after.playback) {
            (Playback::Playing, Playback::Paused) => events.paused = 1,
            (Playback::Paused, Playback::Playing) => events.resumed = 1,
            _ => return None,
        }
    } else {
        let duration = before.duration.filter(|duration| *duration > 0)?;
        if !after.playing || !before.playing {
            return None;
        }
        let heard = i64::try_from(heard_ms)
            .unwrap_or(i64::MAX)
            .saturating_mul(1000);
        let remaining = duration.saturating_sub(before.position);
        let tail = 3_000_000.min(duration / 10);
        if remaining <= tail && heard >= duration.saturating_mul(4) / 5 {
            events.completed = 1;
        } else if remaining > tail {
            events.skipped = 1;
        } else {
            return None;
        }
    }
    Some(events)
}

#[derive(Default)]
struct Records {
    recent: BTreeMap<(String, String, String, String), Entry>,
    tracks: BTreeMap<String, u64>,
    favorite_counts: BTreeMap<String, u64>,
    artists: BTreeMap<String, u64>,
    total: u64,
    albums: BTreeMap<String, u64>,
    starts: u64,
    days: BTreeMap<chrono::NaiveDate, [u64; 24]>,
    observed_hours: BTreeMap<chrono::NaiveDate, u32>,
    session_days: BTreeMap<(chrono::NaiveDate, String), u64>,
    events: Option<Events>,
}

impl Records {
    fn add(&mut self, entry: Entry) {
        self.add_totals(&entry);
        use chrono::Timelike;
        if let Ok(stamp) = chrono::DateTime::parse_from_rfc3339(&entry.date) {
            if let Some(session) = entry.session.as_ref().filter(|_| entry.listened_ms > 0) {
                let total = self
                    .session_days
                    .entry((stamp.date_naive(), session.clone()))
                    .or_default();
                *total = total.saturating_add(entry.listened_ms);
            }
            *self.observed_hours.entry(stamp.date_naive()).or_default() |= 1 << stamp.hour();
            let hours = self.days.entry(stamp.date_naive()).or_default();
            hours[stamp.hour() as usize] =
                hours[stamp.hour() as usize].saturating_add(entry.listened_ms);
        }
        let key = (
            entry.date.get(..10).unwrap_or(&entry.date).to_owned(),
            entry.title.clone(),
            entry.artist.clone(),
            entry.album.clone(),
        );
        self.recent
            .entry(key)
            .and_modify(|e| {
                e.listened_ms = e.listened_ms.saturating_add(entry.listened_ms);
                e.starts = e.starts.saturating_add(entry.starts);
                merge_events(&mut e.events, &entry.events);
                if e.session != entry.session {
                    e.session = None;
                }
                if entry.date > e.date {
                    e.date.clone_from(&entry.date);
                }
            })
            .or_insert(entry);
    }

    fn add_totals(&mut self, entry: &Entry) {
        merge_events(&mut self.events, &entry.events);
        if entry.listened_ms == 0 {
            return;
        }
        self.total = self.total.saturating_add(entry.listened_ms);
        self.starts = self.starts.saturating_add(u64::from(entry.starts));
        if !entry.album.is_empty() {
            let album = self
                .albums
                .entry(format!("{} · {}", entry.album, entry.artist))
                .or_default();
            *album = album.saturating_add(entry.listened_ms);
        }
        let track = self
            .tracks
            .entry(format!("{} · {}", entry.title, entry.artist))
            .or_default();
        *track = track.saturating_add(entry.listened_ms);
        if entry.starts > 0 {
            let value = self
                .favorite_counts
                .entry(format!("{} · {}", entry.title, entry.artist))
                .or_default();
            *value = value.saturating_add(u64::from(entry.starts));
        }
        if !entry.artist.is_empty() {
            let artist = self.artists.entry(entry.artist.clone()).or_default();
            *artist = artist.saturating_add(entry.listened_ms);
        }
    }

    fn report(&self, notice: Option<String>) -> Report {
        let today = chrono::Local::now().date_naive();
        let mut periods: [Self; 5] = std::array::from_fn(|_| Self::default());
        let earliest = [
            Period::Today,
            Period::Week,
            Period::Month,
            Period::Quarter,
            Period::Year,
        ]
        .map(|period| {
            today
                .checked_sub_days(chrono::Days::new(period.days().unwrap_or_default()))
                .unwrap_or(today)
        });
        for entry in self.recent.values() {
            let Some(day) = entry
                .date
                .get(..10)
                .and_then(|date| chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d").ok())
            else {
                continue;
            };
            for (period, from) in periods.iter_mut().zip(earliest) {
                if (from..=today).contains(&day) {
                    period.add_totals(entry);
                    period.recent.insert(
                        (
                            day.to_string(),
                            entry.title.clone(),
                            entry.artist.clone(),
                            entry.album.clone(),
                        ),
                        entry.clone(),
                    );
                }
            }
        }
        let summaries = std::array::from_fn(|i| {
            if i == 0 {
                self.summary(
                    self.days.iter(),
                    &self.observed_hours,
                    today,
                    self.session_totals(None, today),
                )
            } else {
                let from = earliest[i - 1];
                let count = (today - from).num_days() as u64 + 1;
                let before = from
                    .checked_sub_days(chrono::Days::new(count))
                    .unwrap_or(from);
                let mut summary = periods[i - 1].summary(
                    self.days.range(from..=today),
                    &self.observed_hours,
                    today,
                    self.session_totals(Some(from), today),
                );
                summary.calendar_days = count;
                summary.previous_ms = Some(
                    self.days
                        .range(before..from)
                        .flat_map(|(_, hours)| hours)
                        .copied()
                        .fold(0, u64::saturating_add),
                );
                summary
            }
        });
        Report { summaries, notice }
    }

    fn session_totals(
        &self,
        from: Option<chrono::NaiveDate>,
        today: chrono::NaiveDate,
    ) -> (usize, u64) {
        let mut ids = std::collections::BTreeSet::new();
        let mut total = 0u64;
        for ((day, id), ms) in &self.session_days {
            if from.is_none_or(|from| *day >= from) && *day <= today {
                ids.insert(id);
                total = total.saturating_add(*ms);
            }
        }
        (ids.len(), total)
    }

    fn summary<'a>(
        &self,
        dates: impl Iterator<Item = (&'a chrono::NaiveDate, &'a [u64; 24])>,
        coverage: &BTreeMap<chrono::NaiveDate, u32>,
        today: chrono::NaiveDate,
        sessions: (usize, u64),
    ) -> Summary {
        let mut hours = [0u64; 24];
        let mut observed_hours = 0;
        let first = today
            .checked_sub_days(chrono::Days::new(364))
            .unwrap_or(today);
        let mut streak = 0;
        let mut longest_streak = 0;
        let mut last: Option<chrono::NaiveDate> = None;
        let mut activity = Vec::new();
        let mut peak = None;
        for (&day, values) in dates {
            observed_hours |= coverage.get(&day).copied().unwrap_or_default();
            for (slot, value) in hours.iter_mut().zip(values) {
                *slot = slot.saturating_add(*value);
            }
            let total = values.iter().copied().fold(0, u64::saturating_add);
            if total > 0 {
                if peak.is_none_or(|(_, maximum)| total > maximum) {
                    peak = Some((day, total));
                }
                streak = if last.and_then(|date| date.succ_opt()) == Some(day) {
                    streak + 1
                } else {
                    1
                };
                longest_streak = longest_streak.max(streak);
                last = Some(day);
            }
            if (first..=today).contains(&day) {
                activity.push((day, total));
            }
        }
        let top = |values: &BTreeMap<String, u64>| {
            let mut items: Vec<_> = values.iter().map(|(k, v)| (k.clone(), *v)).collect();
            items.sort_unstable_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
            items.truncate(10);
            items
        };
        let mut recent: Vec<_> = self.recent.values().collect();
        recent.sort_unstable_by(|a, b| b.date.cmp(&a.date).then_with(|| a.title.cmp(&b.title)));
        Summary {
            total_ms: self.total,
            tracks: top(&self.tracks),
            artists: top(&self.artists),
            albums: top(&self.albums),
            favorites: top(&self.favorite_counts),
            streak: if last == Some(today) || last.and_then(|date| date.succ_opt()) == Some(today) {
                streak
            } else {
                0
            },
            longest_streak,
            previous_ms: None,
            unique_tracks: self.tracks.len(),
            unique_artists: self.artists.len(),
            unique_albums: self.albums.len(),
            peak_day: peak.map(|(day, _)| day),
            peak_hour: hours
                .iter()
                .enumerate()
                .filter(|(_, count)| **count > 0)
                .max_by_key(|&(index, count)| (*count, std::cmp::Reverse(index)))
                .map(|(index, _)| index),
            starts: self.starts,
            events: self.events.clone(),
            average_session_ms: sessions.1.checked_div(sessions.0 as u64),
            sessions: (sessions.0 > 0).then_some(sessions.0),
            hours,
            observed_hours,
            activity,
            calendar_days: 365,
            recent: recent.into_iter().take(60).cloned().collect(),
        }
    }
}

fn read(path: &Path) -> Result<Records> {
    let file = match fs::File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Records::default()),
        Err(error) => return Err(error.into()),
    };
    let mut records = Records::default();
    for line in BufReader::new(file).lines() {
        if let Ok(entry) = serde_json::from_str(&line?) {
            records.add(entry);
        }
    }
    Ok(records)
}

fn history_lease(directory: &Path) -> Option<fs::File> {
    use std::os::unix::fs::OpenOptionsExt;
    fs::create_dir_all(directory).ok()?;
    let file = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .mode(0o600)
        .open(directory.join("history.lock"))
        .ok()?;
    file.try_lock().ok()?;
    Some(file)
}

fn append(path: &Path, entry: &Entry) -> Result<()> {
    use std::os::unix::fs::OpenOptionsExt;
    fs::create_dir_all(path.parent().context("Missing history directory")?)?;
    let mut line = serde_json::to_vec(entry)?;
    line.push(b'\n');
    fs::OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .open(path)?
        .write_all(&line)?;
    Ok(())
}

fn export(path: &Path, destination: &Path) -> Result<()> {
    let parent = destination
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut output = tempfile::NamedTempFile::new_in(parent)?;
    let records = read(path)?;
    match destination
        .extension()
        .and_then(|extension| extension.to_str())
    {
        Some("csv") => {
            writeln!(output, "date,title,artist,album,listened_ms,starts")?;
            for row in records.recent.values() {
                let quote = |value: &str| format!("\"{}\"", value.replace('"', "\"\""));
                writeln!(
                    output,
                    "{},{},{},{},{},{}",
                    quote(&row.date),
                    quote(&row.title),
                    quote(&row.artist),
                    quote(&row.album),
                    row.listened_ms,
                    row.starts
                )?;
            }
        }
        Some("json") => {
            let report = records.report(None);
            let summaries: Vec<_> = Period::ALL.into_iter().map(|period| {
                let summary = report.get(period);
                let activity: Vec<_> = summary.activity.iter()
                    .map(|(day, ms)| (day.to_string(), *ms)).collect();
                serde_json::json!({ "period": period.label(), "listened_ms": summary.total_ms,
                    "previous_ms": summary.previous_ms, "unique_tracks": summary.unique_tracks,
                    "starts": summary.starts, "streak": summary.streak, "longest_streak": summary.longest_streak,
                    "unique_artists": summary.unique_artists, "unique_albums": summary.unique_albums,
                    "peak_day": summary.peak_day.map(|day| day.to_string()), "peak_hour": summary.peak_hour,
                    "events": summary.events, "average_session_ms": summary.average_session_ms,
                    "favorites": summary.favorites, "tracks": summary.tracks, "artists": summary.artists,
                    "albums": summary.albums, "hours": summary.hours, "activity": activity })
            }).collect();
            serde_json::to_writer_pretty(&mut output, &summaries)?;
            output.write_all(b"\n")?;
        }
        _ => {
            for entry in records.recent.values() {
                serde_json::to_writer(&mut output, entry)?;
                output.write_all(b"\n")?;
            }
        }
    }
    output.as_file().sync_all()?;
    output
        .persist_noclobber(destination)
        .context("Use a new filename for the export")?;
    Ok(())
}

pub fn export_file(directory: &Path, destination: &Path) -> Result<()> {
    export(&directory.join("history.jsonl"), destination)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_instance_at_a_time_can_record_local_history() {
        let root = tempfile::tempdir().unwrap();
        let writer = history_lease(root.path()).unwrap();
        assert!(history_lease(root.path()).is_none());
        drop(writer);
        assert!(history_lease(root.path()).is_some());
    }
    #[test]
    fn legacy_preferences_preserve_consent_and_manual_requires_a_session_toggle() {
        assert!(Options::default().recording(false));
        assert!(toml::from_str::<Options>("").unwrap().uses_default());
        let legacy_on: Options = toml::from_str("enabled = true").unwrap();
        let legacy_off: Options = toml::from_str("enabled = false").unwrap();
        let manual: Options = toml::from_str("enabled = true\nmode = 'manual'").unwrap();
        let disabled: Options = toml::from_str("enabled = true\nmode = 'disabled'").unwrap();
        assert!(legacy_on.recording(false));
        assert!(!legacy_off.recording(true));
        assert!(!manual.recording(false));
        assert!(manual.recording(true));
        assert!(!disabled.recording(true));
    }

    #[test]
    fn period_statistics_keep_legacy_events_unknown_and_clip_session_duration() {
        let today = chrono::Local::now().date_naive();
        let date = |days| format!("{}T13:00:00Z", today - chrono::Days::new(days));
        let mut stats = Records::default();
        let old: Entry = serde_json::from_str(&format!(
            r#"{{"title":"Old","artist":"Artist","album":"Record","date":"{}","listened_ms":50}}"#,
            date(45)
        ))
        .unwrap();
        stats.add(old);
        assert!(stats.report(None).get(Period::Quarter).events.is_none());
        assert!(
            stats
                .report(None)
                .get(Period::Quarter)
                .average_session_ms
                .is_none()
        );
        stats.add(Entry {
            title: "New".into(),
            artist: "Artist".into(),
            album: "Record".into(),
            date: date(0),
            listened_ms: 200,
            starts: 1,
            session: Some("test".into()),
            events: Some(Events {
                completed: 1,
                ..Events::default()
            }),
        });
        let report = stats.report(None);
        let quarter = report.get(Period::Quarter);
        assert_eq!(
            (
                quarter.total_ms,
                quarter.unique_tracks,
                quarter.unique_artists,
                quarter.unique_albums
            ),
            (250, 2, 1, 1)
        );
        assert_eq!(quarter.peak_hour, Some(13));
        assert_eq!(quarter.events.as_ref().unwrap().completed, 1);
        assert_eq!(quarter.average_session_ms, Some(200));
        assert_eq!(report.get(Period::Month).total_ms, 200);
    }

    #[test]
    fn repeat_and_seek_do_not_imply_a_completed_track() {
        let mut before = Sample {
            clock: Instant::now(),
            playing: true,
            track: ("Song".into(), "Artist".into(), "".into()),
            position: 59_000_000,
            rate: 1.,
            owner: "one".into(),
            id: Some("song-a".into()),
            duration: Some(60_000_000),
            playback: Playback::Playing,
        };
        let mut after = before.clone();
        after.position = 0;
        assert!(playback_event(&before, &after, 60_000).is_none());
        after.id = Some("song-b".into());
        assert_eq!(
            playback_event(&before, &after, 58_000).unwrap().completed,
            1
        );
        assert!(playback_event(&before, &after, 12_000).is_none());
        before.position = 25_000_000;
        assert_eq!(playback_event(&before, &after, 25_000).unwrap().skipped, 1);
    }

    #[test]
    fn limits_tracked_playback_and_merges_sessions() {
        let clock = Instant::now();
        let mut old = Sample {
            clock,
            playing: true,
            track: ("track".into(), "artist".into(), "album".into()),
            position: 0,
            rate: 1.,
            owner: ":1.1".into(),
            id: None,
            duration: Some(20_000_000),
            playback: Playback::Playing,
        };
        let mut new = Sample {
            clock: clock + Duration::from_secs(1),
            playing: false,
            track: old.track.clone(),
            position: 800_000,
            playback: Playback::Paused,
            ..old.clone()
        };
        assert_eq!(listened(&old, &new), Some(800));
        new.position = 15_000_000;
        assert_eq!(listened(&old, &new), None);
        old.playing = false;
        assert_eq!(listened(&old, &new), None);
        let mut stats = Records::default();
        let entry = Entry {
            title: "track".into(),
            artist: "artist".into(),
            date: "2026-11-23".into(),
            listened_ms: 800,
            ..Entry::default()
        };
        stats.add(entry.clone());
        stats.add(entry);
        let result = stats.report(None);
        let report = result.get(Period::All);
        assert_eq!(report.recent.len(), 1);
        assert_eq!(report.total_ms, 1600);
    }
    #[test]
    fn export_has_one_aggregate_per_track_and_day() {
        let root = tempfile::tempdir().unwrap();
        let log = root.path().join("history.jsonl");
        let destination = root.path().join("export.jsonl");
        for date in [
            "2026-11-23T10:00:00-05:00",
            "2026-11-23T10:30:00-05:00",
            "2026-11-24T12:00:00-05:00",
        ] {
            append(
                &log,
                &Entry {
                    title: "Track".into(),
                    date: date.into(),
                    listened_ms: 1_500,
                    ..Entry::default()
                },
            )
            .unwrap();
        }
        export_file(root.path(), &destination).unwrap();
        let records: Vec<Entry> = fs::read_to_string(&destination)
            .unwrap()
            .lines()
            .map(|row| serde_json::from_str(row).unwrap())
            .collect();
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].listened_ms, 3_000);
        assert!(records[0].date.contains("10:30:00"));
        assert!(export_file(root.path(), &destination).is_err());
    }
}

#[cfg(test)]
mod wrapped_tests {
    use super::*;

    #[test]
    fn annual_summary_and_export_use_recorded_plays() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("history.jsonl");
        let day = chrono::Local::now().format("%Y-%m-%d").to_string();
        let entry = Entry {
            title: "Song, \"live\"".into(),
            date: format!("{day}T13:00:00Z"),
            listened_ms: 93_000,
            starts: 3,
            ..Entry::default()
        };
        append(&path, &entry).unwrap();
        let report = read(&path).unwrap().report(None);
        let year = report.get(Period::Year);
        assert_eq!(
            (year.total_ms, year.streak, year.longest_streak),
            (93_000, 1, 1)
        );
        assert_eq!(year.favorites[0].1, 3);
        let csv = dir.path().join("plays.csv");
        export(&path, &csv).unwrap();
        assert!(
            fs::read_to_string(csv)
                .unwrap()
                .contains("\"Song, \"\"live\"\"\"")
        );
        let json = dir.path().join("stats.json");
        export(&path, &json).unwrap();
        let stats: serde_json::Value = serde_json::from_slice(&fs::read(json).unwrap()).unwrap();
        assert_eq!(stats[5]["listened_ms"], 93_000);
        assert_eq!(stats[5]["period"], "Last 365 days");
    }
}

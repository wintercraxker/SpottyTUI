use std::{
    collections::BTreeMap,
    fs,
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    time::Instant,
};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use tokio::sync::{mpsc, watch};

use crate::player::{Playback, Snapshot};

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Options {
    pub enabled: bool,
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
}

#[derive(Clone, Default)]
pub struct Summary {
    pub total_ms: u64,
    pub tracks: Vec<(String, u64)>,
    pub artists: Vec<(String, u64)>,
    pub albums: Vec<(String, u64)>,
    pub unique_tracks: usize,
    pub starts: u64,
    pub hours: [u64; 24],
    pub activity: Vec<(chrono::NaiveDate, u64)>,
    pub recent: Vec<Entry>,
    pub favorites: Vec<(String, u64)>,
    pub streak: u32,
    pub longest_streak: u32,
    pub previous_ms: Option<u64>,
}

#[derive(Clone, Default)]
pub struct Report {
    summaries: [Summary; 5],
    pub notice: Option<String>,
}

#[derive(Clone, Copy)]
pub enum Period {
    All,
    Today,
    Week,
    Month,
    Year,
}

impl Period {
    const ALL: [Self; 5] = [Self::All, Self::Today, Self::Week, Self::Month, Self::Year];

    pub fn next(self) -> Self {
        Self::ALL[(self as usize + 1) % Self::ALL.len()]
    }

    pub fn label(self) -> &'static str {
        [
            "All time",
            "Today",
            "Last 7 days",
            "Last 30 days",
            "Last 365 days",
        ][self as usize]
    }

    fn days(self) -> Option<u64> {
        [None, Some(0), Some(6), Some(29), Some(364)][self as usize]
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
}

pub struct History {
    jobs: mpsc::UnboundedSender<Job>,
    pub report: watch::Receiver<Report>,
    previous: Option<Sample>,
    pending: Option<Entry>,
    recorded_track: Option<(String, String, String)>,
}

struct Sample {
    clock: Instant,
    playing: bool,
    track: (String, String, String),
    position: i64,
    rate: f64,
}

impl History {
    pub fn new(directory: PathBuf) -> Self {
        let (jobs, mut queue) = mpsc::unbounded_channel();
        let (reports, report) = watch::channel(Report::default());
        tokio::task::spawn_blocking(move || {
            let path = directory.join("history.jsonl");
            let mut records = None;
            let mut visible = false;
            while let Some(message) = queue.blocking_recv() {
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
            recorded_track: None,
        }
    }

    pub fn sample(&mut self, enabled: bool, player: Option<&Snapshot>, now: Instant) {
        if !enabled {
            self.previous = None;
            self.recorded_track = None;
            self.flush();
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
            });
        if let (Some(before), Some(after)) = (&self.previous, &next)
            && let Some(ms) = listened(before, after)
        {
            let date = chrono::Local::now()
                .format("%Y-%m-%dT%H:%M:%S%:z")
                .to_string();
            let (title, artist, album) = before.track.clone();
            let started = self.recorded_track.as_ref() != Some(&before.track);
            if self.pending.as_ref().is_some_and(|p| {
                p.date.get(..13) != date.get(..13)
                    || p.title != title
                    || p.artist != artist
                    || p.album != album
            }) {
                self.flush();
            }
            if started {
                self.recorded_track = Some((title.clone(), artist.clone(), album.clone()));
            }
            let entry = self.pending.get_or_insert_with(|| Entry {
                title: title.clone(),
                artist: artist.clone(),
                album: album.clone(),
                date: date.clone(),
                listened_ms: 0,
                starts: 0,
            });
            entry.starts += u32::from(started);
            entry.listened_ms = entry.listened_ms.saturating_add(ms);
            entry.date = date;
            if entry.listened_ms >= 10_000 {
                self.flush();
            }
        }
        if self.previous.as_ref().is_some_and(|before| {
            next.as_ref()
                .is_none_or(|next| next.track != before.track || !next.playing)
        }) {
            self.flush();
        }
        self.previous = next;
    }

    pub fn flush(&mut self) {
        if let Some(entry) = self.pending.take().filter(|e| e.listened_ms != 0) {
            let _ = self.jobs.send(Job::Record(entry));
        }
    }

    pub fn set_visible(&self, visible: bool) {
        let _ = self.jobs.send(Job::Visible(visible));
    }

    pub fn clear(&mut self) {
        self.pending = None;
        self.previous = None;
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
        || before.track != after.track
        || wall == 0
        || advanced <= 0
        || advanced as f64 > expected + 700_000.
    {
        return None;
    }
    Some(((advanced as f64 / before.rate.max(0.01)) as u64).min(wall as u64) / 1000)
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
}

impl Records {
    fn add(&mut self, entry: Entry) {
        self.add_totals(&entry);
        use chrono::Timelike;
        if let Ok(stamp) = chrono::DateTime::parse_from_rfc3339(&entry.date) {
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
                if entry.date > e.date {
                    e.date.clone_from(&entry.date);
                }
            })
            .or_insert(entry);
    }

    fn add_totals(&mut self, entry: &Entry) {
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
        let artist = self.artists.entry(entry.artist.clone()).or_default();
        *artist = artist.saturating_add(entry.listened_ms);
    }

    fn report(&self, notice: Option<String>) -> Report {
        let today = chrono::Local::now().date_naive();
        let mut periods: [Self; 4] = std::array::from_fn(|_| Self::default());
        let earliest = [Period::Today, Period::Week, Period::Month, Period::Year].map(|period| {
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
                self.summary(self.days.iter(), today)
            } else {
                let from = earliest[i - 1];
                let count = (today - from).num_days() as u64 + 1;
                let before = from
                    .checked_sub_days(chrono::Days::new(count))
                    .unwrap_or(from);
                let mut summary = periods[i - 1].summary(self.days.range(from..=today), today);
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

    fn summary<'a>(
        &self,
        dates: impl Iterator<Item = (&'a chrono::NaiveDate, &'a [u64; 24])>,
        today: chrono::NaiveDate,
    ) -> Summary {
        let mut hours = [0u64; 24];
        let first = today
            .checked_sub_days(chrono::Days::new(34))
            .unwrap_or(today);
        let mut streak = 0;
        let mut longest_streak = 0;
        let mut last: Option<chrono::NaiveDate> = None;
        let mut activity = Vec::new();
        for (&day, values) in dates {
            for (slot, value) in hours.iter_mut().zip(values) {
                *slot = slot.saturating_add(*value);
            }
            let total = values.iter().copied().fold(0, u64::saturating_add);
            if total > 0 {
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
            starts: self.starts,
            hours,
            activity,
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
    use std::time::Duration;

    #[test]
    fn limits_tracked_playback_and_merges_sessions() {
        let clock = Instant::now();
        let mut old = Sample {
            clock,
            playing: true,
            track: ("track".into(), "artist".into(), "album".into()),
            position: 0,
            rate: 1.,
        };
        let mut new = Sample {
            clock: clock + Duration::from_secs(1),
            playing: false,
            track: old.track.clone(),
            position: 800_000,
            rate: 1.,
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
        assert_eq!(stats[4]["listened_ms"], 93_000);
        assert_eq!(stats[4]["period"], "Last 365 days");
    }
}

use std::{collections::BTreeMap, fs, io::ErrorKind, path::Path};

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};

use crate::player::Track;

const FILE: &str = "tracks.json";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Favorite,
    Mark,
    GoTo,
    Clear,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Entry {
    pub title: String,
    pub artist: String,
    pub favorite: bool,
    pub marker_us: Option<i64>,
}

#[derive(Default, Serialize, Deserialize)]
pub struct Collection(BTreeMap<String, Entry>);

impl Collection {
    pub fn load(directory: &Path) -> Result<Self> {
        match fs::read(directory.join(FILE)) {
            Ok(data) => serde_json::from_slice(&data).context("Invalid local song collection"),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(error.into()),
        }
    }

    pub fn update(directory: &Path, track: &Track, action: Action, position: i64) -> Result<Entry> {
        let key = key(track)?;
        if action != Action::GoTo {
            fs::create_dir_all(directory)?;
        }
        let lock = if action == Action::GoTo {
            None
        } else {
            let lock = fs::OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(false)
                .open(directory.join("tracks.lock"))?;
            lock.lock()?;
            Some(lock)
        };
        let mut collection = Self::load(directory)?;
        let entry = collection.0.entry(key.clone()).or_insert_with(|| Entry {
            title: track.title.clone(),
            artist: track.artist.clone(),
            ..Entry::default()
        });
        match action {
            Action::Favorite => entry.favorite = !entry.favorite,
            Action::Mark => entry.marker_us = Some(position),
            Action::Clear => entry.marker_us = None,
            Action::GoTo => return Ok(entry.clone()),
        }
        let state = entry.clone();
        if !state.favorite && state.marker_us.is_none() {
            collection.0.remove(&key);
        }
        let mut file = tempfile::NamedTempFile::new_in(directory)?;
        serde_json::to_writer(&mut file, &collection)?;
        file.as_file().sync_all()?;
        file.persist(directory.join(FILE))?;
        drop(lock);
        Ok(state)
    }

    pub fn favorites(&self) -> Vec<String> {
        let mut entries: Vec<_> = self
            .0
            .values()
            .filter(|entry| entry.favorite)
            .map(|entry| {
                if entry.artist.is_empty() {
                    entry.title.clone()
                } else {
                    format!("{}  ·  {}", entry.title, entry.artist)
                }
            })
            .collect();
        entries.sort_unstable();
        entries
    }
}

fn key(track: &Track) -> Result<String> {
    ensure!(
        !track.title.trim().is_empty() && !track.artist.trim().is_empty(),
        "A title and artist are required for local song data"
    );
    Ok(serde_json::to_string(&[
        &track.title,
        &track.artist,
        &track.album,
    ])?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn favorites_and_markers_are_local_and_independent() -> Result<()> {
        let root = tempfile::tempdir()?;
        let track = Track {
            title: "A song".into(),
            artist: "An artist".into(),
            ..Track::default()
        };
        let update = |action, position| Collection::update(root.path(), &track, action, position);
        assert!(update(Action::Favorite, 0)?.favorite);
        assert_eq!(
            update(Action::Mark, 14_000_000)?.marker_us,
            Some(14_000_000)
        );
        assert_eq!(update(Action::GoTo, 0)?.marker_us, Some(14_000_000));
        assert!(update(Action::Clear, 0)?.favorite);
        assert_eq!(Collection::load(root.path())?.favorites().len(), 1);
        assert!(!update(Action::Favorite, 0)?.favorite);
        assert!(Collection::load(root.path())?.favorites().is_empty());
        Ok(())
    }
}

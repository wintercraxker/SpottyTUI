use std::{io::Write, path::Path};

use anyhow::Result;
use zbus::{fdo::DBusProxy, names::OwnedBusName};

use crate::config::{General, SelectionMode};

pub const PREFIX: &str = "org.mpris.MediaPlayer2.";
const REMEMBERED_FILE: &str = "selected-player";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Policy {
    preferred: String,
    remembered: Option<String>,
    excluded: Vec<String>,
    mode: SelectionMode,
}

impl Policy {
    pub fn new(options: &General, remembered: Option<String>) -> Self {
        Self {
            preferred: options.preferred_player.clone(),
            excluded: options.excluded_players.clone(),
            mode: options.player_selection,
            remembered: remembered.filter(|_| options.remember_player),
        }
    }

    pub fn with_choice(mut self, manual_choice: Option<String>) -> Self {
        if let Some(choice) = manual_choice {
            self.remembered = Some(choice);
        }
        self
    }

    pub fn excluded(&self, name: &str) -> bool {
        self.excluded.iter().any(|entry| matches(name, entry))
    }

    fn priority(&self, name: &str) -> Option<u8> {
        if self.excluded(name) {
            return None;
        }
        if self
            .remembered
            .as_ref()
            .is_some_and(|choice| matches(name, choice))
        {
            return Some(0);
        }
        if self.mode == SelectionMode::Manual {
            return None;
        }
        Some(if matches(name, &self.preferred) {
            1
        } else if matches(name, "spotify") {
            2
        } else {
            3
        })
    }

    pub fn reacts_to_owner(
        &self,
        active: Option<&str>,
        name: &str,
        new_owner: &str,
        healthy: bool,
    ) -> bool {
        if !name.starts_with(PREFIX) {
            return false;
        }
        if active == Some(name) {
            return true;
        }
        !new_owner.is_empty()
            && self.priority(name).is_some_and(|incoming| {
                !healthy
                    || active
                        .and_then(|active| self.priority(active))
                        .is_none_or(|current| incoming < current)
            })
    }
}

pub fn load_choice(directory: &Path) -> Option<String> {
    let name = std::fs::read_to_string(directory.join(REMEMBERED_FILE)).ok()?;
    zbus::names::WellKnownName::try_from(name.as_str()).ok()?;
    name.starts_with(PREFIX).then_some(name)
}

pub fn save_choice(directory: &Path, name: &str) -> Result<()> {
    std::fs::create_dir_all(directory)?;
    let mut temporary = tempfile::NamedTempFile::new_in(directory)?;
    temporary.write_all(name.as_bytes())?;
    temporary.as_file().sync_all()?;
    temporary.persist(directory.join(REMEMBERED_FILE))?;
    Ok(())
}

pub fn clear_choice(directory: &Path) -> Result<()> {
    match std::fs::remove_file(directory.join(REMEMBERED_FILE)) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.into()),
    }
}

pub fn family(name: &str) -> &str {
    name.split_once(".instance")
        .map_or(name, |(family, _)| family)
}

pub async fn candidates(
    bus: &DBusProxy<'_>,
    policy: &Policy,
    include_all: bool,
) -> zbus::fdo::Result<Vec<OwnedBusName>> {
    let mut names: Vec<_> = bus
        .list_names()
        .await?
        .into_iter()
        .filter(|name| {
            let name = name.as_str();
            name.starts_with(PREFIX) && (include_all || policy.priority(name).is_some())
        })
        .collect();
    names.sort_by(|a, b| {
        let key = |name| policy.priority(name).unwrap_or(u8::MAX);
        key(a.as_str())
            .cmp(&key(b.as_str()))
            .then_with(|| a.as_str().cmp(b.as_str()))
    });
    Ok(names)
}

fn matches(name: &str, target: &str) -> bool {
    let suffix = name.strip_prefix(PREFIX).unwrap_or(name);
    let target = target.strip_prefix(PREFIX).unwrap_or(target);
    suffix == target
        || suffix
            .strip_prefix(target)
            .is_some_and(|tail| tail.starts_with('.'))
}

pub fn label(name: &str) -> String {
    if matches(name, "spotify") {
        "Spotify".into()
    } else {
        name.strip_prefix(PREFIX).unwrap_or(name).into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn policy_prioritizes_spotify_only_over_fallback_and_respects_explicit_choice() {
        let spotify = "org.mpris.MediaPlayer2.spotify.instance1";
        let browser = "org.mpris.MediaPlayer2.brave.instance4";
        let vlc = "org.mpris.MediaPlayer2.vlc";
        let config = General::default();
        let automatic = Policy::new(&config, None);
        assert!(automatic.reacts_to_owner(Some(browser), spotify, ":1.7", true));
        assert!(!automatic.reacts_to_owner(Some(browser), vlc, ":1.8", true));
        assert!(automatic.reacts_to_owner(Some(browser), browser, "", true));
        let remembered = Policy::new(&config, Some(family(browser).into()));
        assert!(!remembered.reacts_to_owner(Some(browser), spotify, ":1.7", true));
        assert_eq!(
            remembered.priority("org.mpris.MediaPlayer2.brave.instance9"),
            Some(0)
        );
        let manual = Policy::new(
            &General {
                player_selection: SelectionMode::Manual,
                excluded_players: vec!["brave".into()],
                ..config
            },
            Some(family(browser).into()),
        );
        assert_eq!(manual.priority(browser), None);
        assert_eq!(manual.priority(spotify), None);
    }

    #[test]
    fn remembers_only_a_valid_mpris_service_and_can_forget_it() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let name = "org.mpris.MediaPlayer2.spotify";
        save_choice(dir.path(), name)?;
        assert_eq!(load_choice(dir.path()).as_deref(), Some(name));
        clear_choice(dir.path())?;
        assert!(load_choice(dir.path()).is_none());
        Ok(())
    }
}

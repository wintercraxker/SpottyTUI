use std::{
    fs,
    io::{ErrorKind, Read, Write},
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, ensure};
use toml::Value;
use toml_edit::{DocumentMut, Item, Table, TableLike};

use super::Config;

pub struct Store {
    path: PathBuf,
    persisted: Option<String>,
    observed: Option<String>,
    pub revision: u64,
    stamp: Option<Stamp>,
}

fn is_credential_path(path: &Path) -> bool {
    path.file_name()
        .is_some_and(|name| name == "credentials.toml" || name == "credentials.lock")
        || path
            .canonicalize()
            .ok()
            .and_then(|path| {
                path.file_name()
                    .map(|name| name == "credentials.toml" || name == "credentials.lock")
            })
            .unwrap_or(false)
}

impl Store {
    pub fn open(path: PathBuf, required: bool) -> Result<(Self, Config, Option<String>)> {
        anyhow::ensure!(
            !is_credential_path(&path),
            "Last.fm credential files cannot be used as configuration"
        );
        let stamp = stamp(&path)?;
        let persisted = read(&path)?;
        ensure!(
            !required || persisted.is_some(),
            "Configuration not found at {}",
            path.display()
        );
        let (config, warning) = match decode(persisted.as_deref()) {
            Ok(config) => (config, None),
            Err(error) => {
                tracing::warn!(%error, "Invalid configuration");
                let mut defaults = Config::default();
                defaults
                    .history
                    .set_tracking(crate::history::Tracking::Disabled);
                (
                    defaults,
                    Some("Invalid configuration · local tracking paused".into()),
                )
            }
        };
        Ok((
            Self {
                path,
                observed: persisted.clone(),
                persisted,
                revision: 0,
                stamp,
            },
            config,
            warning,
        ))
    }

    pub fn export(&self, config: &Config, destination: &Path) -> Result<()> {
        anyhow::ensure!(
            !is_credential_path(destination),
            "Choose a different path for the configuration export"
        );
        let directory = destination
            .parent()
            .filter(|path| !path.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let mut output = tempfile::NamedTempFile::new_in(directory)?;
        let data = match &self.persisted {
            Some(source) => {
                Config::parse(source)?;
                let mut document: DocumentMut = toml::to_string_pretty(config)?.parse()?;
                let saved: DocumentMut = source.parse()?;
                merge_tables(document.as_table_mut(), saved.as_table());
                document.to_string()
            }
            None => toml::to_string_pretty(config)?,
        };
        output.write_all(data.as_bytes())?;
        output.as_file().sync_all()?;
        output.persist_noclobber(destination)?;
        Ok(())
    }

    pub fn import(&mut self, source: &Path) -> Result<()> {
        anyhow::ensure!(
            !is_credential_path(source),
            "Last.fm credential files cannot be imported as configuration"
        );
        let data =
            read(source)?.with_context(|| format!("No configuration at {}", source.display()))?;
        Config::parse(&data)?;
        self.replace(data, self.revision)
    }

    pub fn has_file(&self) -> bool {
        self.persisted.is_some()
    }

    pub fn reload(&mut self) -> Result<Option<Config>> {
        let stamp = stamp(&self.path)?;
        if stamp == self.stamp {
            return Ok(None);
        }
        let current = read(&self.path)?;
        self.stamp = stamp;
        if self.observed == current {
            return Ok(None);
        }
        self.observed = current.clone();
        let config = decode(current.as_deref())?;
        self.persisted = current;
        self.revision += 1;
        Ok(Some(config))
    }

    pub fn save(&mut self, config: &Config, revision: u64) -> Result<()> {
        config.validate()?;
        let data = render(config, self.persisted.as_deref())?;
        self.replace(data, revision)
    }

    fn replace(&mut self, data: String, revision: u64) -> Result<()> {
        ensure!(
            revision == self.revision && read(&self.path)? == self.persisted,
            "Configuration changed on disk. Reopen these settings after fixing the file."
        );
        let destination = match fs::canonicalize(&self.path) {
            Ok(path) => path,
            Err(error) if error.kind() == ErrorKind::NotFound => self.path.clone(),
            Err(error) => return Err(error).context("Could not resolve configuration path"),
        };
        let parent = destination
            .parent()
            .filter(|path| !path.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        fs::create_dir_all(parent)?;
        let mut file = tempfile::NamedTempFile::new_in(parent)?;
        if let Ok(info) = fs::metadata(&self.path) {
            file.as_file().set_permissions(info.permissions())?;
        }
        file.write_all(data.as_bytes())?;
        file.as_file().sync_all()?;
        ensure!(
            read(&self.path)? == self.persisted,
            "Configuration changed during save"
        );
        file.persist(&destination)
            .with_context(|| format!("Cannot save {}", self.path.display()))?;
        self.stamp = stamp(&self.path).ok().flatten();
        self.observed = Some(data.clone());
        self.persisted = Some(data);
        self.revision += 1;
        Ok(())
    }
}

#[derive(PartialEq, Eq)]
struct Stamp {
    inode: u64,
    device: u64,
    bytes: u64,
    changed: (i64, i64),
    modified: (i64, i64),
}

fn stamp(path: &Path) -> Result<Option<Stamp>> {
    use std::os::unix::fs::MetadataExt;

    match fs::metadata(path) {
        Ok(info) => Ok(Some(Stamp {
            inode: info.ino(),
            device: info.dev(),
            bytes: info.len(),
            changed: (info.ctime(), info.ctime_nsec()),
            modified: (info.mtime(), info.mtime_nsec()),
        })),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

fn merge_tables(target: &mut dyn TableLike, source: &dyn TableLike) {
    for (key, value) in source.iter() {
        match (
            target.get_mut(key).and_then(Item::as_table_like_mut),
            value.as_table_like(),
        ) {
            (Some(current), Some(saved)) => merge_tables(current, saved),
            _ => {
                target.insert(key, value.clone());
            }
        }
    }
}

fn render(config: &Config, source: Option<&str>) -> Result<String> {
    let encoded = toml::to_string_pretty(config)?;
    let Some(source) = source else {
        return Ok(encoded);
    };
    let (Ok(mut document), Ok(prior)) = (source.parse::<DocumentMut>(), Config::parse(source))
    else {
        return Ok(encoded);
    };
    let before: toml::Table = toml::from_str(&toml::to_string(&prior)?)?;
    let after: toml::Table = toml::from_str(&encoded)?;
    let template: DocumentMut = encoded.parse()?;
    patch(
        document.as_table_mut(),
        &before,
        &after,
        template.as_table(),
    );
    Ok(document.to_string())
}

fn patch(target: &mut dyn TableLike, before: &toml::Table, after: &toml::Table, template: &Table) {
    for (key, new) in after {
        let old = before.get(key);
        if old == Some(new) {
            continue;
        }
        let Some(source) = template.get(key) else {
            continue;
        };
        if let (Some(new), Some(source)) = (new.as_table(), source.as_table()) {
            if target.get(key).is_none() {
                target.insert(key, Item::Table(Table::new()));
            }
            if let Some(child) = target.get_mut(key).and_then(Item::as_table_like_mut) {
                let empty = toml::Table::new();
                patch(
                    child,
                    old.and_then(Value::as_table).unwrap_or(&empty),
                    new,
                    source,
                );
            }
        } else {
            let mut updated = source.clone();
            if let Some(decor) = target
                .get(key)
                .and_then(Item::as_value)
                .map(|v| v.decor().clone())
                && let Some(value) = updated.as_value_mut()
            {
                *value.decor_mut() = decor;
            }
            if let Some(existing) = target.get_mut(key) {
                *existing = updated;
            } else {
                target.insert(key, updated);
            }
        }
    }
    for key in before.keys().filter(|key| !after.contains_key(*key)) {
        target.remove(key);
    }
}

fn decode(data: Option<&str>) -> Result<Config> {
    data.map(Config::parse)
        .transpose()
        .map(Option::unwrap_or_default)
}

fn read(path: &Path) -> Result<Option<String>> {
    match fs::metadata(path) {
        Ok(info) => ensure!(info.is_file(), "Configuration must be a regular file"),
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(error).with_context(|| format!("Cannot access {}", path.display()));
        }
    }
    let mut data = String::new();
    fs::File::open(path)?
        .take(1024 * 1024 + 1)
        .read_to_string(&mut data)?;
    ensure!(data.len() <= 1024 * 1024, "Configuration exceeds 1 MiB");
    Ok(Some(data))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::View;

    #[test]
    fn saves_and_reloads_without_losing_unknown_fields() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        fs::write(
            &path,
            "# keep this\n[views.mini] # viewport\nmax_width = 29\nfuture = 13 # keep too\n[keybindings]\nnext=['j']\n[controls]\nvolume_step=5 # adjust",
        )
        .unwrap();
        let (mut store, mut config, _) = Store::open(path.clone(), true).unwrap();
        config.views.get_mut(View::Mini).max_width = None;
        config.controls.volume_step = 7;
        store.save(&config, 0).unwrap();
        let written = fs::read_to_string(&path).unwrap();
        assert!(written.contains("future = 13 # keep too"));
        assert!(written.contains("# keep this") && written.contains("# viewport"));
        assert!(written.contains("volume_step=7 # adjust"), "{written}");
        let parsed = Config::parse(&written).unwrap();
        assert!(parsed.views.get(View::Mini).max_width.is_none());
        assert_eq!(
            parsed
                .keybindings
                .keys(crate::input::Action::Player(crate::player::Command::Next)),
            ["J"]
        );

        fs::write(&path, "[general]\nrefresh_interval_ms = 0").unwrap();
        assert!(store.reload().is_err());
        assert!(store.reload().unwrap().is_none());
        assert!(store.save(&config, 1).is_err());
        fs::write(&path, "[general]\ndefault_view = 'focus'").unwrap();
        assert_eq!(
            store.reload().unwrap().unwrap().general.default_view,
            View::Focus
        );
        assert!(store.save(&config, 1).is_err());
    }
    #[test]
    fn imports_and_exports_cannot_treat_the_lastfm_store_as_a_profile() {
        let root = tempfile::tempdir().unwrap();
        let config = root.path().join("config.toml");
        let (mut store, preferences, _) = Store::open(config, false).unwrap();
        let private = root.path().join("credentials.toml");
        assert!(store.export(&preferences, &private).is_err());
        std::fs::write(&private, "api_key = 'test fixture'").unwrap();
        assert!(Store::open(private.clone(), false).is_err());
        assert!(store.import(&private).is_err());
        let renamed = root.path().join("profile.toml");
        std::fs::copy(&private, &renamed).unwrap();
        assert!(store.import(&renamed).is_err());
        assert!(Config::parse("[lastfm]\napi_shared_secret = 'test fixture'").is_err());
    }
}

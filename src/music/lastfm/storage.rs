//! Last.fm credentials live outside the application configuration and its exports.
use super::{Credentials, SecretField, Session, Storage, valid_key, valid_opaque_key};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, DirBuilder, File, OpenOptions},
    io::{ErrorKind, Read, Write},
    os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    sync::Arc,
};

const LIMIT: u64 = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Error {
    MissingKey,
    MissingSecret,
    InvalidKey,
    InvalidSecret,
    Authorization,
    Permissions,
    Read,
    Write,
    Busy,
    InvalidFile,
    Changed,
    Environment,
    Keyring,
    MigrationConflict,
    NoMigration,
}

impl Error {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::MissingKey => "Enter the Last.fm API Key",
            Self::MissingSecret => "Enter the Last.fm API Shared Secret",
            Self::InvalidKey => "Invalid API Key · use 32 hexadecimal characters",
            Self::InvalidSecret => "Invalid API Shared Secret · use 32 hexadecimal characters",
            Self::Authorization => "Authorization required",
            Self::Permissions => {
                "Invalid file permissions · credentials must be owned by you with mode 600"
            }
            Self::Read => "Unable to read credentials file",
            Self::Write => "Unable to write credentials file",
            Self::Busy => "Another Spotty process is using the private store · try again",
            Self::InvalidFile => "Invalid Last.fm credentials file",
            Self::Changed => "API credentials changed · authorize the account again",
            Self::Environment => {
                "Remove the environment-supplied credentials or session externally"
            }
            Self::Keyring => {
                "Secret Service unavailable · check secret-tool and unlock your keyring"
            }
            Self::MigrationConflict => {
                "Local credentials already exist · disconnect them before importing"
            }
            Self::NoMigration => "No previous Last.fm credentials found in Secret Service",
        }
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.label())
    }
}

impl std::error::Error for Error {}

type Result<T> = std::result::Result<T, Error>;

#[derive(Clone, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Record {
    api_key: Option<String>,
    api_shared_secret: Option<String>,
    username: Option<String>,
    session_key: Option<String>,
    session_api_key_id: Option<String>,
}

impl Record {
    pub(super) fn has(&self, field: SecretField) -> bool {
        match field {
            SecretField::Key => self.api_key.is_some(),
            SecretField::SharedSecret => self.api_shared_secret.is_some(),
        }
    }

    pub(super) fn set(&mut self, field: SecretField, value: String) -> Result<()> {
        let value = value.trim().to_owned();
        validate_field(field, &value)?;
        let current = match field {
            SecretField::Key => &mut self.api_key,
            SecretField::SharedSecret => &mut self.api_shared_secret,
        };
        if current.as_ref() != Some(&value) {
            *current = Some(value);
            self.username = None;
            self.session_key = None;
            self.session_api_key_id = None;
        }
        Ok(())
    }

    pub(super) fn credentials(&self) -> Result<Credentials> {
        if let Some(credentials) = Credentials::from_env() {
            return credentials;
        }
        Ok(Credentials {
            key: self.api_key.clone().ok_or(Error::MissingKey)?,
            secret: self.api_shared_secret.clone().ok_or(Error::MissingSecret)?,
        })
    }

    pub(super) fn session(&self, credentials: &Credentials) -> Result<Session> {
        if let Ok(key) = std::env::var("SPOTTY_LASTFM_SESSION") {
            let name = std::env::var("SPOTTY_LASTFM_USERNAME").unwrap_or_default();
            let session = Session { name, key };
            return validate_session(&session).map(|()| session);
        }
        self.saved_session(credentials)
    }

    fn saved_session(&self, credentials: &Credentials) -> Result<Session> {
        if self.session_api_key_id.as_deref() != Some(&key_id(&credentials.key)) {
            return Err(Error::Authorization);
        }
        Ok(Session {
            name: self.username.clone().ok_or(Error::Authorization)?,
            key: self.session_key.clone().ok_or(Error::Authorization)?,
        })
    }

    pub(super) fn set_session(&mut self, api_key: &str, session: Session) -> Result<()> {
        validate_session(&session)?;
        self.username = Some(session.name);
        self.session_key = Some(session.key);
        self.session_api_key_id = Some(key_id(api_key));
        Ok(())
    }

    pub(super) fn merge_legacy(&mut self, mut source: Self) -> Result<()> {
        let conflict = |incoming: &Option<String>, current: &Option<String>| {
            incoming
                .as_ref()
                .zip(current.as_ref())
                .is_some_and(|(a, b)| a != b)
        };
        if conflict(&source.api_key, &self.api_key)
            || conflict(&source.api_shared_secret, &self.api_shared_secret)
        {
            return Err(Error::MigrationConflict);
        }
        if source.api_key.is_none() {
            source.api_key = self.api_key.clone();
        }
        if source.api_shared_secret.is_none() {
            source.api_shared_secret = self.api_shared_secret.clone();
        }
        if self.session_key.is_some() {
            if conflict(&source.session_api_key_id, &self.session_api_key_id)
                || conflict(&source.username, &self.username)
            {
                return Err(Error::MigrationConflict);
            }
            source.username = self.username.clone();
            source.session_key = self.session_key.clone();
            source.session_api_key_id = self.session_api_key_id.clone();
        }
        if let Some(key) = &source.api_key
            && let Some(id) = &source.session_api_key_id
            && key_id(key) != *id
        {
            return Err(Error::MigrationConflict);
        }
        *self = source;
        Ok(())
    }

    pub(super) fn decode(bytes: &[u8]) -> Result<Self> {
        let text = std::str::from_utf8(bytes).map_err(|_| Error::InvalidFile)?;
        let record: Self = toml::from_str(text).map_err(|_| Error::InvalidFile)?;
        for (field, value) in [
            (SecretField::Key, record.api_key.as_deref()),
            (
                SecretField::SharedSecret,
                record.api_shared_secret.as_deref(),
            ),
        ] {
            if let Some(value) = value {
                validate_field(field, value)?;
            }
        }
        match (
            &record.username,
            &record.session_key,
            &record.session_api_key_id,
        ) {
            (None, None, None) => {}
            (Some(name), Some(key), Some(id))
                if valid_name(name)
                    && valid_opaque_key(key)
                    && id.len() == 64
                    && id.bytes().all(|c| c.is_ascii_hexdigit()) => {}
            _ => return Err(Error::InvalidFile),
        }
        Ok(record)
    }

    pub(super) fn encode(&self) -> Result<String> {
        toml::to_string(self).map_err(|_| Error::Write)
    }
}

pub(super) fn validate_field(field: SecretField, value: &str) -> Result<()> {
    if valid_key(value) {
        return Ok(());
    }
    Err(match field {
        SecretField::Key => Error::InvalidKey,
        SecretField::SharedSecret => Error::InvalidSecret,
    })
}

fn valid_name(name: &str) -> bool {
    !name.trim().is_empty() && name.len() <= 120 && !name.chars().any(char::is_control)
}

pub(super) fn validate_session(session: &Session) -> Result<()> {
    if valid_name(&session.name) && valid_opaque_key(&session.key) {
        Ok(())
    } else {
        Err(Error::Authorization)
    }
}

pub(super) fn key_id(key: &str) -> String {
    crate::artwork::checksum(key.as_bytes())
}

#[derive(Clone)]
pub(super) struct Vault(Arc<Path>);

impl Vault {
    pub(super) fn new(path: PathBuf) -> Self {
        Self(path.into())
    }

    pub(super) async fn read(&self, storage: Storage) -> Result<Record> {
        if storage == Storage::SecretService {
            return super::keyring::read().await;
        }
        let path = self.0.clone();
        tokio::task::spawn_blocking(move || read_local(&path))
            .await
            .map_err(|_| Error::Read)?
    }

    pub(super) async fn change(
        &self,
        storage: Storage,
        update: impl FnOnce(&mut Record) -> Result<()> + Send + 'static,
    ) -> Result<bool> {
        let path = self.0.clone();
        if storage == Storage::SecretService {
            let _lock =
                tokio::task::spawn_blocking(move || lock_file(&path.with_extension("lock")))
                    .await
                    .map_err(|_| Error::Write)??;
            let current = super::keyring::read().await?;
            let mut next = current.clone();
            update(&mut next)?;
            if next == current {
                return Ok(false);
            }
            super::keyring::save(&next).await?;
            return Ok(true);
        }
        tokio::task::spawn_blocking(move || {
            let _lock = lock_file(&path.with_extension("lock"))?;
            let current = read_local(&path)?;
            let mut next = current.clone();
            update(&mut next)?;
            if next == current {
                return Ok(false);
            }
            save_local(&path, &next)?;
            Ok(true)
        })
        .await
        .map_err(|_| Error::Write)?
    }

    pub(super) async fn disconnect(&self, storage: Storage) -> Result<()> {
        if Credentials::from_env().is_some() || std::env::var_os("SPOTTY_LASTFM_SESSION").is_some()
        {
            return Err(Error::Environment);
        }
        let path = self.0.clone();
        if storage == Storage::SecretService {
            let _lock =
                tokio::task::spawn_blocking(move || lock_file(&path.with_extension("lock")))
                    .await
                    .map_err(|_| Error::Write)??;
            return super::keyring::clear().await;
        }
        tokio::task::spawn_blocking(move || {
            if !check_directory(parent(&path)?, false)? {
                return Ok(());
            }
            let _lock = lock_file(&path.with_extension("lock"))?;
            if private_file(&path, false)?.is_some() {
                fs::remove_file(&path).map_err(|_| Error::Write)?;
                sync_directory(&path)?;
            }
            Ok(())
        })
        .await
        .map_err(|_| Error::Write)?
    }
}

fn parent(path: &Path) -> Result<&Path> {
    path.parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .ok_or(Error::Write)
}

fn owned_by_user(metadata: &fs::Metadata) -> bool {
    // SAFETY: geteuid takes no arguments and returns the current process's effective UID.
    metadata.uid() == unsafe { libc::geteuid() }
}

fn check_directory(path: &Path, create: bool) -> Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => {
            if !metadata.is_dir() || !owned_by_user(&metadata) || metadata.mode() & 0o022 != 0 {
                return Err(Error::Permissions);
            }
        }
        Err(error) if error.kind() == ErrorKind::NotFound && create => {
            fs::create_dir_all(parent(path)?).map_err(|_| Error::Write)?;
            match DirBuilder::new().mode(0o700).create(path) {
                Ok(()) => {}
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
                Err(_) => return Err(Error::Write),
            }
            return check_directory(path, false);
        }
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(false),
        Err(_) => return Err(Error::Read),
    }
    Ok(true)
}

fn private_file(path: &Path, create: bool) -> Result<Option<File>> {
    let opened = OpenOptions::new()
        .read(true)
        .write(create)
        .create(create)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path);
    let file = match opened {
        Ok(file) => file,
        Err(error) if error.raw_os_error() == Some(libc::ELOOP) => return Err(Error::Permissions),
        Err(error) if error.kind() == ErrorKind::NotFound && !create => return Ok(None),
        Err(error) if error.kind() == ErrorKind::PermissionDenied => {
            return Err(Error::Permissions);
        }
        Err(_) if create => return Err(Error::Write),
        Err(_) => return Err(Error::Read),
    };
    let metadata = file.metadata().map_err(|_| Error::Read)?;
    if !metadata.is_file()
        || !owned_by_user(&metadata)
        || metadata.nlink() > 1
        || metadata.permissions().mode() & 0o7777 != 0o600
    {
        return Err(Error::Permissions);
    }
    Ok(Some(file))
}

pub(super) fn lock_file(path: &Path) -> Result<File> {
    if !check_directory(parent(path)?, true)? {
        return Err(Error::Write);
    }
    let file = private_file(path, true)?.ok_or(Error::Write)?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(std::fs::TryLockError::WouldBlock) => Err(Error::Busy),
        Err(_) => Err(Error::Write),
    }
}

fn read_local(path: &Path) -> Result<Record> {
    if !check_directory(parent(path)?, false)? {
        return Ok(Record::default());
    }
    let Some(file) = private_file(path, false)? else {
        return Ok(Record::default());
    };
    let mut bytes = Vec::new();
    file.take(LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Error::Read)?;
    if bytes.len() as u64 > LIMIT {
        return Err(Error::InvalidFile);
    }
    Record::decode(&bytes)
}

fn sync_directory(path: &Path) -> Result<()> {
    File::open(parent(path)?)
        .and_then(|dir| dir.sync_all())
        .map_err(|_| Error::Write)
}

fn save_local(path: &Path, record: &Record) -> Result<()> {
    let mut staging = tempfile::NamedTempFile::new_in(parent(path)?).map_err(|_| Error::Write)?;
    staging
        .as_file()
        .set_permissions(fs::Permissions::from_mode(0o600))
        .map_err(|_| Error::Write)?;
    staging
        .write_all(record.encode()?.as_bytes())
        .map_err(|_| Error::Write)?;
    staging.as_file().sync_all().map_err(|_| Error::Write)?;
    staging.persist(path).map_err(|_| Error::Write)?;
    sync_directory(path)?;
    if &read_local(path)? != record {
        return Err(Error::Write);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    const KEY: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const SECRET: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    const SESSION: &str = "Opaque-Session-Key_With-Uppercase";

    #[tokio::test]
    async fn local_store_reopens_all_fields_and_replaces_atomically() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("spotty-tui/credentials.toml");
        let vault = Vault::new(path.clone());
        assert!(vault.read(Storage::Local).await.unwrap() == Record::default());
        assert!(!path.exists());
        vault
            .change(Storage::Local, |record| {
                record.set(SecretField::Key, KEY.into())
            })
            .await
            .unwrap();
        let initial = fs::metadata(&path).unwrap();
        assert_eq!(initial.mode() & 0o777, 0o600);

        let open_before_replace = File::open(&path).unwrap();
        let reopened = Vault::new(path.clone());
        reopened
            .change(Storage::Local, |record| {
                record.set(SecretField::SharedSecret, SECRET.into())?;
                let application = Credentials {
                    key: KEY.into(),
                    secret: SECRET.into(),
                };
                record.set_session(
                    &application.key,
                    Session {
                        name: "Test Account".into(),
                        key: SESSION.into(),
                    },
                )
            })
            .await
            .unwrap();
        let current = read_local(&path).unwrap();
        assert!(current.has(SecretField::Key) && current.has(SecretField::SharedSecret));
        let app = Credentials {
            key: KEY.into(),
            secret: SECRET.into(),
        };
        assert!(
            current
                .saved_session(&app)
                .is_ok_and(|session| session.key == SESSION && session.name == "Test Account")
        );
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        let mut old = Vec::new();
        open_before_replace
            .take(LIMIT)
            .read_to_end(&mut old)
            .unwrap();
        assert!(!Record::decode(&old).unwrap().has(SecretField::SharedSecret));
        assert_eq!(
            fs::metadata(path.parent().unwrap()).unwrap().mode() & 0o777,
            0o700
        );
    }

    #[tokio::test]
    async fn insecure_file_and_aliases_are_rejected_before_replacing() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("credentials.toml");
        let vault = Vault::new(path.clone());
        let private = root.path().join("other");
        fs::write(&private, "unused").unwrap();
        fs::set_permissions(&private, fs::Permissions::from_mode(0o600)).unwrap();

        for mode in [0o644, 0o660, 0o400] {
            fs::write(&path, "invalid file").unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(mode)).unwrap();
            assert!(matches!(
                vault.read(Storage::Local).await,
                Err(Error::Permissions)
            ));
            assert_eq!(
                vault
                    .change(Storage::Local, |record| record
                        .set(SecretField::Key, KEY.into()))
                    .await,
                Err(Error::Permissions)
            );
            fs::remove_file(&path).unwrap();
        }
        symlink(&private, &path).unwrap();
        assert!(matches!(read_local(&path), Err(Error::Permissions)));
        fs::remove_file(&path).unwrap();
        fs::hard_link(&private, &path).unwrap();
        assert!(matches!(read_local(&path), Err(Error::Permissions)));
        assert_eq!(fs::read_to_string(&private).unwrap(), "unused");
    }

    #[tokio::test]
    async fn simultaneous_updates_keep_the_existing_store_intact() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("credentials.toml");
        let vault = Vault::new(path.clone());
        let lock = lock_file(&path.with_extension("lock")).unwrap();
        assert_eq!(
            vault
                .change(Storage::Local, |record| record
                    .set(SecretField::Key, KEY.into()))
                .await,
            Err(Error::Busy)
        );
        assert!(!path.exists());
        drop(lock);
        assert!(
            vault
                .change(Storage::Local, |record| record
                    .set(SecretField::Key, KEY.into()))
                .await
                .unwrap()
        );
        assert!(
            !vault
                .change(Storage::Local, |record| record
                    .set(SecretField::Key, KEY.into()))
                .await
                .unwrap()
        );
    }

    #[test]
    fn changing_the_application_invalidates_its_session_and_migration_preserves_conflicts() {
        let app = Credentials {
            key: KEY.into(),
            secret: SECRET.into(),
        };
        let mut record = Record::default();
        record.set(SecretField::Key, KEY.into()).unwrap();
        record
            .set(SecretField::SharedSecret, SECRET.into())
            .unwrap();
        record
            .set_session(
                &app.key,
                Session {
                    name: "Test Account".into(),
                    key: SESSION.into(),
                },
            )
            .unwrap();
        let mut target = Record::default();
        target.merge_legacy(record.clone()).unwrap();
        assert!(target == record);
        target.set(SecretField::SharedSecret, KEY.into()).unwrap();
        assert!(matches!(
            target.saved_session(&app),
            Err(Error::Authorization)
        ));
        assert_eq!(target.merge_legacy(record), Err(Error::MigrationConflict));
        assert!(matches!(
            Record::decode(b"session_key = 'partial'"),
            Err(Error::InvalidFile)
        ));
    }
}

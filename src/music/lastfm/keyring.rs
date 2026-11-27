//! Optional Secret Service support, reached only after users select it or request migration.
use super::{
    Credentials, SecretField, Session,
    storage::{Error, Record, key_id},
};
use std::{collections::BTreeMap, process::Stdio, time::Duration};
use tokio::{io::AsyncWriteExt, time::timeout};
use zbus::{Connection, OwnedObjectPath, Proxy, Variant};

const BUS: &str = "org.freedesktop.secrets";
const PATH: &str = "/org/freedesktop/secrets";
const BUNDLE: &str = "spotty-tui-lastfm-v2";
const OLD_API: &str = "spotty-tui-lastfm-api";
const OLD_SESSION: &str = "spotty-tui-lastfm";
type Result<T> = std::result::Result<T, Error>;

fn tool() -> tokio::process::Command {
    let mut command = super::super::helper_command("secret-tool");
    command
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    command
}

async fn lookup(service: &str, attributes: &[(&str, &str)]) -> Result<Vec<u8>> {
    let mut command = tool();
    command.args(["lookup", "service", service]);
    for (key, value) in attributes {
        command.args([key, value]);
    }
    let output = timeout(Duration::from_secs(8), command.output())
        .await
        .map_err(|_| Error::Keyring)?
        .map_err(|_| Error::Keyring)?;
    if !output.status.success() || output.stdout.len() > 4096 {
        return Err(Error::Keyring);
    }
    Ok(output.stdout)
}

pub(super) async fn save(record: &Record) -> Result<()> {
    let data = record.encode()?;
    timeout(Duration::from_secs(15), async {
        let mut process = tool()
            .args([
                "store",
                "--label=Spotty TUI Last.fm credentials",
                "service",
                BUNDLE,
            ])
            .stdout(Stdio::null())
            .stdin(Stdio::piped())
            .spawn()
            .map_err(|_| Error::Keyring)?;
        let mut input = process.stdin.take().ok_or(Error::Keyring)?;
        input
            .write_all(data.as_bytes())
            .await
            .map_err(|_| Error::Keyring)?;
        drop(input);
        if !process.wait().await.map_err(|_| Error::Keyring)?.success() {
            return Err(Error::Keyring);
        }
        Ok(())
    })
    .await
    .map_err(|_| Error::Keyring)?
}

async fn connect() -> Result<Connection> {
    timeout(Duration::from_secs(4), async {
        let connection = Connection::session().await.map_err(|_| Error::Keyring)?;
        let bus = zbus::fdo::DBusProxy::new(&connection)
            .await
            .map_err(|_| Error::Keyring)?;
        if !bus
            .name_has_owner(BUS.try_into().map_err(|_| Error::Keyring)?)
            .await
            .map_err(|_| Error::Keyring)?
        {
            return Err(Error::Keyring);
        }
        Ok(connection)
    })
    .await
    .map_err(|_| Error::Keyring)?
}

async fn service(connection: &Connection) -> zbus::Result<Proxy<'_>> {
    Proxy::new(connection, BUS, PATH, "org.freedesktop.Secret.Service").await
}

async fn search(
    connection: &Connection,
    domain: &str,
    filter: &[(&str, &str)],
) -> Result<(Vec<OwnedObjectPath>, Vec<OwnedObjectPath>)> {
    timeout(Duration::from_secs(4), async {
        let client = service(connection).await?;
        let attributes: BTreeMap<_, _> = std::iter::once(("service", domain))
            .chain(filter.iter().copied())
            .collect();
        client.call("SearchItems", &(attributes,)).await
    })
    .await
    .map_err(|_| Error::Keyring)?
    .map_err(|_| Error::Keyring)
}

pub(super) async fn read() -> Result<Record> {
    let connection = connect().await?;
    let (open, locked) = search(&connection, BUNDLE, &[]).await?;
    if open.is_empty() && locked.is_empty() {
        return Ok(Record::default());
    }
    Record::decode(&lookup(BUNDLE, &[]).await?)
}

pub(super) async fn clear() -> Result<()> {
    let connection = connect().await?;
    let (open, locked) = search(&connection, BUNDLE, &[]).await?;
    if !locked.is_empty() {
        return Err(Error::Keyring);
    }
    timeout(Duration::from_secs(8), async {
        for path in open {
            let item = Proxy::new(&connection, BUS, path, "org.freedesktop.Secret.Item")
                .await
                .map_err(|_| Error::Keyring)?;
            let prompt: OwnedObjectPath =
                item.call("Delete", &()).await.map_err(|_| Error::Keyring)?;
            if prompt.as_str() != "/" {
                return Err(Error::Keyring);
            }
        }
        Ok(())
    })
    .await
    .map_err(|_| Error::Keyring)?
}

pub(super) async fn legacy() -> Result<Record> {
    let current = read().await?;
    if current.has(SecretField::Key) && current.has(SecretField::SharedSecret) {
        return Ok(current);
    }
    let connection = connect().await?;
    let field = async |kind| {
        let attribute = match kind {
            SecretField::Key => "key",
            SecretField::SharedSecret => "shared-secret",
        };
        let filter = [("field", attribute)];
        let (open, locked) = search(&connection, OLD_API, &filter).await?;
        if open.is_empty() && locked.is_empty() {
            return Ok(None);
        }
        let bytes = lookup(OLD_API, &filter).await?;
        let value = std::str::from_utf8(&bytes).map_err(|_| Error::InvalidFile)?;
        Ok(Some(value.trim().to_owned()))
    };
    let (key, secret) =
        tokio::try_join!(field(SecretField::Key), field(SecretField::SharedSecret))?;
    let mut record = Record::default();
    if let Some(value) = key.clone() {
        record.set(SecretField::Key, value)?;
    }
    if let Some(value) = secret {
        record.set(SecretField::SharedSecret, value)?;
    }
    // Older releases only stored the session alongside API credentials in the environment.
    let key = key.or_else(|| {
        Credentials::from_env()
            .and_then(|value| value.ok())
            .map(|value| value.key)
    });
    let Some(key) = key else {
        return previous_record(record);
    };
    let id = key_id(&key);
    let modern = [("key-id", id.as_str())];
    let (open, locked) = search(&connection, OLD_SESSION, &modern).await?;
    let data = if !open.is_empty() || !locked.is_empty() {
        Some(lookup(OLD_SESSION, &modern).await?)
    } else {
        let (open, locked) = search(&connection, OLD_SESSION, &[("api-key", &key)]).await?;
        match (open.as_slice(), locked.is_empty()) {
            ([], true) => None,
            ([item], true) => Some(read_legacy_item(&connection, item).await?),
            _ => return Err(Error::Keyring),
        }
    };
    if let Some(data) = data {
        let session: Session = serde_json::from_slice(&data).map_err(|_| Error::InvalidFile)?;
        record.set_session(&key, session)?;
    }
    previous_record(record)
}

fn previous_record(record: Record) -> Result<Record> {
    if record == Record::default() {
        Err(Error::NoMigration)
    } else {
        Ok(record)
    }
}

async fn read_legacy_item(connection: &Connection, item: &OwnedObjectPath) -> Result<Vec<u8>> {
    // Pre-0.12.1 records used the raw API key as a lookup attribute. Address
    // the exact unlocked item over the private session bus, keeping the key out of argv.
    timeout(Duration::from_secs(8), async {
        let result = async {
            let client = service(connection).await?;
            let reply = client
                .call_method("OpenSession", &("plain", Variant::from("")))
                .await?;
            let (_, session): (Variant<'_>, OwnedObjectPath) = reply.body().deserialize()?;
            let item =
                Proxy::new(connection, BUS, item.clone(), "org.freedesktop.Secret.Item").await?;
            let read = item
                .call::<_, _, (OwnedObjectPath, Vec<u8>, Vec<u8>, String)>(
                    "GetSecret",
                    &(&session,),
                )
                .await;
            if let Ok(channel) =
                Proxy::new(connection, BUS, session, "org.freedesktop.Secret.Session").await
            {
                let _ = channel.call::<_, _, ()>("Close", &()).await;
            }
            read.map(|(_, _, bytes, _)| bytes)
        }
        .await
        .map_err(|_| Error::Keyring)?;
        if result.len() > 4096 {
            return Err(Error::InvalidFile);
        }
        Ok(result)
    })
    .await
    .map_err(|_| Error::Keyring)?
}

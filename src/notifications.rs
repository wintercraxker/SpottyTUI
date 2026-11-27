use serde::{Deserialize, Serialize};
use std::{collections::HashMap, time::Duration};
use zbus::{Connection, Proxy, Variant};

const SERVICE: &str = "org.freedesktop.Notifications";

#[derive(Clone, Copy, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Options {
    pub track_changes: bool,
}

async fn proxy(connection: &Connection) -> zbus::Result<Proxy<'_>> {
    Proxy::new(
        connection,
        SERVICE,
        "/org/freedesktop/Notifications",
        SERVICE,
    )
    .await
}

pub async fn available() -> bool {
    tokio::time::timeout(Duration::from_secs(1), async {
        let connection = Connection::session().await?;
        proxy(&connection)
            .await?
            .call::<_, _, Vec<String>>("GetCapabilities", &())
            .await
    })
    .await
    .is_ok_and(|value| value.is_ok())
}

pub async fn track(title: String, artist: String) {
    let result = tokio::time::timeout(Duration::from_secs(2), async {
        let connection = Connection::session().await?;
        let proxy = proxy(&connection).await?;
        let artist = artist
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        let actions: &[&str] = &[];
        let hints: HashMap<&str, Variant<'_>> = HashMap::new();
        proxy
            .call::<_, _, u32>(
                "Notify",
                &(
                    "Spotty TUI",
                    0u32,
                    "audio-x-generic",
                    title,
                    artist,
                    actions,
                    hints,
                    4_000i32,
                ),
            )
            .await
    })
    .await;
    if !result.is_ok_and(|result| result.is_ok()) {
        tracing::debug!("Desktop notification unavailable");
    }
}

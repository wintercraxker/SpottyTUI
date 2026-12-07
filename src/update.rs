use std::{
    env, fs,
    io::Write,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use anyhow::{Context, Result, ensure};
use semver::Version;
use serde::{Deserialize, Serialize};

const RELEASES: &str = "https://api.github.com/repos/wintercraxker/SpottyTUI/releases?per_page=30";
const TTL: Duration = Duration::from_secs(24 * 60 * 60);
pub const PAGE: &str = "https://github.com/wintercraxker/SpottyTUI/releases";

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    prerelease: bool,
    draft: bool,
}

#[derive(Deserialize, Serialize)]
struct Cached {
    version: Option<String>,
    #[serde(default)]
    retry_after_error: bool,
}

pub struct Status {
    pub latest: Option<Version>,
    pub cached: bool,
    pub offline: bool,
}

impl Status {
    pub fn newer(&self) -> Option<&Version> {
        self.latest
            .as_ref()
            .filter(|version| version.cmp_precedence(&installed()).is_gt())
    }

    pub fn message(&self) -> String {
        match (&self.latest, self.newer(), self.offline) {
            (_, Some(version), offline) => format!(
                "Spotty {version} is available{}",
                if offline { " (cached)" } else { "" }
            ),
            (_, _, true) => "GitHub unavailable · showing cached update information".into(),
            (Some(_), _, _) => "You're up to date".into(),
            _ => "No published release in this channel".into(),
        }
    }
}

pub fn installed() -> Version {
    Version::parse(env!("CARGO_PKG_VERSION")).expect("Cargo package version is valid SemVer")
}

fn latest(releases: Vec<Release>, prerelease: bool) -> Option<Version> {
    releases
        .into_iter()
        .filter(|item| !item.draft && (prerelease || !item.prerelease))
        .filter_map(|item| Version::parse(item.tag_name.strip_prefix('v')?).ok())
        .filter(|version| prerelease || version.pre.is_empty())
        .max_by(Version::cmp_precedence)
}

async fn fetch(prerelease: bool) -> Result<Option<Version>> {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(5))
        .redirect(reqwest::redirect::Policy::none())
        .user_agent(concat!("Spotty-TUI/", env!("CARGO_PKG_VERSION")))
        .build()?;
    let mut response = client
        .get(RELEASES)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .context("Could not contact GitHub")?;
    let status = response.status();
    if matches!(status.as_u16(), 403 | 429) {
        anyhow::bail!("GitHub denied or rate-limited the update check");
    }
    response.error_for_status_ref()?;
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        ensure!(
            body.len() + chunk.len() <= 4 * 1024 * 1024,
            "Unexpectedly large GitHub response"
        );
        body.extend(chunk);
    }
    Ok(latest(serde_json::from_slice(&body)?, prerelease))
}

fn persist(path: &Path, cached: &Cached) -> Result<()> {
    let parent = path.parent().context("Missing update cache directory")?;
    fs::create_dir_all(parent)?;
    let mut file = tempfile::NamedTempFile::new_in(parent)?;
    file.write_all(&serde_json::to_vec(cached)?)?;
    file.persist(path)?;
    Ok(())
}

pub async fn check(cache: &Path, prerelease: bool) -> Result<Status> {
    let path = cache.join(if prerelease {
        "update-preview.json"
    } else {
        "update-stable.json"
    });
    let record = tokio::task::spawn_blocking({
        let path = path.clone();
        move || {
            let modified = fs::metadata(&path).ok()?.modified().ok()?;
            let record: Cached = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
            let fresh = SystemTime::now().duration_since(modified).is_ok_and(|age| {
                age < if record.retry_after_error {
                    Duration::from_secs(15 * 60)
                } else {
                    TTL
                }
            });
            Some((record, fresh))
        }
    })
    .await?;
    let cached_version = |record: &Cached| {
        record
            .version
            .as_deref()
            .and_then(|v| Version::parse(v).ok())
    };
    if let Some((record, true)) = &record {
        return Ok(Status {
            latest: cached_version(record),
            cached: true,
            offline: record.retry_after_error,
        });
    }
    let fetched = fetch(prerelease).await;
    let offline = fetched.is_err();
    let version = match &fetched {
        Ok(version) => version.clone(),
        Err(_) => record
            .as_ref()
            .and_then(|(record, _)| cached_version(record)),
    };
    let stored = Cached {
        version: version.as_ref().map(Version::to_string),
        retry_after_error: offline,
    };
    let _ = tokio::task::spawn_blocking(move || persist(&path, &stored)).await;
    if offline && record.is_none() {
        fetched?;
    }
    Ok(Status {
        latest: version,
        cached: offline,
        offline,
    })
}

pub fn cargo_bin() -> Option<PathBuf> {
    let absolute = |path: PathBuf| std::path::absolute(path).ok();
    ["CARGO_INSTALL_ROOT", "CARGO_HOME"]
        .into_iter()
        .filter_map(env::var_os)
        .find(|value| !value.is_empty())
        .map(PathBuf::from)
        .and_then(absolute)
        .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".cargo")))
        .map(|root| root.join("bin"))
}

pub fn instructions() -> &'static str {
    let file = env::current_exe().ok();
    match file.as_deref() {
        Some(file) if file.starts_with("/usr/bin") => {
            "Use pacman for an installed Arch package or your AUR helper if installed through AUR."
        }
        Some(file) if cargo_bin().is_some_and(|bin| file.starts_with(bin)) => {
            "Repeat the original cargo install command with --locked and the new tag or source checkout."
        }
        Some(file)
            if file
                .components()
                .any(|part| part.as_os_str() == "spotty-tui-release") =>
        {
            "Run the official install.sh again with the same prefix."
        }
        _ => {
            "Use the installation method you originally chose. See the release notes for downloads."
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uses_semver_precedence_and_filters_preview_and_drafts() {
        let parse = || {
            serde_json::from_str(
                r#"[
                {"tag_name":"v0.15.0-rc.2","draft":false,"prerelease":true},
                {"tag_name":"v0.20.0","draft":true,"prerelease":false},
                {"tag_name":"v0.9.0","draft":false,"prerelease":false},
                {"tag_name":"v0.10.0","draft":false,"prerelease":false},
                {"tag_name":"nightly","draft":false,"prerelease":false}
            ]"#,
            )
            .unwrap()
        };
        assert_eq!(latest(parse(), false), Version::parse("0.10.0").ok());
        assert_eq!(latest(parse(), true), Version::parse("0.15.0-rc.2").ok());
    }

    #[tokio::test]
    async fn reuses_channel_cache_and_remembers_rate_limit_backoff() {
        let cache = tempfile::tempdir().unwrap();
        persist(
            &cache.path().join("update-stable.json"),
            &Cached {
                version: Some("42.0.0".into()),
                retry_after_error: true,
            },
        )
        .unwrap();
        let status = check(cache.path(), false).await.unwrap();
        assert!(status.cached && status.offline);
        assert_eq!(status.newer(), Version::parse("42.0.0").ok().as_ref());
    }
}

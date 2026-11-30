use crate::ui::feedback::Kind;

use super::{
    Api, Credentials, Failure, Options, Session, Storage, keyring, safe_text,
    storage::{Error, Record, Vault, validate_session},
    valid_opaque_key,
};
use anyhow::{Context, ensure};
use futures_util::StreamExt as _;
use reqwest::Url;
use serde_json::Value;
use std::{
    collections::BTreeMap,
    future::pending,
    path::PathBuf,
    process::Stdio,
    time::{Duration, Instant},
};
use tokio::{task::JoinHandle, time::timeout};

const APPLICATIONS: &str = "https://www.last.fm/api/account/create";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SecretField {
    Key,
    SharedSecret,
}

impl SecretField {
    pub fn label(self) -> &'static str {
        match self {
            Self::Key => "API Key",
            Self::SharedSecret => "API Shared Secret",
        }
    }

    pub fn invalid_label(self) -> &'static str {
        match self {
            Self::Key => Error::InvalidKey.label(),
            Self::SharedSecret => Error::InvalidSecret.label(),
        }
    }
}

pub enum AccountAction {
    Save(SecretField, String),
    OpenApplications,
    Authorize,
    Disconnect,
    Test,
    Migrate,
    Inspect,
    Cancel,
}

#[derive(Default)]
pub struct AccountView {
    pub stored_key: bool,
    pub stored_secret: bool,
    pub environment: bool,
    pub account: Option<String>,
    pub status: &'static str,
    pub issue: Option<String>,
    pub pending: bool,
    pub busy: bool,
}

enum Progress {
    Token(String),
    Session(Session),
}

struct Authorization {
    credentials: Credentials,
    storage: Storage,
    start: Instant,
    step: Progress,
}

type Result<T> = std::result::Result<T, AccountError>;

pub(super) enum AccountError {
    Storage(Error),
    Remote(Failure),
    Browser,
    Disabled,
    Cancelled,
}

impl AccountError {
    fn label(&self) -> &'static str {
        match self {
            Self::Storage(error) => error.label(),
            Self::Remote(error) => error.label(),
            Self::Browser => "Unable to open your browser · check the default browser",
            Self::Disabled => "Turn on Enable Last.fm before connecting",
            Self::Cancelled => "Browser authorization cancelled",
        }
    }

    pub(super) fn message(&self) -> String {
        match self {
            Self::Remote(error) => error.to_string(),
            _ => self.label().to_owned(),
        }
    }
}

impl From<Error> for AccountError {
    fn from(error: Error) -> Self {
        Self::Storage(error)
    }
}

impl From<Failure> for AccountError {
    fn from(error: Failure) -> Self {
        Self::Remote(error)
    }
}

struct Outcome {
    view: Option<AccountView>,
    flow: Option<Authorization>,
    reload: bool,
    message: String,
    kind: Kind,
}

pub struct Enrollment {
    pub view: AccountView,
    pub kind: Kind,
    pub testing: bool,
    vault: Vault,
    flow: Option<Authorization>,
    job: Option<JoinHandle<Outcome>>,
}

impl Enrollment {
    pub fn new(path: PathBuf) -> Self {
        Self {
            vault: Vault::new(path),
            view: AccountView::default(),
            kind: Kind::Information,
            testing: false,
            flow: None,
            job: None,
        }
    }

    pub fn update(&mut self, action: AccountAction, options: Options) -> bool {
        if self.job.is_some() {
            return false;
        }
        if matches!(action, AccountAction::Cancel) {
            self.flow = None;
            self.view.pending = false;
            self.view.issue = None;
            self.view.status = if self.view.account.is_some() {
                "Connected · session saved"
            } else {
                "Authorization required"
            };
            return true;
        }
        self.testing = matches!(action, AccountAction::Test);
        self.view.busy = true;
        let flow = self.flow.take();
        self.job = Some(tokio::spawn(execute(
            self.vault.clone(),
            action,
            flow,
            options,
        )));
        true
    }

    pub fn configuration_changed(&mut self) {
        if let Some(job) = self.job.take() {
            job.abort();
        }
        self.flow = None;
        self.view = AccountView::default();
        self.testing = false;
    }

    pub async fn changed(&mut self) -> (String, bool) {
        let Some(job) = self.job.as_mut() else {
            return pending().await;
        };
        let result = job.await;
        self.job = None;
        self.testing = false;
        self.view.busy = false;
        match result {
            Ok(outcome) => {
                if let Some(view) = outcome.view {
                    self.view = view;
                }
                self.kind = outcome.kind;
                self.flow = outcome.flow;
                self.view.pending = self.flow.is_some();
                (outcome.message, outcome.reload)
            }
            Err(_) => {
                self.view.pending = false;
                self.kind = Kind::Error;
                ("Last.fm operation interrupted".into(), false)
            }
        }
    }
}

async fn execute(
    vault: Vault,
    action: AccountAction,
    mut flow: Option<Authorization>,
    options: Options,
) -> Outcome {
    let authorizing = matches!(action, AccountAction::Authorize);
    let testing = matches!(action, AccountAction::Test);
    let storage = options.storage;
    let mut reload = false;
    let mut refresh = false;
    let mut remote_status = None;
    let result: Result<&'static str> = async {
        Ok(match action {
            AccountAction::Save(field, value) => {
                reload = vault
                    .change(storage, move |record| record.set(field, value))
                    .await?;
                if reload {
                    flow = None;
                }
                refresh = true;
                "Credential saved"
            }
            AccountAction::OpenApplications => {
                open_browser(APPLICATIONS).await?;
                "Opened the Last.fm application page"
            }
            AccountAction::Authorize if options.enabled => {
                let credentials = vault.read(storage).await?.credentials()?;
                let continuation = flow.as_ref().is_some_and(|auth| {
                    auth.start.elapsed() < Duration::from_secs(3600)
                        && auth.storage == storage
                        && auth.credentials == credentials
                });
                if !continuation {
                    flow = None;
                    let api = Api::new(credentials).map_err(|_| Failure::Transport)?;
                    let token = open_authorization(&api).await?;
                    flow = Some(Authorization {
                        credentials: api.credentials,
                        storage,
                        start: Instant::now(),
                        step: Progress::Token(token),
                    });
                    "Approve in your browser, then press Enter here to confirm"
                } else {
                    let auth = flow.as_mut().expect("authorization flow present");
                    if let Progress::Token(token) = &auth.step {
                        let api =
                            Api::new(auth.credentials.clone()).map_err(|_| Failure::Transport)?;
                        match complete_authorization(&api, token).await {
                            Ok(session) => auth.step = Progress::Session(session),
                            Err(error) if error.discards_token() => {
                                flow = None;
                                return Err(error.into());
                            }
                            Err(error) => return Err(error.into()),
                        }
                    }
                    if let Progress::Session(session) = &auth.step {
                        save_session(&vault, storage, credentials, session.clone()).await?;
                    }
                    flow = None;
                    reload = true;
                    refresh = true;
                    remote_status = Some("Connected");
                    "Last.fm account connected"
                }
            }
            AccountAction::Test if options.enabled => {
                let record = vault.read(storage).await?;
                let credentials = record.credentials()?;
                let session = record.session(&credentials)?;
                let api = Api::new(credentials).map_err(|_| Failure::Transport)?;
                let result = api
                    .call("user.getInfo", &[("sk", &session.key)], true, true)
                    .await?;
                ensure_account(&result, &session)?;
                refresh = true;
                remote_status = Some("Connected");
                "Connection successful"
            }
            AccountAction::Authorize | AccountAction::Test => return Err(AccountError::Disabled),
            AccountAction::Disconnect => {
                vault.disconnect(storage).await?;
                flow = None;
                reload = true;
                refresh = true;
                "Last.fm credentials and session removed"
            }
            AccountAction::Migrate => {
                if storage != Storage::Local {
                    return Ok("Select Local storage and press S before importing");
                }
                let imported = keyring::legacy().await?;
                vault
                    .change(storage, move |record| record.merge_legacy(imported))
                    .await?;
                flow = None;
                reload = true;
                refresh = true;
                "Imported into local storage · original keyring entries retained"
            }
            AccountAction::Inspect => {
                refresh = true;
                ""
            }
            AccountAction::Cancel => "",
        })
    }
    .await;
    let mut view = if refresh {
        Some(inspect(&vault, storage).await)
    } else {
        None
    };
    if let Some(status) = remote_status
        && let Some(view) = &mut view
    {
        view.status = status;
    }
    let kind = if result.is_err() {
        Kind::Error
    } else if testing || reload {
        Kind::Success
    } else {
        Kind::Information
    };
    let message = match result {
        Ok(message) => {
            if authorizing && flow.is_some() {
                let mut refreshed = inspect(&vault, storage).await;
                refreshed.status = "Approve in your browser · Enter to confirm";
                view = Some(refreshed);
            }
            message.to_owned()
        }
        Err(error) => {
            let message = if testing {
                match error {
                    AccountError::Storage(Error::Authorization) => "Authorization required".into(),
                    AccountError::Disabled => error.message(),
                    _ => format!("Connection failed · {}", error.message()),
                }
            } else {
                error.message()
            };
            if matches!(
                error,
                AccountError::Remote(_)
                    | AccountError::Storage(_)
                    | AccountError::Browser
                    | AccountError::Cancelled
            ) {
                let mut refreshed = inspect(&vault, storage).await;
                refreshed.issue = Some(message.clone());
                view = Some(refreshed);
            }
            message
        }
    };
    Outcome {
        view,
        flow,
        reload,
        message,
        kind,
    }
}

async fn inspect(vault: &Vault, storage: Storage) -> AccountView {
    match vault.read(storage).await {
        Ok(record) => view_from_record(&record),
        Err(error) => AccountView {
            status: error.label(),
            ..AccountView::default()
        },
    }
}

pub(super) fn view_from_record(record: &Record) -> AccountView {
    let environment = Credentials::from_env().is_some_and(|result| result.is_ok());
    let mut view = AccountView {
        environment,
        stored_key: record.has(SecretField::Key),
        stored_secret: record.has(SecretField::SharedSecret),
        ..AccountView::default()
    };
    match record
        .credentials()
        .and_then(|credentials| record.session(&credentials))
    {
        Ok(session) => {
            view.account = Some(safe_text(&session.name));
            view.status = "Connected · session saved";
        }
        Err(error) => view.status = error.label(),
    }
    view
}

pub(super) async fn save_session(
    vault: &Vault,
    storage: Storage,
    expected: Credentials,
    session: Session,
) -> std::result::Result<(), Error> {
    vault
        .change(storage, move |record| {
            if record.credentials()? != expected {
                return Err(Error::Changed);
            }
            record.set_session(&expected.key, session)
        })
        .await
        .map(|_| ())
}

fn ensure_account(result: &Value, session: &Session) -> std::result::Result<(), Failure> {
    match result.pointer("/user/name").and_then(Value::as_str) {
        Some(name) if name.eq_ignore_ascii_case(&session.name) => Ok(()),
        _ => Err(Failure::UnexpectedReply(
            "Last.fm returned a different account",
        )),
    }
}

pub(super) async fn open_authorization(api: &Api) -> Result<String> {
    let reply = api.call("auth.getToken", &[], true, false).await?;
    let token = authorization_token(&reply)?;
    let link = authorization_url(&api.credentials.key, token)?;
    open_browser(link.as_str()).await?;
    Ok(token.to_owned())
}

fn authorization_token(reply: &Value) -> std::result::Result<&str, Failure> {
    reply
        .get("token")
        .and_then(Value::as_str)
        .filter(|token| valid_opaque_key(token))
        .ok_or(Failure::UnexpectedReply(
            "Last.fm did not return a usable authorization token",
        ))
}

fn authorization_url(key: &str, token: &str) -> std::result::Result<Url, Failure> {
    let mut link = Url::parse("https://www.last.fm/api/auth/").map_err(|_| Failure::Transport)?;
    link.query_pairs_mut()
        .append_pair("api_key", key)
        .append_pair("token", token);
    Ok(link)
}

pub(super) async fn complete_authorization(
    api: &Api,
    token: &str,
) -> std::result::Result<Session, Failure> {
    let reply = api
        .call("auth.getSession", &[("token", token)], true, true)
        .await?;
    let session: Session =
        serde_json::from_value(reply.get("session").cloned().unwrap_or_default())
            .map_err(|_| Failure::UnexpectedReply("Last.fm did not return a session"))?;
    validate_session(&session)
        .map_err(|_| Failure::UnexpectedReply("Last.fm returned an invalid session"))?;
    Ok(session)
}

pub(crate) async fn open_browser(uri: &str) -> Result<()> {
    let opened = timeout(Duration::from_secs(15), async {
        let connection = zbus::Connection::session().await?;
        let unique = connection
            .unique_name()
            .context("Desktop session bus unavailable")?;
        let sender = unique.trim_start_matches(':').replace('.', "_");
        // Each request opens its own bus connection and uses a unique request path.
        let token = "spotty_browser";
        let path = format!("/org/freedesktop/portal/desktop/request/{sender}/{token}");
        let request = zbus::Proxy::new(
            &connection,
            "org.freedesktop.portal.Desktop",
            path.as_str(),
            "org.freedesktop.portal.Request",
        )
        .await?;
        let mut responses = request.receive_signal("Response").await?;
        let portal = zbus::Proxy::new(
            &connection,
            "org.freedesktop.portal.Desktop",
            "/org/freedesktop/portal/desktop",
            "org.freedesktop.portal.OpenURI",
        )
        .await?;
        let options = BTreeMap::from([("handle_token", zbus::Variant::from(token))]);
        let handle: zbus::OwnedObjectPath = portal.call("OpenURI", &("", uri, options)).await?;
        ensure!(handle.as_str() == path, "Unexpected browser portal request");
        let response = responses.next().await.context("Browser portal closed")?;
        let (status, _): (u32, BTreeMap<&str, zbus::Variant<'_>>) =
            response.body().deserialize()?;
        Ok::<_, anyhow::Error>(status)
    })
    .await;
    match opened {
        Ok(Ok(0)) => return Ok(()),
        Ok(Ok(1)) => return Err(AccountError::Cancelled),
        _ => {}
    }
    // The official browser URL only carries the API identifier and a one-use token.
    // The shared secret and session key never go to the launcher or browser.
    let mut opener = super::super::helper_command("xdg-open")
        .arg(uri)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| AccountError::Browser)?;
    match timeout(Duration::from_secs(2), opener.wait()).await {
        Ok(Ok(status)) if !status.success() => Err(AccountError::Browser),
        Ok(Err(_)) => Err(AccountError::Browser),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_the_observed_opaque_token_format_and_preserves_it_in_the_browser_url() {
        let reply = serde_json::json!({"token": "spotty-fixture-token_1234-ONLY"});
        let token = authorization_token(&reply).unwrap();
        assert!(!super::super::valid_key(token));
        let link = authorization_url("fixture-app", token).unwrap();
        assert_eq!(link.scheme(), "https");
        assert_eq!(link.host_str(), Some("www.last.fm"));
        assert_eq!(link.path(), "/api/auth/");
        assert_eq!(
            link.query_pairs().collect::<Vec<_>>(),
            [
                ("api_key".into(), "fixture-app".into()),
                ("token".into(), token.into())
            ]
        );
        assert!(authorization_token(&serde_json::json!({"token": "bad\nvalue"})).is_err());
    }

    #[test]
    fn rejects_an_unexpected_account_in_connection_test() {
        let session = Session {
            name: "Spotty".into(),
            key: "unused".into(),
        };
        assert!(ensure_account(&serde_json::json!({"user":{"name":"spotty"}}), &session).is_ok());
        assert!(matches!(
            ensure_account(&serde_json::json!({"user":{"name":"other"}}), &session),
            Err(Failure::UnexpectedReply(_))
        ));
    }

    #[tokio::test]
    async fn invalid_inputs_are_rejected_before_storage() {
        let temporary = tempfile::tempdir().unwrap();
        let path = temporary.path().join("credentials.toml");
        let mut form = Enrollment::new(path.clone());
        assert!(form.update(
            AccountAction::Save(SecretField::SharedSecret, "invalid".into()),
            Options::default()
        ));
        assert_eq!(
            form.changed().await,
            (Error::InvalidSecret.label().into(), false)
        );
        assert!(!path.exists());
        assert!(!form.view.pending);
    }

    #[tokio::test]
    async fn authorization_and_tests_require_enablement() {
        let temporary = tempfile::tempdir().unwrap();
        let mut form = Enrollment::new(temporary.path().join("credentials.toml"));
        for action in [AccountAction::Authorize, AccountAction::Test] {
            assert!(form.update(action, Options::default()));
            assert_eq!(
                form.changed().await,
                (AccountError::Disabled.label().into(), false)
            );
        }
    }
}

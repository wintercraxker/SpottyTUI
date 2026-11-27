# Last.fm

Both services are off by default. Their settings are under **Settings →
Integrations**.

**Last.fm**

1. Open **Settings → Integrations → Last.fm**, turn on **Enable Last.fm**
   and leave Settings open.
2. Use **Create a Last.fm application** to get your API Key and API Shared
   Secret. Press **Enter** on each credential field, paste its value and
   press **Enter** to save it. Saved values stay masked.
3. Choose **Authorize Account** to save your Last.fm settings and open the
   browser. Approve access on Last.fm and press **Enter** on **Authorize Account**
   again to confirm. The account name and connection status appear in Settings.
   If the token expires or becomes invalid, choose **Authorize Account** again
   to start over. An early confirmation can be retried after browser approval.
   **Diagnostics** shows the storage method and which credentials are set without displaying their values.
4. Use **Test Connection** to check your session. Its result appears in the
   reserved status row at the bottom of Settings. **Now Playing** and
   **Scrobbling** are independent settings. **Disconnect Account** removes
   the API credentials and session from the selected store after confirmation.

**Local file** is the default storage method. Spotty writes
`$XDG_CONFIG_HOME/spotty-tui/credentials.toml` (normally
`~/.config/spotty-tui/credentials.toml`) atomically and requires
user ownership and mode `600`. The file is unencrypted and protected by
Linux file permissions. It stays separate from `config.toml`, profile exports
and release packages. If a file-permissions error appears, restore ownership
and restrict access to your user before retrying.

Choose **Secret Service** under **Storage Method** and save with **S** if
you prefer an already running desktop keyring with `secret-tool` (`libsecret`
on Arch). The local workflow uses no keyring. Use **Import from Secret
Service** while **Local file** is selected to copy existing credentials
and their saved session. Spotty verifies the written file and retains the
original keyring entries. If the local file holds different credentials,
Spotty asks you to disconnect that local account first. If an older Spotty
saved a session for environment-supplied credentials, use the same environment
when invoking the import. The import copies the session and leaves those
API credentials in the environment.

Spotty uses the desktop browser portal when available and falls back to
`xdg-open`. The browser receives the application identifier and a one-use
authorization token. Your Last.fm password is entered only on Last.fm.
You can also use `spotty lastfm auth`, `spotty lastfm status`,
`spotty lastfm logout` and `spotty lastfm charts`. Enable the integration
before CLI authorization or charts. Logout removes the credentials and
session from the selected store. Externally managed
`SPOTTY_LASTFM_KEY` and `SPOTTY_LASTFM_SECRET` take precedence when supplied.
For headless sessions, also supply `SPOTTY_LASTFM_USERNAME` and
`SPOTTY_LASTFM_SESSION` through your secret manager. Environment-supplied
credentials are managed separately.

Scrobbling requires a track longer than 30 seconds. Spotty counts actual
playback and submits after half the track or four minutes, whichever is
earlier. Paused or skipped time does not count. The optional local retry
queue holds up to 100 eligible scrobbles. Retries keep the original
timestamp. Only one Spotty instance sends playback updates for an account
at a time. Press **F** in Listening History to fetch the account charts.

[Secret Service](https://specifications.freedesktop.org/secret-service/latest/) ·
[Create an API application](https://www.last.fm/api/account/create) ·
[Desktop authorization](https://www.last.fm/api/authspec) ·
[Scrobbling rules](https://www.last.fm/api/scrobbling).


The local credential file is **unencrypted**. Keep its mode at 600. Spotify can independently scrobble to the same account. Choose one integration for Spotify to avoid duplicate plays. Spotty deduplicates its own submissions and cannot reliably detect submissions from external clients. Settings displays the queue size and the last confirmation received in this session.

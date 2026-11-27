# Discord Rich Presence


Open **Integrations → Discord** and set the numeric **Application ID**
for your Discord application, or supply `SPOTTY_DISCORD_APP_ID`. Turn on
**Enable Rich Presence**, press **S** and keep the Discord desktop client
running. The form shows the connection status and lets you choose whether
to share the album artwork, album name, playback progress and activity
while paused. Discord's timer runs while playback is active. Album
artwork sharing is opt-in and uses public HTTPS cover URLs without
credentials, query parameters or fragments. An optional uploaded branding
asset can be set under **Discord branding asset**.

Use **Test connection** from Settings and read the result in the status row.
You can also use **Test Rich Presence** from the
command palette, **T** in Diagnostics, or `spotty discord test`. The test
publishes a labelled activity briefly and then restores or clears it.
**Activity published** means Discord acknowledged the request. Profile
visibility depends on Discord activity privacy and which activity the
client selects. **Skip Spotify tracks** suppresses Spotty's own updates
for Spotify when enabled.

[Discord Rich Presence](https://docs.discord.com/developers/discord-social-sdk/development-guides/setting-rich-presence#rich-presence-without-authentication).

A project-owned application ID can be distributed publicly after the maintainers create and test an official Discord application. Until then set your own application ID. Keep custom IDs available for self-hosted application branding. Spotty needs only the public identifier for local IPC.

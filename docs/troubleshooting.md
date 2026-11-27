# Troubleshooting

Run `spotty doctor` for local checks or `spotty doctor --sanitized` for a
report you can attach to a public issue. If your shell cannot find Spotty,
run it by its full path and see [PATH setup](installation.md#check-path).

MPRIS needs the session bus of the desktop running the player. Use
**Media Players** to select your preferred player and **Settings → General**
to configure exclusions. If visuals look wrong, test `SPOTTY_GRAPHICS=blocks`
and report the terminal, viewport and protocol from the sanitized report.
For startup fallback, choose Braille, ASCII or Minimal in Settings.

For silence in Spectrum, check `spotty doctor` for CAVA and the audio
backend. Confirm that the selected monitor receives the player's audio.

[Last.fm](lastfm.md) and [Discord](discord.md) each describe their account
setup and connection checks.

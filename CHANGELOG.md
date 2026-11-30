# Changelog

## 0.15.0

### Playback and lyrics

- Share a monotonic MPRIS playback clock across elapsed time, progress bars,
  and synced lyrics. Reconcile the clock with playback signals and periodic
  position samples, accounting for D-Bus round-trip time.
- Adjust lyric timing globally or save the timing and presentation for each
  track. Add Compact lyrics and word-level Karaoke for enhanced LRC files.
  Tracks with line timestamps highlight whole lines. Preserve distinct lines
  that share a timestamp and check that lyrics match the recorded performance.
- Open Spotty Mini directly with `spotty --mini` or switch views from the
  command palette. Choose Automatic, Horizontal, Compact, or Lyrics and
  keep the same playback controls, artwork, and theme as the main player.

### Listening history and Last.fm

- Redesign local history around period filters, rankings, calendar activity,
  hourly charts, and listening sessions. New records can include observed
  starts, pauses and resumes, and inferred completions and skips. Older records
  remain readable.
- Default to Automatic local tracking when no preference is set and honor
  existing tracking preferences. Manual tracking begins paused in each run.
  Allow one writer per state directory so multiple instances can read the same
  history without recording it more than once.
- Browse Last.fm top tracks, artists, and albums by period, page through
  rankings and recent scrobbles, and inspect completed weekly charts. Show
  Now Playing separately and distinguish lifetime totals from period data.
  Previously fetched snapshots are available offline in a private cache scoped
  to the connected account.

### Interface and customization

- Group related commands, show descriptions and availability, and let users
  pin frequently used actions. Keep the selected action and keyboard shortcuts
  visible at narrow widths.
- Add twelve Theme Studio palettes, searchable with `@collection`, and Full,
  Balanced, and Minimal motion profiles. Smooth CAVA samples according to the
  time between updates.
- Refine the launcher, player, overlays, and studios for clearer navigation.
  Add Unicode, ASCII, and Nerd Font icon styles. Simplify About to project
  details, links, and legal attribution.

### Documentation and maintenance

- Add nine README translations with a shared language selector. Improve
  access to release downloads and installation instructions, and document Mini,
  lyric timing, and listening history in the music experience guide.
- Update `base64`, `clap`, `md-5`, `sha2`, `toml`, and `toml_edit`, and refresh
  GitHub Actions dependencies. Preserve Last.fm's lowercase MD5 signature format
  with regression coverage for leading zeros.

## 0.14.0

- Declare and distribute both executable names, document PATH for Bash,
  Zsh and Fish, and add a checksum-verifying Linux release installer.
- Check published releases on demand or from an opt-in background check.
  Add a sanitized diagnostics report for public issue attachments.
- Refine startup progress, narrow launcher metadata, workspace shortcuts
  and player headings. Allow palette searches with terms in any order.
- Show the Last.fm queue and latest confirmed scrobble from the current
  session. Look for Discord IPC in supported Snap runtime locations.
- Add contributor guides, issue templates, CI installation checks,
  x86_64 release archives and an Arch source recipe generator.
- Refresh the capture gallery and demo from live playback. Verify embedded
  startup assets after installation and remap build paths in release binaries.

## 0.13.0

- Refined all six player views and added a shared status line to the
  launcher, studios and integration forms.
- Smoothed startup portrait transitions and added real desktop captures.
- Verified Last.fm Now Playing and scrobbling and Discord desktop IPC.

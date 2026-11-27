# Spotty TUI benchmarks

## Spotty 0.13.0 and 0.14.0

Classic ran for 30 minutes per version on the same Arch Linux host.
Each binary used an isolated MPRIS session and a 104 × 28 text PTY.
The fixture switched tracks every 60 seconds. Startup is the median
of three dedicated direct-launch trials.

| Metric | 0.13.0 | 0.14.0 |
| --- | ---: | ---: |
| Average CPU | 0.03% | 0.03% |
| Average RSS | 14.09 MiB | 14.36 MiB |
| Peak RSS | 14.12 MiB | 14.39 MiB |
| Rendered frames | 1,958 | 1,959 |
| Child processes | 0 | 0 |
| Direct Classic startup | 5.52 ms | 5.38 ms |

Average and peak RSS each rose by 0.27 MiB. Average CPU stayed at
0.03% of one core. In the paused case, both versions emitted zero
frames and zero terminal bytes.

[Raw results and binary hashes](results-0.14.0.json) ·
[Historical comparisons](history.md)

## Detailed results


Both release binaries ran on the same Arch Linux desktop in separate
private D-Bus sessions and 104 × 28 text PTYs. Each long sample ran for
at least 1,800 seconds, with a track switch scheduled every 60 seconds.
The long runs overlapped on the same host. The nine short cases took six
seconds per sample. The three dedicated startup trials used two-second
samples and alternated which version ran first.
[Raw samples and binary SHA-256 digests](results-0.14.0.json).

| Scenario | CPU, % of one core | Mean sampled RSS, MiB | Peak sampled RSS, MiB | Frames | Peak child count | Terminal bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Cold launcher | 0.00 → 0.00 | 13.80 → 14.19 | 13.80 → 14.19 | 14 → 14 | 0 → 0 | 2,988 → 3,015 |
| Disconnected launcher | 0.00 → 0.00 | 10.61 → 11.00 | 10.61 → 11.00 | 8 → 8 | 0 → 0 | 945 → 978 |
| Paused Classic | 0.00 → 0.00 | 13.56 → 13.73 | 13.56 → 13.73 | 0 → 0 | 0 → 0 | 0 → 0 |
| Classic | 0.00 → 0.00 | 13.39 → 13.49 | 13.39 → 13.49 | 6 → 6 | 0 → 0 | 490 → 490 |
| Spectrum | 0.33 → 0.50 | 13.22 → 13.57 | 13.22 → 13.57 | 6 → 7 | 1 → 1 | 490 → 627 |
| Track changes | 0.17 → 0.17 | 14.40 → 14.69 | 14.43 → 14.71 | 9 → 12 | 0 → 0 | 11,982 → 12,319 |
| Navigation | 0.00 → 0.17 | 10.74 → 11.06 | 10.74 → 11.06 | 13 → 13 | 0 → 0 | 21,641 → 21,787 |
| Resize | 0.17 → 0.17 | 13.34 → 13.48 | 13.34 → 13.48 | 11 → 11 | 0 → 0 | 81,287 → 81,322 |
| Integrations enabled, unconfigured | 0.17 → 0.17 | 13.44 → 13.70 | 13.44 → 13.70 | 6 → 6 | 0 → 0 | 490 → 490 |
| Classic, 30 minutes | 0.03 → 0.03 | 14.09 → 14.36 | 14.12 → 14.39 | 1,958 → 1,959 | 0 → 0 | 161,475 → 161,698 |

Each cell shows **0.13.0 → 0.14.0**. The first measured RSS in the long
run was 13.27 → 13.46 MiB. The difference
between the first and last 30-second mean was 0.86 → 0.93 MiB.
Median time to the launcher was 3009.22 → 3009.05 ms, including the
configured three-second presentation. Direct Classic medians were 5.52 → 5.38 ms.
Paused Classic emitted zero frames and zero terminal bytes. The idle
launcher counts include its one-time title animation. The long run
is a stability sample with scheduled track changes.

These measurements use a local playback fixture. Spectrum starts CAVA
but the performance fixture supplies no live audio. The enabled
integration case supplies no credentials or Discord application ID.
Live CAVA was checked separately with a real recording. The distributed
binaries use the same application source with build paths remapped.

## Methodology

The harness runs release binaries inside a Linux PTY with a fixed viewport,
an isolated session bus, separate XDG directories and a public-interface
MPRIS fixture. The fixture has two tracks, a local HTTP cover server and a
seeded synced-lyrics entry. It counts MPRIS GetAll calls and cover requests
directly. The seeded lines belong to the fixture and exercise scrolling
without sampling the latency or rate limits of LRCLIB.

Build both releases with the same toolchain and copy the first binary
before rebuilding the second. The benchmark needs Python 3, dbus-python,
PyGObject and dbus-daemon. CAVA is required for the Spectrum case.
Optionally pass a playerctl target to supply real desktop audio during
Spectrum. The harness restores its paused state on exit.

```sh
python3 benchmarks/run.py ./spotty-0.9.0 ./target/release/spotty-tui \
  --seconds 20 --long 180 --width 104 --height 28 --live-audio spotify \
  --save target/spotty-benchmark.json
```

Use `--case` repeatedly to select individual scenarios. Cold and cached
refer to Spotty's application cache. The operating-system page cache is
left alone. Startup time ends when the target screen's first marker is
received. Cache size is reported in bytes. `GetAll` counts include startup.
Interaction times end when a distinct navigation or track marker is visible
in the PTY. Sampled resident memory includes shared mappings.
CPU is CPU time divided by elapsed wall time, where 100% means one logical
core. Sampling uses Linux procfs with 150 ms spacing. PTY byte counts measure
terminal traffic. Frame counts use the Ratatui Crossterm cursor-hide sequence
once per completed draw, excluding startup and teardown. They apply to these
two builds and their current backend. The PTY does not measure Kitty paint
latency or GPU consumption.

The scenarios cover startup with and without a warm cache, a disconnected
launcher, paused playback, Classic, Spectrum, Lyrics, track changes,
navigation and reconnection. The reconnect scenario briefly releases and
reacquires the fixture's MPRIS name every two seconds. CPU values near the
clock's sampling resolution are best read as low activity. Repeat runs for
latency comparisons.

```sh
python3 benchmarks/run.py ./spotty-0.9.0 ./target/release/spotty-tui \
  --case prolonged --long 1800 --long-switch-every 60 \
  --save target/spotty-endurance.json
```

The prolonged case warms its artwork cache and changes tracks every minute
so the playback clock stays active. It samples the first, last and peak
RSS. The growth figure compares mean RSS over the last and first 30 seconds.

## Design decisions

A single themed chrome renders selection, keycaps, notices and headings.
The window layout and live preview share the same player geometry, and the
chart docks relative to the actual panel. The audio worker keeps the existing
CAVA and PulseAudio entry points. CAVA supplies frequency bins and the UI
resamples them to the display width. Waveform still shows real PCM samples.
Changing presentation settings does not restart the source.

MPRIS sparse signals update the current snapshot and its monotonic clock.
Full queries remain available for invalidated properties and periodic
recovery. Rendering follows relevant state changes, the visible progress
clock, lyric timestamps and the chart's configured audio update rate.
Configuration reload checks filesystem metadata before reading contents.
Cover caches retain the existing prepared images, palettes and terminal
placement IDs. Lyrics keeps the latest parsed result in memory and bounds
persistent cache entries by age, size and count.

The benchmark harness is the only new Python code. The application remains
native Rust and does not need Python, dbus-python or PyGObject to run.

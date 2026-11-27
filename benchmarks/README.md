# Comparing Spotty releases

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

## Spotty 0.8.0 and 0.9.0

Arch Linux x86_64 on an AMD Ryzen 5 5600, kernel 7.3.5-arch1-1. The PTY was
104 × 28. The paired run measured each scenario for about five seconds
and the longer Classic session for 65 seconds. Arch packaging ran during
part of the benchmark. The warmed 0.9.0 long case ran separately. The two
interaction rows use a focused repeat with
five successful input samples per release. [Raw measurements](results.json).

Each cell lists **0.8.0 → 0.9.0**.

| Scenario | First frame, ms | Main CPU, % | Main peak RSS, MiB | Frames/s | MPRIS GetAll |
| --- | ---: | ---: | ---: | ---: | ---: |
| Cold launcher | 4.63 → 4.84 | 0.0 → 0.0 | 11.42 → 12.24 | 4.00 → 1.00 | 1 → 1 |
| Cached launcher | 5.06 → 4.41 | 0.0 → 0.0 | 10.92 → 11.15 | 4.00 → 0.99 | 1 → 1 |
| Disconnected launcher | 1.99 → 1.94 | 0.0 → 0.0 | 8.6 → 8.87 | 0.00 → 0.00 | 0 → 0 |
| Paused player | 6.69 → 5.08 | 0.0 → 0.0 | 10.72 → 11.34 | 0.00 → 0.00 | 1 → 1 |
| Classic | 8.7 → 5.53 | 0.0 → 0.0 | 11.01 → 11.21 | 4.00 → 1.00 | 1 → 1 |
| Spectrum | 6.69 → 5.54 | 0.6 → 0.4 | 10.93 → 11.46 | 27.80 → 25.00 | 1 → 1 |
| Lyrics | 8.75 → 8.17 | 0.2 → 0.0 | 11.0 → 11.42 | 3.99 → 1.00 | 1 → 1 |
| Track changes | 5.46 → 5.71 | 0.2 → 0.0 | 11.73 → 12.28 | 6.16 → 2.00 | 11 → 6 |
| Navigation | 1.93 → 2.55 | 0.0 → 0.0 | 8.6 → 8.98 | 5.00 → 1.99 | 1 → 1 |
| Classic, 65 s | 6.59 → 5.64 | 0.09 → 0.02 | 10.91 → 11.3 | 4.09 → 1.09 | 7 → 7 |

- Spectrum had one CAVA child in both releases. Its CPU was 0.80% → 0.60% and peak sampled RSS was 88.79 → 88.62 MiB. The other scenarios recorded zero children.
- Classic rendered 266 → 71 frames in 65 seconds and wrote 10055 → 5180 bytes to the PTY. Peak main RSS changed by +0.39 MiB.
- Median input-to-output latency was 0.93 → 0.75 ms for a track change and 0.23 → 0.25 ms for navigation. The PTY timings measure application output and do not include compositor presentation.
- A cold launcher fetched one HTTP cover in each release. A cached launcher fetched zero. Disk cache footprint after cold startup was 80716 → 80716 bytes including the seeded lyrics fixture.
- The disconnected launcher and paused player emitted no steady-state frames in either version. These short measurements bound the observed cost. Long-term memory growth and internet lookup latency require separate workloads.

## Spotty 0.9.0 and 0.10.0

Both release builds use Rust 1.100.0 on Arch Linux x86_64, kernel
7.3.5-arch1-1 and an AMD Ryzen 5 5600. The 104 × 28 PTY ran each
short case for about 10 seconds. Spectrum received desktop audio from
Spotify. Local history and external integrations were disabled.
[Raw 0.10.0 comparison](results-0.10.0.json).

Each cell lists **0.9.0 → 0.10.0**.

| Scenario | First frame, ms | Main CPU, % | Main peak RSS, MiB | Frames | MPRIS GetAll |
| --- | ---: | ---: | ---: | ---: | ---: |
| Cold launcher | 4.53 → 7.51 | 0.00 → 0.00 | 11.35 → 12.67 | 11 → 11 | 2 → 2 |
| Cached launcher | 7.72 → 5.77 | 0.00 → 0.00 | 10.71 → 11.70 | 11 → 11 | 2 → 2 |
| Disconnected launcher | 2.91 → 2.59 | 0.00 → 0.00 | 8.65 → 9.70 | 0 → 0 | 0 → 0 |
| Paused Classic | 7.15 → 5.39 | 0.00 → 0.00 | 10.47 → 12.05 | 0 → 0 | 1 → 1 |
| Classic | 10.81 → 5.26 | 0.00 → 0.00 | 10.99 → 11.72 | 11 → 11 | 2 → 2 |
| Spectrum | 5.48 → 5.28 | 0.60 → 0.60 | 10.69 → 11.90 | 251 → 250 | 2 → 2 |
| Lyrics | 8.05 → 8.66 | 0.00 → 0.00 | 10.91 → 11.98 | 11 → 11 | 2 → 2 |
| Track changes | 5.29 → 5.98 | 0.00 → 0.00 | 11.55 → 12.85 | 20 → 20 | 11 → 11 |
| Navigation | 1.90 → 2.89 | 0.00 → 0.00 | 8.66 → 9.61 | 21 → 21 | 2 → 2 |
| Reconnections | 5.49 → 5.45 | 0.00 → 0.00 | 10.74 → 11.85 | 19 → 19 | 6 → 6 |

- The disconnected launcher and paused Classic produced no steady-state
  frames or PTY traffic. CPU use rounded to 0.00% in both builds over
  these short intervals.
- Spectrum used one CAVA child in both builds. Its CPU was 0.60% → 0.70%
  and its peak sampled RSS was 68.48 → 68.45 MiB.
- Ten input samples per release gave median PTY output latency of
  0.745 → 0.730 ms for track changes and 0.330 → 0.290 ms for navigation.
  Both builds handled four scheduled service reconnects.
- The 0.10.0 PTY wrote more bytes in track changes (11,427 → 14,971)
  and reconnects (54,056 → 69,660), with the same frame and GetAll
  counts for those cases.

### Thirty-minute Classic playback

The 0.10.0 run was repeated using the exact release binary from the
interrupted attempt. Only the prolonged case was rerun. Both versions
used the same 104 × 28 PTY, warmed initial artwork, and an isolated
MPRIS fixture with a track change every 60 seconds. The runs took place
in separate sessions on the same desktop, with history and integrations
disabled and without audio capture. These figures identify the two
benchmark binaries by SHA-256 in the raw results.

| Metric | 0.9.0 | 0.10.0 |
| --- | ---: | ---: |
| Measured duration, s | 1800.00 | 1800.00 |
| Main process CPU, % of one core | 0.03 | 0.03 |
| First sampled RSS, MiB | 10.86 | 11.66 |
| Last sampled RSS, MiB | 11.79 | 12.50 |
| Peak sampled RSS, MiB | 11.79 | 12.50 |
| Mean RSS change, MiB | +0.93 | +0.84 |
| Application child processes | 0 | 0 |
| Track changes | 29 | 29 |
| Rendered frames | 1,972 | 1,970 |
| PTY bytes | 158,379 | 166,412 |
| MPRIS GetAll requests | 152 | 152 |
| Cover requests | 1 | 1 |

The 0.10.0 process peaked 0.71 MiB higher and wrote 5.1% more PTY bytes.
Mean RSS change compares the first and last 30 seconds and includes shared
mappings and the second cover entering the cache. These observations
describe this workload. Other views, longer sessions and enabled
integrations have different workloads.

## Spotty 0.10.0 verification

Spotty's launcher and studios share the player layout, selection styles and
keycaps. Components in saved layouts are resolved before measuring the
player panel. Startup embeds a reduced portrait and displays it while D-Bus
discovery is pending. Playback and the launcher's empty state still render
on events and deadlines.

LRCLIB runs off the render path. The larger search responses have a separate
size limit from individual lyrics and their disk cache. Local listening data
is aggregated for the dashboard while it is open. Last.fm and Discord stay
off by default. Each worker has a bounded request or update queue and the
Discord worker clears its activity on shutdown. `md-5` supplies the signature
required by the Last.fm API. Discord uses Tokio's Unix socket support and
Last.fm can use the system's optional Secret Service helper.

Playback controls, Kitty artwork, LRCLIB lookup and alternate selection,
themes and profile editing were exercised on Arch Linux with Hyprland and
live Spotify. Audio checks covered CAVA and the PulseAudio monitor, including
stopping `parec` when leaving the chart. The startup and sample-lyric
screenshots use an isolated D-Bus fixture. The sleep timer paused a fixture
player after about 60 seconds of actual elapsed time.

In the same 1,510 px Kitty window, Classic measured 72, 125 and 143
columns in Centered, Adaptive and Expanded mode with Spacious density.
The launcher was also checked at 460 × 585 and Compact Bar at 610 × 150.
VS Code 1.147.0 displayed live Spotify artwork in both default half-block
mode and the Kitty override with terminal images and GPU acceleration enabled.

The live Discord desktop socket was available. Discord publish and clear,
and Last.fm signature and playback accounting, were checked with local tests.
Live account authorization, scrobble delivery and Discord profile publication
require service credentials or a registered application ID. The rendering
benchmark uses default-disabled integrations and does not measure their
external service latency.

### Visual and credential review

The consolidation review exercised the four Agnes expressions in PNG,
Braille and ASCII in Kitty on Hyprland. A delayed private D-Bus fixture
made both startup stages visible. The terminal transcript showed four PNG
uploads and deletion of the owned image before the launcher. Fast discovery
and Quick start opened the launcher before the PNG upload deadline. A
separate check with animation disabled showed one upload, and Escape
cleared the portrait while the session bus was still pending.

The same desktop was used to inspect the six player views, launcher,
studios, settings, setup, dialogs and tool screens in wide and narrow
windows. The PNG originals were preserved and the rendering files can be
rebuilt from them. Automated checks cover shared portrait dimensions,
stable Kitty placement and disabled integrations creating no worker or
channel. A playback check with both integrations disabled observed no
credential helper, Discord IPC connection, scrobble queue or child process.
The relaunch and subprocess paths drop Last.fm credential
variables before running their helpers. Current Last.fm and Discord service
authorization remains unverified.

## Spotty 0.10.0 and 0.11.0

Both releases ran on Arch Linux x86_64 (kernel 7.3.5-arch1-1) on the same
AMD Ryzen 5 5600 desktop and in a 104 × 28 PTY. Each short case ran for
about six seconds, and the Classic continuation ran for 60 seconds.
The fixture, cache handling and configuration were the same. Both builds
ran with history and external integrations disabled and audio capture off.
The runs were sequential with normal desktop activity. Release binary hashes
and per-case metrics are available in the [raw comparison](results-0.11.0.json).

| Case | CPU, % of one core | Peak RSS, MiB | Rendered frames | Child processes |
| --- | ---: | ---: | ---: | ---: |
| Cold launcher | 0.00 → 0.00 | 12.65 → 13.06 | 6 → 6 | 0 → 0 |
| Disconnected launcher | 0.00 → 0.00 | 9.26 → 10.07 | 0 → 0 | 0 → 0 |
| Paused Classic | 0.00 → 0.00 | 12.34 → 12.38 | 0 → 0 | 0 → 0 |
| Classic | 0.00 → 0.00 | 11.77 → 12.28 | 6 → 6 | 0 → 0 |
| Lyrics | 0.00 → 0.00 | 12.15 → 12.35 | 6 → 6 | 0 → 0 |
| Track changes | 0.00 → 0.00 | 12.77 → 13.08 | 12 → 12 | 0 → 0 |
| Classic, 60 s | 0.03 → 0.03 | 11.96 → 12.50 | 66 → 66 | 0 → 0 |

Values are **0.10.0 → 0.11.0**. The 60-second run used 0.03% of a core in
both versions, with 66 frames, 4,933 PTY bytes, 7 MPRIS GetAll calls
and 0 child processes each. Idle and paused playback drew zero frames.
Peak Classic RSS rose by 0.54 MiB in the 60-second case. The six-second
samples have coarser CPU resolution. This comparison measures the
application and PTY paths and leaves terminal image uploads and compositor
costs outside the timed workloads.

Release checks covered 54 unit tests, a private D-Bus integration test,
Kitty and Hyprland with multiple window sizes, VS Code with graphical
images disabled, and both optional audio worker lifecycles. UI and GIF
captures used observed MPRIS test playback and local LRC. A Spotify desktop
instance and credentials for live Last.fm or Discord publication were
unavailable during this verification.

## Spotty 0.11.0 and 0.11.1

Both release builds used the same Arch Linux host, private MPRIS service,
104 × 28 PTY and 5-second samples. The sustained Classic case ran for
36 seconds. Audio capture, history and external integrations were off.
Results measure the Spotty process and PTY output. Terminal and compositor
costs are outside this comparison. [Raw data and binary hashes](results-0.11.1.json).

| Case | CPU, % of one core | Peak RSS, MiB | Frames | Child processes |
| --- | ---: | ---: | ---: | ---: |
| Cold launcher | 0.20 → 0.00 | 12.28 → 13.59 | 5 → 6 | 0 → 0 |
| Disconnected launcher | 0.00 → 0.00 | 9.16 → 9.67 | 0 → 1 | 0 → 0 |
| Paused Classic | 0.00 → 0.00 | 11.63 → 12.04 | 0 → 0 | 0 → 0 |
| Classic | 0.00 → 0.00 | 11.74 → 12.08 | 5 → 5 | 0 → 0 |
| Launcher navigation | 0.00 → 0.00 | 9.55 → 9.78 | 10 → 11 | 0 → 0 |
| Classic, 36 s | 0.03 → 0.03 | 11.80 → 12.12 | 39 → 39 | 0 → 0 |

Values are **0.11.0 → 0.11.1**. In sustained Classic the sampled RSS change
from first to last sample was 0.00 → 0.00 MiB.
Paused playback produced zero frames in both builds. The disconnected
launcher produced 0 → 1 frames after the
readiness marker. All five navigation actions were observed in both.

The cold launcher appeared after about 22 ms in 0.11.0 and
1.51 s with the default startup presentation in 0.11.1.
Direct Classic started in 11.6 ms in 0.11.1. Quick startup and
Esc bypass the presentation. These samples do not establish long-term
memory behavior.

## Spotty 0.11.1 and 0.12.0

Both release binaries used the same Arch desktop, private MPRIS playback
and 104 × 28 PTY. The short samples lasted about five seconds, and the
sustained Classic case lasted 36 seconds. The test disabled integration
workers and used no audio monitor. Terminal compositor costs are outside
these measurements. [Raw data and release hashes](results-0.12.0.json).

| Case | CPU, % of one core | Peak RSS, MiB | Frames | Child processes |
| --- | ---: | ---: | ---: | ---: |
| Cold launcher | 0.00 → 0.00 | 12.93 → 13.00 | 6 → 12 | 0 → 0 |
| Disconnected launcher | 0.00 → 0.00 | 9.59 → 9.60 | 1 → 6 | 0 → 0 |
| Paused Classic | 0.00 → 0.00 | 12.03 → 12.09 | 0 → 0 | 0 → 0 |
| Classic | 0.00 → 0.00 | 11.95 → 11.90 | 5 → 5 | 0 → 0 |
| Launcher navigation | 0.00 → 0.00 | 9.89 → 9.40 | 11 → 11 | 0 → 0 |
| Classic, 36 s | 0.03 → 0.03 | 11.95 → 12.19 | 38 → 39 | 0 → 0 |

Values are **0.11.1 → 0.12.0**. The cold launcher appeared at
1.51 s and 3.01 s respectively.
The four-stage startup accounts for the extra presentation time. Only
the first 330 ms on the launcher are eligible for the title sweep.
Direct Classic reached its first track frame in 8.6 ms.
The sustained sample saw 0.00 MiB of observed RSS growth.
A 36-second test is too short to establish long-term memory behavior.

## Spotty 0.12.0 and 0.12.1

The release binaries ran in a 104 × 28 PTY on the same Arch Linux desktop,
with a private MPRIS fixture. Short samples lasted five seconds. The
Classic continuation lasted 45 seconds. Both runs used the default text
startup, with history, music integrations and audio capture disabled.
[Raw results and release binary hashes](results-0.12.1.json).

| Case | First marker, ms | CPU, % of one core | Peak sampled RSS, MiB | Application child processes |
| --- | ---: | ---: | ---: | ---: |
| Cold launcher | 3009.04 → 3009.29 | 0.00 → 0.00 | 12.77 → 13.52 | 0 → 0 |
| Disconnected launcher | 3006.49 → 3006.34 | 0.00 → 0.00 | 9.52 → 10.05 | 0 → 0 |
| Paused Classic | 5.32 → 6.01 | 0.00 → 0.00 | 11.93 → 12.25 | 0 → 0 |
| Classic | 5.91 → 6.23 | 0.00 → 0.00 | 11.81 → 12.53 | 0 → 0 |
| Navigation | 3005.79 → 3007.03 | 0.00 → 0.20 | 9.54 → 10.17 | 0 → 0 |
| Classic, 45 s | 5.96 → 5.74 | 0.02 → 0.02 | 11.78 → 12.64 | 0 → 0 |

Values are **0.12.0 → 0.12.1**. The launcher marker is its first visible
menu item. Title animation can continue after that marker. Paused Classic
wrote zero PTY bytes in both versions. The 45-second run wrote 3,647 bytes
in each version, and mean sampled RSS was flat within each run. The
0.12.1 disconnected launcher wrote 395 bytes after its first menu marker,
down from 964. The PTY run measures the text fallback and excludes Kitty
composition costs.

## Spotty 0.12.2 and 0.13.0

Both release binaries ran on the same Arch Linux host with a 104 × 28 PTY,
a private MPRIS fixture and external integrations disabled. Short samples
ran six seconds and sustained Classic ran 45 seconds. The PTY uses the
terminal text fallback and does not measure Kitty or compositor costs.
[Raw results](results-0.13.0.json).

| Scenario | CPU, % of one core | Peak RSS, MiB | Rendered frames | Child processes |
| --- | ---: | ---: | ---: | ---: |
| Cold launcher | 0.00 → 0.00 | 13.80 → 13.91 | 14 → 14 | 0 → 0 |
| Disconnected launcher | 0.00 → 0.00 | 10.07 → 10.58 | 8 → 7 | 0 → 0 |
| Paused Classic | 0.00 → 0.00 | 12.71 → 13.09 | 0 → 0 | 0 → 0 |
| Classic | 0.00 → 0.00 | 12.46 → 13.14 | 6 → 6 | 0 → 0 |
| Navigation | 0.00 → 0.00 | 10.32 → 10.38 | 13 → 12 | 0 → 0 |
| Classic, 45 s | 0.00 → 0.02 | 12.80 → 13.04 | 49 → 49 | 0 → 0 |

Each cell shows **0.12.2 → 0.13.0**. Launcher availability remained near
3.01 seconds, including the configured presentation. The idle counts
include the one-time title reveal. Paused Classic produced no additional
frames. Startup blends share their PNG buffer and retain only the
expressions needed for the current transition. The measured Classic
sample still peaked 0.24 MiB higher over 45 seconds.

## Spotty 0.13.0 and 0.14.0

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

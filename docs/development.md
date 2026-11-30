## 〢 🛠️ Development

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
dbus-run-session -- cargo test --locked player::mpris::integration -- --ignored --test-threads=1
scripts/build-release.sh
cargo package --locked
```

The private D-Bus tests cover discovery, player priority, manual selection, exclusions, reconnects and playback commands.
From the Git source checkout, use `python3 assets/startup/prepare.py` to regenerate the startup derivatives
from the supplied static portrait and four expressions. This asset preparation command uses
ImageMagick and updates only missing or outdated files. The full PNG, ASCII
and Braille portraits are bundled. Compact text portraits are scaled on
demand, cached during startup and released when the splash closes.
Building and running Spotty does not require Python.
See the [performance benchmark](../benchmarks/README.md) for measurements
and instructions to compare release binaries on your system.
When reporting a regression, include the terminal and player versions,
viewport dimensions, and reproduction steps. The
[release workflow](https://github.com/wintercraxker/SpottyTUI/blob/main/.github/workflows/release-binary.yml) stages both
commands for Linux and an Arch package, with checksums and release notes.
The release build remaps paths in panic locations to keep workstation
directories out of artifacts.
A maintainer can publish a reviewed tag and upload those artifacts to a draft,
then publish the draft when it has been reviewed and approved. The [Arch recipe](../packaging/PKGBUILD) builds from a
local checkout. A distributable AUR recipe needs a tagged source URL and
checksum.

See [Music experience](music-experience.md) for playback timing, layouts,
and the meaning of listening metrics.

### README translations

Use the root [English README](../README.md) as the source of truth. Update it
first, then mirror the changes in each `docs/i18n/README.<locale>.md`. Keep the
same sections, tables, commands, CLI labels and benchmark figures. Share the
existing media by pointing back to the repository root with `../../`. When
renaming a translated heading, update its explicit anchor and navigation link
together. Keep the same language order on all ten pages and bold the current
language. Run `python3 scripts/check-project.py` to check the selectors, local
links, code samples and shared resources.

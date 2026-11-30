# Contributing to Spotty TUI

Develop on Linux with stable Rust and a desktop D-Bus session. See the
[development guide](docs/development.md) for the local checks and
[troubleshooting](docs/troubleshooting.md) for a sanitized diagnostics
report. Include the expected behavior, observed behavior, terminal
protocol and viewport dimensions when relevant. Keep patches focused
and include tests covering new behavior.

## Commit messages

Use `<emoji> <type>: <description>`. Write a short, lowercase description
in English and keep unrelated changes in separate commits.

| Type | Prefix | Example description |
| --- | --- | --- |
| feat | 🍭 feat: | add release update checker |
| fix | 🍡 fix: | resolve executable path detection |
| style | 🍥 style: | refine theme studio layout |
| refactor | 🍙 refactor: | simplify startup renderer |
| perf | 🍤 perf: | reduce artwork cache memory |
| docs | 🍣 docs: | improve installation instructions |
| chore | 🍢 chore: | expand gitignore rules |
| test | 🍡 test: | verify isolated cargo installation |
| build | 🍙 build: | improve arch packaging |
| ci | 🍢 ci: | validate release archives |
| release | 🍭 release: | v0.15.0 |

Release notes come from [CHANGELOG.md](CHANGELOG.md), so a tool does not
need to infer the Conventional Commit type from its emoji prefix.

A contribution may include public configuration examples and genuine
captures taken in an isolated desktop window. Keep API credentials,
listening history and personal settings out of all commits and reports.
See the [code of conduct](CODE_OF_CONDUCT.md) for participation standards.

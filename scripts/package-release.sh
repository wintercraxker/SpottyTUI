#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname -- "$0")/.."

output=${1:-dist}
target=${CARGO_TARGET_DIR:-target}/release
[[ $(uname -s) == Linux && $(uname -m) == x86_64 ]]
asset=spotty-tui-linux-x86_64
work=$(mktemp -d)
trap 'rm -r -- "$work"' EXIT
bundle=$work/$asset
mkdir -p "$bundle" "$output"
for command in spotty-tui spotty; do
  install -m755 "$target/$command" "$bundle/$command"
  if LC_ALL=C strings "$bundle/$command" | grep -F "${HOME:-/home/}/" >/dev/null; then
    echo 'Release binary contains a build account path. Run scripts/build-release.sh.' >&2
    exit 1
  fi
done
cp LICENSE CHANGELOG.md "$bundle/"
version=$("$bundle/spotty" --version)
cat > "$bundle/README.txt" <<DOC
$version
Linux x86_64

Start a player in your desktop session, then run ./spotty or ./spotty-tui.
Run ./spotty doctor --sanitized to diagnose installation and D-Bus issues.
Run ./spotty update --check to check for a published version.

config.toml is an example with optional integrations disabled.
completions/ contains completion definitions for both command names.
Add the chosen installation's bin directory to PATH for bare commands.

Source and documentation
https://github.com/wintercraxker/SpottyTUI
DOC
cp config/example.toml "$bundle/config.toml"
for command in spotty spotty-tui; do
  for shell in bash zsh fish; do
    install -d "$bundle/completions/$shell"
    "$bundle/$command" completions "$shell" > "$bundle/completions/$shell/$command"
  done
done
tar -C "$work" -czf "$output/$asset.tar.gz" "$asset"
(
  cd "$output"
  sha256sum "$asset.tar.gz" > "$asset.tar.gz.sha256"
)

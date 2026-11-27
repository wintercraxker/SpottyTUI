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
install -m755 "$target/spotty-tui" "$target/spotty" "$bundle/"
cp LICENSE README.md CHANGELOG.md "$bundle/"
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

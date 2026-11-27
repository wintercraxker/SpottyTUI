#!/usr/bin/env bash
set -euo pipefail
root=$(cd -- "$(dirname -- "$0")/.." && pwd)
work=$(mktemp -d)
trap 'rm -r -- "$work"' EXIT
build_cargo_home=${CARGO_HOME:-$HOME/.cargo}
export RUSTUP_HOME=${RUSTUP_HOME:-$HOME/.rustup}
export HOME=$work/home XDG_CONFIG_HOME=$work/config XDG_CACHE_HOME=$work/cache XDG_STATE_HOME=$work/state
mkdir -p "$HOME" "$work/elsewhere"
cd "$work/elsewhere"

verify() {
  local expected=$1 shell command
  export PATH="$expected:$original_path"
  for command in spotty spotty-tui; do
    test "$(command -v "$command")" = "$expected/$command"
    "$command" --version | grep '^spotty-tui [0-9]'
    "$command" --help | grep doctor
    "$command" doctor --sanitized | grep -F 'Both commands found on PATH'
    for shell in bash zsh fish; do
      "$command" completions "$shell" > "$work/$command.$shell"
      grep -F "$command" "$work/$command.$shell" >/dev/null
    done
  done
  dbus-run-session -- python3 "$root/scripts/test-embedded-startup.py" "$expected/spotty"
  bash -c 'command -v spotty' | grep -Fx "$expected/spotty"
  if command -v zsh >/dev/null; then
    zsh -fc 'command -v spotty' | grep -Fx "$expected/spotty"
  fi
  if command -v fish >/dev/null; then
    fish --no-config -c 'command -v spotty' | grep -Fx "$expected/spotty"
  fi
}

original_path=$PATH
case ${1:-} in
  --cargo)
    # Preserve the build user's shared registry while installing to an empty prefix.
    export CARGO_HOME=$build_cargo_home
    cargo install --locked --path "$root" --root "$work/installed" --target-dir "${CARGO_TARGET_DIR:-$root/target}"
    verify "$work/installed/bin"
    cargo uninstall --root "$work/installed" spotty-tui
    test ! -e "$work/installed/bin/spotty"
    test ! -e "$work/installed/bin/spotty-tui"
    ;;
  --release)
    export FIXTURE_RELEASES=$(cd -- "$2" && pwd)
    asset=spotty-tui-linux-x86_64.tar.gz
    mkdir -p "$work/shim" "$work/prefix/bin" "$XDG_CONFIG_HOME/spotty-tui" "$work/altered"
    printf 'personal preferences\n' > "$XDG_CONFIG_HOME/spotty-tui/config.toml"
    # Exercise HTTPS-independent install logic using the exact release artifacts.
    cat > "$work/shim/curl" <<'SH'
#!/bin/sh
set -eu
while [ "$#" -gt 2 ]; do
  if [ "$1" = --output ]; then break; fi
  shift
done
[ "$1" = --output ] && [ "$#" -eq 3 ]
case "$3" in
  https://github.com/wintercraxker/SpottyTUI/releases/latest/download/*) ;;
  *) exit 1 ;;
esac
cp -- "$FIXTURE_RELEASES/${3##*/}" "$2"
SH
    chmod +x "$work/shim/curl"
    installer() { PATH="$work/shim:$original_path" "$root/install.sh" --prefix "$work/prefix" "$@"; }
    printf 'unmanaged\n' > "$work/prefix/bin/spotty"
    if installer > "$work/unmanaged.out" 2>&1; then exit 1; fi
    grep -Fx 'unmanaged' "$work/prefix/bin/spotty"
    mv "$work/prefix/bin/spotty" "$work/unmanaged"
    installer | tee "$work/installed.out"
    grep -F "put $work/prefix/bin first on PATH" "$work/installed.out"
    verify "$work/prefix/bin"
    old=$(readlink "$work/prefix/lib/spotty-tui-release/current")
    cp "$FIXTURE_RELEASES/$asset.sha256" "$work/altered/"
    printf 'damaged archive\n' > "$work/altered/$asset"
    if FIXTURE_RELEASES=$work/altered installer > "$work/corrupt.out" 2>&1; then exit 1; fi
    grep -F 'Checksum mismatch' "$work/corrupt.out"
    test "$old" = "$(readlink "$work/prefix/lib/spotty-tui-release/current")"
    installer
    test "$old" != "$(readlink "$work/prefix/lib/spotty-tui-release/current")"
    test ! -e "$work/prefix/lib/spotty-tui-release/$old"
    installer --uninstall
    test ! -e "$work/prefix/bin/spotty"
    test ! -e "$work/prefix/bin/spotty-tui"
    grep -Fx 'personal preferences' "$XDG_CONFIG_HOME/spotty-tui/config.toml"
    ;;
  *) echo 'Usage: test-installation.sh --cargo | --release /absolute/path/to/dist' >&2; exit 2 ;;
esac

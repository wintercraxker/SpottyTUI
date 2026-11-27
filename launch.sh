#!/bin/sh
set -eu

cd -- "$(dirname -- "$0")"
target_dir=${CARGO_TARGET_DIR:-target}
binary=$target_dir/release/spotty-tui
stamp=$target_dir/.spotty-tui-launch-build
run_cargo() (
    unset SPOTTY_LASTFM_KEY SPOTTY_LASTFM_SECRET SPOTTY_LASTFM_SESSION SPOTTY_LASTFM_USERNAME
    cargo "$@"
)

force=false
if [ "${1:-}" = "--rebuild" ]; then
    force=true
    shift
fi

reference=$stamp
if [ ! -f "$reference" ]; then reference=$binary; fi

if [ "$force" = true ] || [ ! -x "$binary" ] ||
   [ -n "$(find src config assets/startup/rendered Cargo.toml Cargo.lock -newer "$reference" -print -quit)" ]; then
    if ! command -v cargo >/dev/null 2>&1; then
        printf '%s\n' 'Spotty TUI needs Cargo to build from this checkout.' >&2
        exit 1
    fi
    if [ "$force" = true ] && ! run_cargo clean --release --package spotty-tui --target-dir "$target_dir"; then
        printf '%s\n' 'Spotty TUI could not reset its build artifacts.' >&2
        exit 1
    fi
    if ! run_cargo build --locked --offline --release --bin spotty-tui --target-dir "$target_dir"; then
        printf '%s\n' 'Spotty TUI could not build offline. If the Cargo cache is incomplete, run cargo fetch --locked explicitly and try again.' >&2
        exit 1
    fi
    touch "$stamp"
fi
exec "$binary" "$@"

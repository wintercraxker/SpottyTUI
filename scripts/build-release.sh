#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname -- "$0")/.."

# Rust includes source locations in panic messages even in stripped builds.
# Keep useful diagnostics without putting a packager's directories in a binary.
separator=$'\x1f'
flags=${CARGO_ENCODED_RUSTFLAGS:-}
if [[ ! ${CARGO_ENCODED_RUSTFLAGS+x} && -n ${RUSTFLAGS:-} ]]; then
    read -r -a original <<< "$RUSTFLAGS"
    flags=$(IFS=$separator; printf '%s' "${original[*]}")
fi
cargo_home=${CARGO_HOME:-${HOME:?Set HOME or CARGO_HOME}/.cargo}
cargo_home=$(realpath -m -- "$cargo_home")
flags="${flags:+$flags$separator}--remap-path-prefix=$PWD=/build/spotty"
flags="$flags$separator--remap-path-prefix=$cargo_home=/build/cargo"
export CARGO_ENCODED_RUSTFLAGS=$flags
exec cargo build --locked --release --bins "$@"

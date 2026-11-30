#!/bin/sh
# Install the official Linux release into a user-owned prefix.
set -eu

repository=https://github.com/wintercraxker/SpottyTUI
prefix=${SPOTTY_INSTALL_PREFIX:-"$HOME/.local"}
operation=install
version=

fail() { printf 'spotty installer: %s\n' "$*" >&2; exit 1; }
usage() {
    printf '%s\n' 'Usage: install.sh [--version vX.Y.Z] [--prefix /path] [--uninstall]'
    printf '%s\n' 'Installs or updates in ~/.local by default. Uninstall keeps your settings.'
}

while [ "$#" -gt 0 ]; do
    case "$1" in
        --version) [ "$#" -ge 2 ] || fail 'Missing version'; version=$2; shift ;;
        --prefix) [ "$#" -ge 2 ] || fail 'Missing prefix'; prefix=$2; shift ;;
        --uninstall) operation=uninstall ;;
        --help|-h) usage; exit ;;
        *) fail "Unknown option $1" ;;
    esac
    shift
done
[ "$(uname -s)" = Linux ] || fail 'Only Linux is supported.'
case "$prefix" in /*) ;; *) fail 'Use an absolute installation prefix.' ;; esac
prefix=${prefix%/}
[ -n "$prefix" ] || fail 'Choose a user-owned installation prefix.'
bin=$prefix/bin
data=$prefix/lib/spotty-tui-release
owner=$data/installer-v1
current=$data/current
# Hold a lock on the prefix directory across ownership checks and replacement.
mkdir -p -- "$prefix/lib"
exec 9<"$prefix/lib"
flock -x 9

if [ -e "$data" ] || [ -L "$data" ]; then
    [ ! -L "$data" ] && [ -f "$owner" ] && [ ! -L "$owner" ] ||
        fail 'The installation directory is already owned by another installation.'
fi

for command in spotty spotty-tui; do
    path=$bin/$command
    if [ -e "$path" ] || [ -L "$path" ]; then
        [ -f "$owner" ] && [ -L "$path" ] && [ "$(readlink -- "$path")" = "$current/$command" ] ||
            fail "Existing command at $path is unmanaged. Use its package manager or another prefix."
    fi
done

if [ "$operation" = uninstall ]; then
    [ -f "$owner" ] || fail 'No release installer installation at this prefix.'
    for command in spotty spotty-tui; do
        if [ -L "$bin/$command" ]; then unlink "$bin/$command"; fi
    done
    old=$(readlink -- "$current" 2>/dev/null || :)
    if [ -L "$current" ]; then unlink "$current"; fi
    case "$old" in
        build.*) case "$old" in */*) ;; *) rm -r -- "$data/$old" ;; esac ;;
    esac
    unlink "$owner"
    rmdir "$data"
    printf '%s\n' 'Spotty removed. Configuration and history were kept.'
    exit
fi

case "$(uname -m)" in
    x86_64) arch=x86_64 ;;
    *) fail 'Prebuilt releases currently support x86_64. Build from source for other architectures.' ;;
esac
asset=spotty-tui-linux-$arch.tar.gz
if [ -n "$version" ]; then
    printf '%s\n' "$version" | grep -Eq '^v[0-9]+\.[0-9]+\.[0-9]+(-[A-Za-z0-9.-]+)?$' ||
        fail 'Use a version tag like v0.15.0.'
    download=$repository/releases/download/$version
else
    download=$repository/releases/latest/download
fi

work=$(mktemp -d)
build=
pending=
linked_spotty=
linked_tui=
ready=
created_owner=
cleanup() {
    trap - EXIT
    if [ -z "$ready" ]; then
        if [ -n "$linked_spotty" ]; then unlink "$bin/spotty"; fi
        if [ -n "$linked_tui" ]; then unlink "$bin/spotty-tui"; fi
        if [ -n "$pending" ]; then unlink "$pending" 2>/dev/null || :; fi
        if [ -n "$build" ]; then rm -r -- "$build"; fi
        if [ -n "$created_owner" ]; then
            unlink "$owner"
            rmdir "$data" 2>/dev/null || :
        fi
    fi
    rm -r -- "$work"
}
trap cleanup EXIT
trap 'exit 1' HUP INT TERM

download_file() {
    curl --disable --proto '=https' --proto-redir '=https' --fail --silent --show-error --location \
        --connect-timeout 10 --max-time 180 --output "$work/$1" "$download/$1"
}
download_file "$asset" || fail 'Release download failed. Check the tag and network.'
download_file "$asset.sha256" || fail 'Could not download the release checksum.'
expected=$(awk -v asset="$asset" '$2 == asset {print $1}' "$work/$asset.sha256")
printf '%s\n' "$expected" | grep -Eq '^[a-fA-F0-9]{64}$' || fail 'Invalid checksum file.'
printf '%s  %s\n' "$expected" "$asset" | (cd "$work" && sha256sum --check --status) ||
    fail 'Checksum mismatch. Installation stopped.'

old=$(readlink -- "$current" 2>/dev/null || :)
mkdir -p -- "$bin" "$data"
if [ ! -f "$owner" ]; then
    (set -C; printf '%s\n' 'Spotty release installer v1' > "$owner")
    created_owner=1
fi
build=$(mktemp -d "$data/build.XXXXXXXX")
for command in spotty spotty-tui; do
    tar -xOf "$work/$asset" "spotty-tui-linux-$arch/$command" > "$build/$command"
    chmod 755 "$build/$command"
    "$build/$command" --version
done
if [ ! -L "$bin/spotty" ]; then ln -s -- "$current/spotty" "$bin/spotty"; linked_spotty=1; fi
if [ ! -L "$bin/spotty-tui" ]; then ln -s -- "$current/spotty-tui" "$bin/spotty-tui"; linked_tui=1; fi
pending=$build.link
ln -s -- "${build##*/}" "$pending"
mv -Tf -- "$pending" "$current"
ready=1
case "$old" in
    build.*) case "$old" in */*) ;; *) rm -r -- "$data/$old" ;; esac ;;
esac
if [ "$(command -v spotty 2>/dev/null || :)" != "$bin/spotty" ]; then
    printf 'Use %s/spotty or put %s first on PATH.\n' "$bin" "$bin"
fi
printf 'Installed spotty and spotty-tui in %s.\n' "$bin"

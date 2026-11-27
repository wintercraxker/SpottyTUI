#!/usr/bin/env bash
# Generate a source-based AUR recipe from an actually published tag.
set -euo pipefail
tag=${1:-}
destination=${2:-}
[[ $tag =~ ^v([0-9]+\.[0-9]+\.[0-9]+)$ && -n $destination ]] || {
    echo 'Usage: prepare-aur.sh vX.Y.Z /new/output/directory' >&2
    exit 2
}
version=${BASH_REMATCH[1]}
recipe="$(dirname -- "$0")/PKGBUILD"
url="https://github.com/wintercraxker/SpottyTUI/archive/refs/tags/$tag.tar.gz"
work=$(mktemp -d)
trap 'rm -r -- "$work"' EXIT
curl --disable --proto '=https' --proto-redir '=https' --fail --silent --show-error --location \
    --output "$work/source.tar.gz" "$url"
manifest=$(tar -xOzf "$work/source.tar.gz" "SpottyTUI-$version/Cargo.toml")
grep -Fx "version = \"$version\"" <<< "$manifest"
tar -tf "$work/source.tar.gz" > "$work/files"
grep -Fx "SpottyTUI-$version/Cargo.lock" "$work/files" >/dev/null
read -r checksum _ < <(sha256sum "$work/source.tar.gz")
sed -e '1c\# Maintainer: Spotty TUI contributors' \
    -e "s/^pkgver=.*/pkgver=$version/" \
    -e "s|^source=()|source=('spotty-tui-$version.tar.gz::$url')|" \
    -e "s/^sha256sums=()/sha256sums=('$checksum')/" \
    -e 's|"$startdir/\.\."|"$srcdir/SpottyTUI-$pkgver"|' \
    "$recipe" > "$work/PKGBUILD"
(cd "$work" && makepkg --printsrcinfo > .SRCINFO)
mkdir -- "$destination"
install -m644 "$work/PKGBUILD" "$work/.SRCINFO" "$destination/"

# Install Spotty on Linux

Spotty needs a Linux desktop with a D-Bus session and an MPRIS player. The
source build needs a recent stable Rust toolchain, Cargo, a C compiler, and
Git for a remote checkout. CAVA and Secret Service are optional.

## From source

```sh
git clone https://github.com/wintercraxker/SpottyTUI.git
cd SpottyTUI
cargo install --locked --path .
```

For a published source branch or tag:

```sh
cargo install --locked --git https://github.com/wintercraxker/SpottyTUI
cargo install --locked --git https://github.com/wintercraxker/SpottyTUI --tag v0.15.0
```

The pinned examples in this guide require the v0.15.0 tag and, for binary
installs, its published release assets. Until then, install from a source
checkout or choose an existing version from the GitHub releases page.

## Check PATH

Cargo installs both commands in the effective installation root's `bin`
directory. Cargo resolves that root from `--root`, `CARGO_INSTALL_ROOT`,
`install.root` in Cargo configuration, `CARGO_HOME`, then `~/.cargo`.

```sh
cargo install --list
"$HOME/.cargo/bin/spotty" --version
command -v spotty
spotty doctor --sanitized
```

If the direct path works and the bare command fails, add the bin directory
to your current Zsh or Bash session:

```sh
export PATH="$HOME/.cargo/bin:$PATH"
```

For Zsh, add that line to `~/.zshrc`. For interactive Bash, add it to
`~/.bashrc` and make sure your login profile sources it. For Fish, run
`fish_add_path "$HOME/.cargo/bin"` once. Replace the directory if you
configured a different Cargo install root. Open a fresh shell and verify
`spotty --version` and `spotty-tui --help`. If your shell sees an older
binary first, use `type -a spotty spotty-tui` and adjust the PATH order.
A Chaotic-AUR warning from a command-not-found handler is unrelated to
where Cargo installed the binary.

## Prebuilt binaries and installer

Download the x86_64 archive and checksum from a [published GitHub release](https://github.com/wintercraxker/SpottyTUI/releases).
Check the archive before extracting it. The examples assume both files
are in the current directory.

```sh
sha256sum -c spotty-tui-linux-x86_64.tar.gz.sha256
tar -xzf spotty-tui-linux-x86_64.tar.gz
./spotty-tui-linux-x86_64/spotty --version
```

Alternatively, download `install.sh` from the release source, inspect it, and
run `sh install.sh`. Use `--version v0.15.0` for an existing tag and
`--prefix /path/to/prefix` for a custom user-owned installation. The
installer checks the matching release checksum, installs both commands,
and updates installations it owns. Add `~/.local/bin` to PATH when using
the default prefix. The checksum verifies the bytes against the checksum
published with the release.

Remove the installer-managed commands with `sh install.sh --uninstall`
using the installation prefix. For Cargo, use `cargo uninstall spotty-tui`
with the original install root. Package manager installs should be removed
using that manager. Personal preferences, credentials and listening
history stay in the corresponding [XDG directories](configuration.md).
To remove them as a separate action, back up the files you want to keep
and remove the corresponding Spotty directories yourself.

## Arch Linux

From a source checkout run `cd packaging && makepkg -s`. Install its
`spotty-tui-*.pkg.tar.zst` using `sudo pacman -U`. A published release can
also contain the prebuilt Arch package.

After a source tag is live, a maintainer can run
`packaging/prepare-aur.sh v0.15.0 /path/to/new-aur-checkout` to generate the
source-based recipe and its `.SRCINFO`. The generator checks the source
archive and computes its actual checksum. The source recipe is the initial
choice because it builds against the current Arch libraries. A separate
`spotty-tui-bin` recipe makes sense once verified binary assets are
published and can declare conflicts and provides for the same command names.

Spotty has no published AUR package yet.

# Entropiks

Entropiks is a fullscreen animated noise screensaver for GNOME. It works with
Wayland or X11 and uses Mutter's idle monitor for automatic activation.
Flatpak is the only supported installation method. To build and run from
source, see [Development](#development).

## Build and install the Flatpak

To build a local bundle, configure Flathub and install `flatpak-builder` with
AppStream Compose. Alternatively, install `org.flatpak.Builder` from Flathub and
replace `flatpak-builder` below with `flatpak run org.flatpak.Builder`.

From the project root, run:

```sh
flatpak-builder --force-clean --install-deps-from=flathub \
  --state-dir=target/flatpak-state --repo=target/flatpak-repo \
  target/flatpak-build io.github._0ffgreed.entropiks.yml
flatpak build-bundle --runtime-repo=https://dl.flathub.org/repo/flathub.flatpakrepo \
  target/flatpak-repo target/entropiks.flatpak io.github._0ffgreed.entropiks stable
```

Install the bundle and launch Entropiks:

```sh
flatpak install --user target/entropiks.flatpak
flatpak run io.github._0ffgreed.entropiks
```

Launching Entropiks opens a windowed preview. Press `F11` to toggle fullscreen
and `Esc` to close the preview. Opening or closing the preview leaves the
background listener and login settings unchanged. `--preview` does the same
thing as launching without arguments.

To enable the screensaver, right-click the app icon and choose **Start Now and
at Login**, or run:

```sh
flatpak run io.github._0ffgreed.entropiks --enable-autostart
```

Allow background activity if GNOME asks. Entropiks starts listening without
opening a preview, both now and at login. The screensaver opens fullscreen
after **60 seconds** of inactivity and closes on input.

To use a different delay now and at login, quit the current listener first:

```sh
flatpak run io.github._0ffgreed.entropiks --quit
flatpak run io.github._0ffgreed.entropiks --enable-autostart --timeout 90
```

The Flatpak also accepts `--timeout 90` alone to set the delay and enable
login startup. `--quit` stops just the current session. To stop the listener
and remove login startup, choose **Stop and Disable at Login** or run with
`--disable-autostart`.

After changing `Cargo.lock`, regenerate the offline build sources with
[flatpak-cargo-generator](https://github.com/flatpak/flatpak-builder-tools/tree/master/cargo):

```sh
flatpak-cargo-generator.py Cargo.lock -o flatpak/cargo-sources.json
```

### “Unknown License” in GNOME Software

GNOME Software 51.1 skips the license when previewing a standalone `.flatpak`.
It recognizes `GPL-3.0-only` after installation. To see the license **before**
installing, register the local repository created by the build above, then
reopen the file in Software:

```sh
flatpak remote-add --user --no-gpg-verify --no-use-for-deps entropiks-local target/flatpak-repo
flatpak update --user --appstream entropiks-local
```

Use `--no-gpg-verify` only for your own unsigned local build. Software now
shows the repository entry. If you only needed a preview, remove the remote
with `flatpak remote-delete --user entropiks-local` before cleaning `target/`.

## Screensaver mode

To test a ten-second timeout without changing login startup, first quit any
running listener, then run:

```sh
flatpak run io.github._0ffgreed.entropiks --background --timeout 10
```

Leave the keyboard and pointer alone for ten seconds. Entropiks opens fullscreen
and closes on the next input. It stays running without a window between idle
periods.

Explicit `--background` mode defaults to 300 seconds. Choose a delay shorter than
GNOME's **Blank Screen** timeout. Entropiks leaves blanking, locking and
authentication to GNOME. It is not a screen lock.

Video playback keeps the automatic screensaver off. If playback starts while
the saver is visible, it closes. If it pauses or stops while the session is
still idle, the saver can return without waiting for more input. This does not
close a window you opened manually.

Entropiks checks GNOME idle requests (including browser video and presentations)
and playing video reported by MPRIS players. OBS capture and audio-only playback
such as LibreWolf's suspend-only request don't count as video. If OBS suppresses
Mutter's idle notifications, Entropiks uses the idle counter to schedule its next
check. It doesn't override OBS's request to keep GNOME itself awake.

Detection is best effort: a player that neither inhibits idle nor identifies a
video by MIME type or filename may go undetected.

Stop the test from another terminal with
`flatpak run io.github._0ffgreed.entropiks --quit`.
Only one instance runs per session.

## Development

You can build, test and preview Entropiks with Cargo. You only need the
[Flatpak build](#build-and-install-the-flatpak) to test packaging and login
startup.

### Install the build dependencies

On Linux, install Git, a C compiler, `pkg-config` and the development packages
for GTK 4 and libadwaita **1.4 or newer**.

**Fedora Silverblue:** Create a Toolbx container once, then enter it for each
session. Run the Fedora commands and the rest of the guide inside the container.

```sh
toolbox create entropiks
toolbox enter entropiks
```

**Fedora:**

```sh
sudo dnf install git gcc pkgconf-pkg-config gtk4-devel libadwaita-devel
```

**Debian 13+ or Ubuntu 24.04+:**

```sh
sudo apt update
sudo apt install git curl build-essential pkg-config libgtk-4-dev libadwaita-1-dev
```

### Set up Rust

Install [rustup](https://rustup.rs/) with the default stable toolchain, which
includes Cargo and `rustfmt`. The GTK bindings in `Cargo.lock` require Rust
**1.92 or newer**. If you already use rustup, run `rustup update stable`.

Open a new shell and check that it finds Rust and both libraries:

```sh
rustc --version
pkg-config --modversion gtk4 libadwaita-1
```

The second command prints the GTK version first, then the libadwaita version.
If a library is missing, check that you installed its development package in
the same environment where you run Cargo.

### Clone and check the project

```sh
git clone https://github.com/0ffgreed/entropiks.git
cd entropiks
cargo fmt --check
cargo check
cargo test
```

Cargo downloads the Rust dependencies on the first build. These checks do not
require a graphical session.

### Run from source

From the project root in a graphical session, run `cargo run`. GTK selects
Wayland or X11 automatically. The preview should open in a window. Press `F11`
to toggle fullscreen and `Esc` to close the window.

To test idle detection, use a GNOME session with Mutter and the session D-Bus.
Only one instance runs per session, so quit any running listener (including
the Flatpak) with `cargo run -- --quit` before starting your build:

```sh
cargo run -- --background --timeout 10
```

Leave the keyboard and pointer idle for ten seconds, then press a key to
dismiss the screensaver. Stop the listener from another terminal in the
project root with `cargo run -- --quit`. Neither mode changes login startup.

## License

Entropiks is licensed under the [GNU General Public License, version 3 only](LICENSE)
(`GPL-3.0-only`).

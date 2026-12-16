# Entropiks

Entropiks is a fullscreen animated noise screensaver for GNOME. It works with
Wayland or X11 and uses Mutter's idle monitor for automatic activation.
Flatpak is the only supported installation method.

## Build and install the Flatpak

To build a local bundle, configure Flathub and install `flatpak-builder` with
AppStream Compose. Alternatively, install `org.flatpak.Builder` from Flathub and
replace `flatpak-builder` below with `flatpak run org.flatpak.Builder`.

From the project root, run:

```sh
flatpak-builder --force-clean --install-deps-from=flathub \
  --state-dir=target/flatpak-state --repo=target/flatpak-repo \
  target/flatpak-build page.codeberg._0ffgreed.entropiks.yml
flatpak build-bundle --runtime-repo=https://dl.flathub.org/repo/flathub.flatpakrepo \
  target/flatpak-repo target/entropiks.flatpak page.codeberg._0ffgreed.entropiks stable
```

Install the bundle and launch Entropiks:

```sh
flatpak install --user target/entropiks.flatpak
flatpak run page.codeberg._0ffgreed.entropiks
```

**Launch Entropiks once after installing it.** Allow background activity if
GNOME asks. The app starts without a window and asks the desktop's Background
portal to start it again at login. No separate service or manual autostart
entry is needed. Flatpak installation itself cannot run the app.

The screensaver opens after **60 seconds** of inactivity and closes on input.
Right-click the app icon for **Preview Screensaver** or **Stop and Disable at
Login**. Launch the app normally to enable it again.

To use a different delay now and at login, quit the current listener first:

```sh
flatpak run page.codeberg._0ffgreed.entropiks --quit
flatpak run page.codeberg._0ffgreed.entropiks --timeout 90
```

`--quit` stops just the current session. `--disable-autostart` also removes
login startup. `--preview` opens the fullscreen window immediately without
changing login startup.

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
flatpak run page.codeberg._0ffgreed.entropiks --background --timeout 10
```

Leave the keyboard and pointer alone for ten seconds. Entropiks opens fullscreen
and closes on the next input. It stays running without a window between idle
periods. Use `--preview` for a manually controlled window.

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
`flatpak run page.codeberg._0ffgreed.entropiks --quit`.
Only one instance runs per session.

## Development

Run `cargo run` from the project root to open the fullscreen preview without
installing the Flatpak or changing login startup. `F11` toggles fullscreen and
`Esc` closes the window.

To test idle detection from source, quit any running listener first, then run
`cargo run -- --background --timeout 10`. Stop it from another terminal with
`cargo run -- --quit`.

## License

Entropiks is licensed under the [GNU General Public License, version 3 only](LICENSE)
(`GPL-3.0-only`).

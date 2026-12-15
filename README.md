# Entropiks

Fullscreen animated noise for GNOME on Wayland. Run `cargo run` to open it
immediately. `F11` toggles fullscreen and `Esc` closes the window.

## Flatpak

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
running listener, then run one of:

```sh
flatpak run page.codeberg._0ffgreed.entropiks --background --timeout 10
# Or from source:
cargo run -- --background --timeout 10
```

Leave the keyboard and pointer alone for ten seconds. Entropiks opens fullscreen
and closes on the next input. It stays running without a window between idle
periods. Use `--preview` in the Flatpak or `cargo run` from source for a
manually controlled window.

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
`flatpak run page.codeberg._0ffgreed.entropiks --quit` or `cargo run -- --quit`.
Only one instance runs per session.

## Start a native build at GNOME login

From the project directory, install the binary and the per-user XDG autostart
entry. Use an absolute executable path so GNOME doesn't need Cargo on its PATH.

```sh
cargo build --locked --release
install -Dm755 target/release/entropiks "$HOME/.local/bin/entropiks"
sh -c 'desktop-file-install --dir="${XDG_CONFIG_HOME:-$HOME/.config}/autostart" \
  --set-key=Exec --set-value="\"$HOME/.local/bin/entropiks\" --background --timeout 60" \
  data/page.codeberg._0ffgreed.entropiks.desktop'
```


This starts the listener at the next login with a one-minute delay. Change `60`
to adjust it. To disable autostart, remove the entry:

```sh
sh -c 'rm -f "${XDG_CONFIG_HOME:-$HOME/.config}/autostart/page.codeberg._0ffgreed.entropiks.desktop"'
```

Stop the current native listener with `"$HOME/.local/bin/entropiks" --quit`.

## License

Entropiks is licensed under the [GNU General Public License, version 3 only](LICENSE)
(`GPL-3.0-only`).

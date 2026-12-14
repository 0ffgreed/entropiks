# Entropiks

Fullscreen animated noise for GNOME on Wayland. Run `cargo run` to open it
immediately. `F11` toggles fullscreen and `Esc` closes the window.

## Screensaver mode

Try a short timeout without installing anything:

```sh
cargo run -- --background --timeout 10
```

Leave the keyboard and pointer alone for ten seconds. Entropiks opens fullscreen
and closes on the next input. It stays running without a window between idle
periods. A normal launch still opens a manually controlled window.

`--timeout` is in seconds and defaults to 300. Choose a delay shorter than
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

Run `cargo run -- --quit` from another terminal to stop the listener. Only one
instance runs per session; quit it before starting with a different timeout.

## Start at GNOME login

From the project directory, install the binary and the per-user XDG autostart
entry. Use an absolute executable path so GNOME doesn't need Cargo on its PATH.

```sh
cargo build --locked --release
install -Dm755 target/release/entropiks "$HOME/.local/bin/entropiks"
desktop-file-install --dir="${XDG_CONFIG_HOME:-$HOME/.config}/autostart" \
  --set-key=Exec --set-value="\"$HOME/.local/bin/entropiks\" --background --timeout 60" \
  data/page.codeberg._0ffgreed.entropiks.desktop
```

This starts the listener at the next login with a one-minute delay. Change `60`
to adjust it. To disable autostart and stop the current instance:

```sh
rm -f "${XDG_CONFIG_HOME:-$HOME/.config}/autostart/page.codeberg._0ffgreed.entropiks.desktop"
"$HOME/.local/bin/entropiks" --quit
```

---
name: update-flatpak
description: Update the installed Entropiks Flatpak from this checkout. Use when asked to rebuild and install local changes on the current system, preserving the running session, GNOME launcher and login settings.
---

# Update the installed Entropiks Flatpak

Use this workflow when the user asks to deploy local changes. For a build,
test or inspection request, stop before installation.

Run commands from the repository root on the **host**. If the agent runs
inside Flatpak, prefix each command below with `flatpak-spawn --host`.
Use the host's session bus, home directory and Flatpak installation.

## 1. Identify the installation and record the session

```sh
python3 .opencode/skills/update-flatpak/scripts/status.py
```

The helper uses PyGObject and libflatpak. Record the full commit, installation,
branch, running command and windows, login command, visible launcher and pin.
If introspection is unavailable, check `flatpak list --app`, `flatpak ps`,
`flatpak info --show-commit`, the host's XDG autostart entries and GNOME
favorites directly. Match the exact application ID.

- The only supported target is `io.github._0ffgreed.entropiks//stable`.
  Use the existing installation scope, normally `--user`.
- Confirm the target against the manifest and active launcher. If only a
  system installation exists, change it only with explicit authorization.
  Resolve a missing or ambiguous target before installing.
- Record running state separately from login settings. A stopped app can
  still have autostart enabled. A native process can own the same D-Bus name.

## 2. Build the current checkout

Run `cargo fmt --check`, `cargo check` and `cargo test` in the development
environment. Stop on failure. Build a fresh bundle, including working tree edits:

```sh
sh .opencode/skills/update-flatpak/scripts/build.sh
```

The script uses the existing source cache and prints a unique bundle path.
If sources are missing and downloads are allowed, retry with `--allow-download`.
For missing SDKs or stale Cargo sources, follow the Flatpak section of `README.md`.
Never substitute a bundle left over from an earlier build.

## 3. Install and confirm the exact commit

Replace `BUNDLE` with the path printed by this build. Recheck the session
and confirm the candidate's ID, architecture, branch and full commit:

```sh
python3 .opencode/skills/update-flatpak/scripts/status.py BUNDLE
```

Stop if the candidate is invalid or targets the wrong ref. If libflatpak
introspection is unavailable, check the fresh build's `repo` with
`flatpak repo --commits=REF REPO`, using the full `app/ID/ARCH/BRANCH` ref.
`Matches bundle: True` means installation can be skipped. Use the same
explicit scope throughout. For a personal update:

```sh
flatpak install --user --or-update --noninteractive --bundle BUNDLE
flatpak info --user --show-commit io.github._0ffgreed.entropiks//stable
flatpak run --user io.github._0ffgreed.entropiks//stable --help
```

Require the installed commit to equal the bundle commit. `--version` can
stay unchanged across builds. If installation or verification fails, leave
the running process intact and report the observed commit and error.

## 4. Preserve behavior

- Keep the existing portal entry, permissions, favorites and desktop overrides.
  Leave a stopped app stopped.
- If a preview is open, a native process owns the name, or the active mode
  is unclear, leave it running and report when the new build will take effect.
- Restart only a confirmed background listener still running the old commit.
  Recheck its instance ID, scope, window state and timeout. Run the first
  command, wait for that instance to exit, then run the second as a background
  job. Substitute the original session delay for `SECONDS`:

  ```sh
  flatpak run --user io.github._0ffgreed.entropiks//stable --quit
  flatpak run --user io.github._0ffgreed.entropiks//stable --background --timeout SECONDS
  ```

  Plain `--background` defaults to 300 seconds. A standalone `--timeout`
  changes login startup. Never replay a portal request to restart a listener.
- Run `status.py BUNDLE` again. Check the launcher, pin, login delay, running
  commit and window state. For graphical testing use an isolated session:
  no arguments open a windowed preview; login starts silently; idle goes
  fullscreen. Avoid opening a preview on the user's desktop just to test.
- Report the updated scope, app ID, commit and any deferred restart.

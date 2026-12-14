# Entropiks

Entropiks is a Rust 2024 desktop app built with GTK4 and libadwaita. The entry point is `src/main.rs`.

- Use the GTK, GDK, GIO, and GLib re-exports from `adw`.
- Keep Wayland backend selection before GTK opens the display.
- After code changes, run `cargo fmt --check`, `cargo check`, and `cargo test`.
- For UI changes, run `cargo run` in a Wayland session. Verify the app starts fullscreen, `F11` toggles fullscreen, and `Esc` closes the window.

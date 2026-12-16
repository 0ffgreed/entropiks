# Entropiks

Entropiks is a Rust 2024 desktop app built with GTK4 and libadwaita. The entry point is `src/main.rs`.

- Use the GTK, GDK, GIO, and GLib re-exports from `adw`.
- Let GTK select the display backend.
- After code changes, run `cargo fmt --check`, `cargo check`, and `cargo test`.
- For UI changes, run `cargo run` in a graphical session. Verify the app starts fullscreen, `F11` toggles fullscreen, and `Esc` closes the window.

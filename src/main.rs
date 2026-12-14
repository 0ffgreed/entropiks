use adw::{gdk, gio, glib, gtk, prelude::*};

fn main() -> glib::ExitCode {
    // Select native Wayland before GTK opens the display.
    gdk::set_allowed_backends("wayland");

    let app = adw::Application::builder()
        .application_id("org.example.AdwFullscreen")
        .build();

    app.connect_activate(activate);
    app.run()
}

fn activate(app: &adw::Application) {
    if let Some(window) = app.active_window() {
        window.present();
        return;
    }

    let label = gtk::Label::new(Some("F11 toggles fullscreen   ·   Esc quits"));
    let view = adw::ToolbarView::new();
    view.add_top_bar(&adw::HeaderBar::new());
    view.set_content(Some(&label));

    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("Fullscreen Demo")
        .default_width(800)
        .default_height(500)
        .content(&view)
        .fullscreened(true)
        .build();

    // Keep the header in sync even if the compositor changes fullscreen state.
    window
        .bind_property("fullscreened", &view, "reveal-top-bars")
        .invert_boolean()
        .sync_create()
        .build();

    let toggle = gio::ActionEntry::builder("toggle-fullscreen")
        .activate(|window: &adw::ApplicationWindow, _, _| {
            window.set_fullscreened(!window.is_fullscreen());
        })
        .build();

    window.add_action_entries([toggle]);
    app.set_accels_for_action("win.toggle-fullscreen", &["F11"]);
    app.set_accels_for_action("window.close", &["Escape"]);
    window.present();
}

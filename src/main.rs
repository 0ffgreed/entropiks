mod autostart;
mod cli;
mod noise;
mod screensaver;

use std::{cell::OnceCell, error::Error, ops::ControlFlow};

use adw::{gdk, gio, glib, prelude::*};
use cli::Launch;

const APP_ID: &str = "io.github._0ffgreed.entropiks";

fn main() -> glib::ExitCode {
    run().unwrap_or_else(|error| {
        eprintln!("{error}");
        glib::ExitCode::FAILURE
    })
}

fn run() -> Result<glib::ExitCode, Box<dyn Error>> {
    let (launch, autostart) = cli::parse();
    if let Some(change) = autostart {
        // A denied portal request must not affect an already running listener.
        glib::MainContext::default().block_on(change.apply())?;
    }

    let app = adw::Application::builder()
        .application_id(APP_ID)
        .flags(gio::ApplicationFlags::HANDLES_COMMAND_LINE)
        .build();
    let background = OnceCell::new();
    let listen = gio::ActionEntry::builder("background")
        .parameter_type(Some(glib::VariantTy::UINT32))
        .activate(move |app: &adw::Application, _, parameter| {
            let Some(seconds) = parameter.and_then(|p| p.get::<u32>()).filter(|s| *s > 0) else {
                return;
            };
            if let Some(bus) = app.dbus_connection() {
                background.get_or_init(|| screensaver::start(app, &bus, u64::from(seconds) * 1000));
            }
        })
        .build();
    let quit = gio::ActionEntry::builder("quit")
        .activate(|app: &adw::Application, _, _| app.quit())
        .build();
    app.add_action_entries([listen, quit]);
    app.connect_activate(activate);

    // Forward only the validated launch request. GApplication waits for the
    // primary instance to handle it before Flatpak tears down the D-Bus proxy.
    app.connect_handle_local_options(move |_, options| {
        match launch {
            Launch::Preview => {}
            Launch::Background(seconds) => options.insert("background", seconds),
            Launch::Quit => options.insert("quit", true),
        }
        ControlFlow::Continue(())
    });
    app.connect_command_line(|app, command| {
        let options = command.options_dict();
        if let Some(seconds) = options.lookup_value("background", Some(glib::VariantTy::UINT32)) {
            if app.dbus_connection().is_none() {
                eprintln!("Background mode requires a session D-Bus connection");
                return glib::ExitCode::FAILURE;
            }
            app.activate_action("background", Some(&seconds));
        } else if options.contains("quit") {
            app.activate_action("quit", None);
        } else {
            app.activate();
        }
        glib::ExitCode::SUCCESS
    });
    Ok(app.run_with_args(&[env!("CARGO_PKG_NAME")]))
}

fn activate(app: &adw::Application) {
    if let Some(window) = app.active_window() {
        window.present();
        return;
    }
    build_window(app).present();
}

fn build_window(app: &adw::Application) -> adw::ApplicationWindow {
    let view = adw::ToolbarView::new();
    view.set_extend_content_to_top_edge(true);
    view.add_top_bar(&adw::HeaderBar::new());
    view.set_content(Some(&noise::canvas()));

    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("Entropiks")
        .default_width(800)
        .default_height(500)
        .content(&view)
        .build();

    // Follow fullscreen changes from both F11 and the compositor.
    let hidden_cursor = transparent_cursor();
    let sync_fullscreen = move |window: &adw::ApplicationWindow| {
        let fullscreen = window.is_fullscreen();
        view.set_reveal_top_bars(!fullscreen);
        window.set_cursor(fullscreen.then_some(&hidden_cursor));
    };
    sync_fullscreen(&window);
    window.connect_fullscreened_notify(sync_fullscreen);

    let toggle = gio::ActionEntry::builder("toggle-fullscreen")
        .activate(|window: &adw::ApplicationWindow, _, _| {
            window.set_fullscreened(!window.is_fullscreen());
        })
        .build();

    window.add_action_entries([toggle]);
    app.set_accels_for_action("win.toggle-fullscreen", &["F11"]);
    app.set_accels_for_action("window.close", &["Escape"]);
    window
}

fn transparent_cursor() -> gdk::Cursor {
    // GTK's named "none" cursor can leave the pointer visible in Flatpak.
    // Supply a transparent pixel instead of an empty cursor surface.
    let pixel = glib::Bytes::from_static(&[0; 4]);
    let texture = gdk::MemoryTexture::new(1, 1, gdk::MemoryFormat::R8g8b8a8, &pixel, 4);
    gdk::Cursor::from_texture(&texture, 0, 0, None)
}

#[test]
fn application_id_is_valid() {
    assert!(gio::Application::id_is_valid(APP_ID));
}

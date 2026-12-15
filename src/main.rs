mod autostart;
mod screensaver;

use std::{cell::OnceCell, error::Error, num::NonZeroU32, ops::ControlFlow};

use autostart::Autostart;

use adw::{gdk, gio, glib, gtk, gtk::cairo, prelude::*};

const APP_ID: &str = "page.codeberg._0ffgreed.entropiks";
const GRAIN: i32 = 1;

fn main() -> glib::ExitCode {
    // Select native Wayland before GTK opens the display.
    gdk::set_allowed_backends("wayland");

    let app = adw::Application::builder()
        .application_id(APP_ID)
        .flags(gio::ApplicationFlags::HANDLES_COMMAND_LINE)
        .build();
    let flatpak = std::env::var("FLATPAK_ID").as_deref() == Ok(APP_ID);
    if flatpak {
        app.add_main_option(
            "preview",
            glib::Char(0),
            glib::OptionFlags::NONE,
            glib::OptionArg::None,
            "Show the fullscreen window without changing login startup",
            None,
        );
        app.add_main_option(
            "disable-autostart",
            glib::Char(0),
            glib::OptionFlags::NONE,
            glib::OptionArg::None,
            "Disable startup at login and quit Entropiks",
            None,
        );
    }
    app.add_main_option(
        "background",
        glib::Char(0),
        glib::OptionFlags::NONE,
        glib::OptionArg::None,
        "Show the screensaver when the GNOME session is idle",
        None,
    );
    app.add_main_option(
        "timeout",
        glib::Char(0),
        glib::OptionFlags::NONE,
        // GLib omits zero-valued integer options, making --timeout 0 look absent.
        glib::OptionArg::String,
        if flatpak {
            "Idle delay in seconds (default: 60, or 300 with --background)"
        } else {
            "Idle delay for --background (default: 300 seconds)"
        },
        Some("SECONDS"),
    );
    app.add_main_option(
        "quit",
        glib::Char(0),
        glib::OptionFlags::NONE,
        glib::OptionArg::None,
        "Quit Entropiks, including the background listener",
        None,
    );

    app.connect_activate(activate);
    // Report errors to the invoking terminal even if another instance is running.
    app.connect_handle_local_options(move |_, options| match handle_options(options, flatpak) {
        Ok(()) => ControlFlow::Continue(()),
        Err(message) => {
            eprintln!("{message}");
            ControlFlow::Break(glib::ExitCode::FAILURE)
        }
    });
    let background = OnceCell::new();
    app.connect_command_line(move |app, command| {
        let options = command.options_dict();
        if options.contains("quit") {
            app.quit();
        } else if let Ok(Some(timeout_ms)) = options.lookup::<u64>("idle-ms") {
            let Some(bus) = app.dbus_connection() else {
                eprintln!("Background mode requires a session D-Bus connection");
                return glib::ExitCode::FAILURE;
            };
            background.get_or_init(|| screensaver::start(app, &bus, timeout_ms));
        } else {
            app.activate();
        }
        glib::ExitCode::SUCCESS
    });
    app.run()
}

fn handle_options(options: &glib::VariantDict, flatpak: bool) -> Result<(), Box<dyn Error>> {
    if let Some(change) = prepare_options(options, flatpak)? {
        // Resolve permission in the launching process before forwarding the
        // command to a running listener, so a denied request has no side effects.
        glib::MainContext::default().block_on(change.apply())?;
    }
    Ok(())
}

fn prepare_options(
    options: &glib::VariantDict,
    flatpak: bool,
) -> Result<Option<Autostart>, &'static str> {
    let mut modes = ["background", "quit", "preview", "disable-autostart"]
        .into_iter()
        .filter(|mode| options.contains(mode));
    let mode = modes.next();
    if modes.next().is_some() {
        return Err("Choose only one launch mode");
    }
    let enable = flatpak && mode.is_none();
    if enable || mode == Some("background") {
        let timeout = options.lookup::<String>("timeout").unwrap_or_default();
        let seconds = timeout
            .as_deref()
            .unwrap_or(if enable { "60" } else { "300" })
            .parse::<NonZeroU32>()
            .map_err(|_| "--timeout must be a positive number of seconds")?
            .get();
        options.insert("idle-ms", u64::from(seconds) * 1000);
        return Ok(enable.then_some(Autostart::Enable(seconds)));
    }
    if options.contains("timeout") {
        return Err("--timeout requires screensaver mode");
    }
    if flatpak && mode == Some("disable-autostart") {
        options.insert("quit", true);
        return Ok(Some(Autostart::Disable));
    }
    Ok(None)
}

fn activate(app: &adw::Application) {
    if let Some(window) = app.active_window() {
        window.present();
        return;
    }
    show_window(app);
}

fn show_window(app: &adw::Application) -> adw::ApplicationWindow {
    let view = adw::ToolbarView::new();
    view.set_extend_content_to_top_edge(true);
    view.add_top_bar(&adw::HeaderBar::new());
    view.set_content(Some(&noise_canvas()));

    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("Entropiks")
        .default_width(800)
        .default_height(500)
        .content(&view)
        .fullscreened(true)
        .build();

    // Follow fullscreen changes from both F11 and the compositor.
    let sync_fullscreen = move |window: &adw::ApplicationWindow| {
        let fullscreen = window.is_fullscreen();
        view.set_reveal_top_bars(!fullscreen);
        window.set_cursor_from_name(fullscreen.then_some("none"));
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
    window.present();
    window
}

fn noise_canvas() -> gtk::DrawingArea {
    let canvas = gtk::DrawingArea::new();
    let mut buffer: Option<cairo::ImageSurface> = None;
    let mut state = glib::monotonic_time() as u64 | 1;

    canvas.set_draw_func(move |_, cr, width, height| {
        if width <= 0 || height <= 0 {
            return;
        }

        let w = (width + GRAIN - 1) / GRAIN;
        let h = (height + GRAIN - 1) / GRAIN;
        if buffer
            .as_ref()
            .is_none_or(|s| s.width() != w || s.height() != h)
        {
            buffer = cairo::ImageSurface::create(cairo::Format::Rgb24, w, h).ok();
        }

        let Some(surface) = buffer.as_mut() else {
            return;
        };
        {
            let Ok(mut pixels) = surface.data() else {
                return;
            };
            fill_noise(&mut pixels, &mut state);
        }

        cr.scale(GRAIN as f64, GRAIN as f64);
        cr.set_operator(cairo::Operator::Source);
        cr.set_source_surface(surface, 0.0, 0.0).unwrap();
        cr.source().set_filter(cairo::Filter::Nearest);
        cr.paint().unwrap();
    });

    canvas.add_tick_callback(|area, _| {
        area.queue_draw();
        glib::ControlFlow::Continue
    });
    canvas
}

fn fill_noise(data: &mut [u8], state: &mut u64) {
    // xorshift64* produces eight brightness samples per step. Cairo RGB24
    // stores each pixel in four bytes and ignores the high byte.
    let mut next = || {
        *state ^= *state >> 12;
        *state ^= *state << 25;
        *state ^= *state >> 27;
        state.wrapping_mul(0x2545_f491_4f6c_dd1d).to_ne_bytes()
    };

    let (pixels, _) = data.as_chunks_mut::<4>();
    let (blocks, tail) = pixels.as_chunks_mut::<8>();
    for block in blocks {
        *block = next().map(|gray| [gray; 4]);
    }
    if !tail.is_empty() {
        for (pixel, gray) in tail.iter_mut().zip(next()) {
            *pixel = [gray; 4];
        }
    }
}

#[test]
fn native_background_is_opt_in_and_uses_milliseconds() {
    let options = glib::VariantDict::new(None);
    assert_eq!(prepare_options(&options, false).unwrap(), None);
    assert!(!options.contains("idle-ms"));

    options.insert("background", true);
    assert_eq!(prepare_options(&options, false).unwrap(), None);
    assert_eq!(options.lookup::<u64>("idle-ms").unwrap(), Some(300_000));

    options.insert("timeout", "60");
    prepare_options(&options, false).unwrap();
    assert_eq!(options.lookup::<u64>("idle-ms").unwrap(), Some(60_000));
}

#[test]
fn flatpak_launch_and_login_use_the_same_idle_delay() {
    let options = glib::VariantDict::default();
    assert_eq!(
        prepare_options(&options, true).unwrap(),
        Some(Autostart::Enable(60))
    );
    assert_eq!(options.lookup::<u64>("idle-ms").unwrap(), Some(60_000));
    options.insert("timeout", "90");
    assert_eq!(
        prepare_options(&options, true).unwrap(),
        Some(Autostart::Enable(90))
    );
    options.insert("background", true);
    assert_eq!(prepare_options(&options, true).unwrap(), None);
    assert_eq!(options.lookup::<u64>("idle-ms").unwrap(), Some(90_000));
}

#[test]
fn flatpak_actions_do_not_enable_the_listener() {
    for action in ["preview", "quit", "disable-autostart"] {
        let options = glib::VariantDict::default();
        options.insert(action, true);
        let request = prepare_options(&options, true).unwrap();
        assert_eq!(
            request,
            (action == "disable-autostart").then_some(Autostart::Disable)
        );
        assert_eq!(options.contains("quit"), action != "preview");
        assert!(!options.contains("idle-ms"));
    }
}

#[test]
fn invalid_options_do_not_start_or_stop_the_listener() {
    let options = glib::VariantDict::new(None);
    options.insert("timeout", "60");
    assert!(prepare_options(&options, false).is_err());

    options.insert("background", true);
    for invalid in ["0", "-1", "", "1.5", "4294967296"] {
        options.insert("timeout", invalid);
        assert!(prepare_options(&options, false).is_err());
    }
    options.insert("timeout", "60");
    options.insert("quit", true);
    assert!(prepare_options(&options, false).is_err());
    assert!(prepare_options(&options, true).is_err());
}

#[test]
fn application_id_is_valid() {
    assert!(gio::Application::id_is_valid(APP_ID));
}

#[test]
fn noise_fills_partial_blocks_and_changes_each_frame() {
    let mut state = 1;
    let mut frame = [[0, 1, 2, 3]; 11];
    fill_noise(frame.as_flattened_mut(), &mut state);
    assert!(frame.iter().all(|pixel| *pixel == [pixel[0]; 4]));

    let first = frame;
    fill_noise(frame.as_flattened_mut(), &mut state);
    assert_ne!(frame, first);
}

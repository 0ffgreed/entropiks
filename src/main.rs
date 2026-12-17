mod autostart;
mod cli;
mod screensaver;

use std::{cell::OnceCell, error::Error, ops::ControlFlow};

use adw::{gdk, gio, glib, gtk, gtk::cairo, prelude::*};
use cli::Launch;

const APP_ID: &str = "page.codeberg._0ffgreed.entropiks";
const GRAIN: i32 = 1;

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

    let app = adw::Application::builder().application_id(APP_ID).build();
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

    let action = match launch {
        Launch::Preview => None,
        Launch::Background(seconds) => Some(("background", Some(seconds.to_variant()))),
        Launch::Quit => Some(("quit", None)),
    };
    if let Some((name, parameter)) = action {
        app.register(gio::Cancellable::NONE)?;
        if matches!(launch, Launch::Background(_)) && app.dbus_connection().is_none() {
            return Err("Background mode requires a session D-Bus connection".into());
        }
        // GTK gets no CLI options. Dispatch the action instead of opening a
        // preview, but let GApplication flush and unregister remote instances.
        app.connect_handle_local_options(move |app, _| {
            app.activate_action(name, parameter.as_ref());
            ControlFlow::Break(glib::ExitCode::SUCCESS)
        });
    }
    Ok(app.run_with_args(&[env!("CARGO_PKG_NAME")]))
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
    window.present();
    window
}

fn transparent_cursor() -> gdk::Cursor {
    // GTK's named "none" cursor can leave the pointer visible in Flatpak.
    // Supply a transparent pixel instead of an empty cursor surface.
    let pixel = glib::Bytes::from_static(&[0; 4]);
    let texture = gdk::MemoryTexture::new(1, 1, gdk::MemoryFormat::R8g8b8a8, &pixel, 4);
    gdk::Cursor::from_texture(&texture, 0, 0, None)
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

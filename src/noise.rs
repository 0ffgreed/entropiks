use adw::{glib, gtk, gtk::cairo, prelude::*};

const GRAIN: i32 = 1;

pub fn canvas() -> gtk::DrawingArea {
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
fn noise_fills_partial_blocks_and_changes_each_frame() {
    let mut state = 1;
    let mut frame = [[0, 1, 2, 3]; 11];
    fill_noise(frame.as_flattened_mut(), &mut state);
    assert!(frame.iter().all(|pixel| *pixel == [pixel[0]; 4]));

    let first = frame;
    fill_noise(frame.as_flattened_mut(), &mut state);
    assert_ne!(frame, first);
}

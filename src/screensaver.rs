mod media;

use std::{cell::Cell, rc::Rc, time::Duration};

use adw::{gio, glib, prelude::*};

type Service = (&'static str, &'static str);
const MUTTER: Service = (
    "org.gnome.Mutter.IdleMonitor",
    "/org/gnome/Mutter/IdleMonitor/Core",
);
const SCREEN: Service = ("org.gnome.ScreenSaver", "/org/gnome/ScreenSaver");

pub fn start(
    app: &adw::Application,
    bus: &gio::DBusConnection,
    timeout_ms: u64,
) -> gio::ApplicationHoldGuard {
    // Autostart can race Mutter's registration on the session bus.
    let subscriptions = Rc::new(Cell::new(None));
    let watcher = gio::bus_watch_name_on_connection(
        bus,
        MUTTER.0,
        gio::BusNameWatcherFlags::NONE,
        glib::clone!(
            #[weak]
            app,
            #[strong]
            subscriptions,
            move |bus, _, owner| {
                subscriptions.set(Some(listen(&app, &bus, owner, timeout_ms)));
            }
        ),
        move |_, _| {
            subscriptions.take();
        },
    );
    let watcher = Cell::new(Some(watcher));
    app.connect_shutdown(move |_| {
        if let Some(watcher) = watcher.take() {
            gio::bus_unwatch_name(watcher);
        }
    });
    app.hold()
}

#[derive(Default)]
struct Screensaver {
    idle_watch: Cell<Option<u32>>,
    active_watch: Cell<Option<u32>>,
    window: glib::WeakRef<adw::ApplicationWindow>,
    pending: Cell<Option<glib::JoinHandle<()>>>,
    screen_active: Cell<bool>,
}

impl Screensaver {
    fn close_window(&self) {
        if let Some(window) = self.window.upgrade() {
            self.window.set(None);
            window.close();
        }
    }

    fn cancel_check(&self) {
        if let Some(task) = self.pending.take() {
            task.abort();
        }
    }

    fn dismiss(&self) {
        self.cancel_check();
        self.active_watch.set(None);
        self.close_window();
    }

    fn refresh(self: &Rc<Self>, app: adw::Application, bus: &gio::DBusConnection, timeout_ms: u64) {
        // A more recent playback change must win over outstanding D-Bus replies.
        self.cancel_check();
        if self.screen_active.get() {
            return;
        }
        let saver = Rc::downgrade(self);
        let bus = bus.clone();
        self.pending.set(Some(glib::spawn_future_local(async move {
            let idle = wait_for_idle(&bus, timeout_ms).await;
            let Some(saver) = saver.upgrade() else {
                return;
            };
            let result = match idle {
                Ok(true) => saver.show_if_idle(&app, &bus, timeout_ms).await,
                Ok(false) => return saver.close_window(),
                Err(error) => Err(error),
            };
            if let Err(error) = result {
                saver.close_window();
                eprintln!("Could not check screensaver state: {error}");
            }
        })));
    }

    async fn show_if_idle(
        &self,
        app: &adw::Application,
        bus: &gio::DBusConnection,
        timeout_ms: u64,
    ) -> Result<(), glib::Error> {
        // Keep the one-shot activity watch armed even while video hides the saver.
        if self.active_watch.get().is_none() {
            let active = call(bus, MUTTER, "AddUserActiveWatch", None).await?;
            self.active_watch.set(Some(active));
        }
        if media::video_playing(bus).await? {
            self.close_window();
            return Ok(());
        }
        if app.active_window().is_some() || optional(call(bus, SCREEN, "GetActive", None).await)? {
            return Ok(());
        }

        // Input may have arrived between WatchFired and arming the activity watch.
        let idle_ms: u64 = call(bus, MUTTER, "GetIdletime", None).await?;
        if idle_ms >= timeout_ms && app.active_window().is_none() {
            let window = super::build_window(app);
            window.fullscreen();
            window.present();
            self.window.set(Some(&window));
        }
        Ok(())
    }
}

impl Drop for Screensaver {
    fn drop(&mut self) {
        self.dismiss();
    }
}

async fn wait_for_idle(bus: &gio::DBusConnection, timeout_ms: u64) -> Result<bool, glib::Error> {
    let mode = media::idle_mode(bus).await?;
    if mode == media::IdleMode::Inhibited {
        return Ok(false);
    }
    loop {
        let idle_ms: u64 = call(bus, MUTTER, "GetIdletime", None).await?;
        if idle_ms >= timeout_ms {
            return Ok(true);
        }
        if mode == media::IdleMode::Normal {
            return Ok(false);
        }
        // OBS can suppress Mutter's idle notifications, but not the idle counter.
        // Sleep until the earliest possible deadline, accounting for new input.
        let remaining = (timeout_ms - idle_ms).min(u64::from(u32::MAX));
        glib::timeout_future(Duration::from_millis(remaining)).await;
    }
}

fn listen(
    app: &adw::Application,
    bus: &gio::DBusConnection,
    owner: &str,
    timeout_ms: u64,
) -> Vec<gio::SignalSubscription> {
    let saver = Rc::new(Screensaver::default());
    let watches = bus.subscribe_to_signal(
        Some(owner),
        Some(MUTTER.0),
        Some("WatchFired"),
        Some(MUTTER.1),
        None,
        gio::DBusSignalFlags::NONE,
        glib::clone!(
            #[weak]
            app,
            #[strong]
            saver,
            move |signal| {
                let Some((id,)) = signal.parameters.get::<(u32,)>() else {
                    return;
                };
                if saver.active_watch.get() == Some(id) {
                    saver.dismiss();
                } else if saver.idle_watch.get() != Some(id) {
                    return;
                }
                saver.refresh(app, signal.connection, timeout_ms);
            }
        ),
    );
    let screen = bus.subscribe_to_signal(
        Some(SCREEN.0),
        Some(SCREEN.0),
        Some("ActiveChanged"),
        Some(SCREEN.1),
        None,
        gio::DBusSignalFlags::NONE,
        glib::clone!(
            #[weak]
            app,
            #[strong]
            saver,
            move |signal| {
                if let Some((active,)) = signal.parameters.get::<(bool,)>() {
                    saver.screen_active.set(active);
                    if active {
                        saver.dismiss();
                    } else {
                        saver.refresh(app, signal.connection, timeout_ms);
                    }
                }
            }
        ),
    );

    let mut subscriptions = vec![watches, screen];
    subscriptions.extend(media::watch(
        bus,
        glib::clone!(
            #[weak]
            app,
            #[strong]
            saver,
            move |bus, change| {
                if matches!(change, media::Change::Inhibitors) || saver.active_watch.get().is_some()
                {
                    saver.refresh(app, bus, timeout_ms);
                }
            }
        ),
    ));

    saver.refresh(app.clone(), bus, timeout_ms);
    let bus = bus.clone();
    glib::spawn_future_local(async move {
        let interval = (timeout_ms,).to_variant();
        match call(&bus, MUTTER, "AddIdleWatch", Some(interval)).await {
            Ok(id) => saver.idle_watch.set(Some(id)),
            Err(error) => eprintln!("Could not watch for inactivity: {error}"),
        }
    });
    subscriptions
}

fn optional<T: Default>(result: Result<T, glib::Error>) -> Result<T, glib::Error> {
    match result {
        Err(error)
            if error.matches(gio::DBusError::NameHasNoOwner)
                || error.matches(gio::DBusError::ServiceUnknown) =>
        {
            Ok(T::default())
        }
        result => result,
    }
}

async fn call<T: FromVariant + StaticVariantType>(
    bus: &gio::DBusConnection,
    (name, path): Service,
    method: &str,
    args: Option<glib::Variant>,
) -> Result<T, glib::Error> {
    call_on(bus, name, path, name, method, args).await
}

async fn call_on<T: FromVariant + StaticVariantType>(
    bus: &gio::DBusConnection,
    name: &str,
    path: &str,
    interface: &str,
    method: &str,
    args: Option<glib::Variant>,
) -> Result<T, glib::Error> {
    let reply = bus
        .call_future(
            Some(name),
            path,
            interface,
            method,
            args.as_ref(),
            Some(&<(T,)>::static_variant_type()),
            gio::DBusCallFlags::NO_AUTO_START,
            2000,
        )
        .await?;
    Ok(reply.child_get(0))
}

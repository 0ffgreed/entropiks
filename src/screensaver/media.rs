use adw::{gio, glib, prelude::*};

use super::{Service, call, call_on, optional};

const SESSION: Service = ("org.gnome.SessionManager", "/org/gnome/SessionManager");
const INHIBITOR: &str = "org.gnome.SessionManager.Inhibitor";
const INHIBIT_IDLE: u32 = 8;
const DBUS: Service = ("org.freedesktop.DBus", "/org/freedesktop/DBus");
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";
const MPRIS_PATH: &str = "/org/mpris/MediaPlayer2";
const PLAYER: &str = "org.mpris.MediaPlayer2.Player";

#[derive(PartialEq)]
pub(super) enum IdleMode {
    Normal,
    Capture,
    Inhibited,
}

pub(super) async fn idle_mode(bus: &gio::DBusConnection) -> Result<IdleMode, glib::Error> {
    // Browsers often expose only a web page in MPRIS. They request idle inhibition
    // for video, but normally only inhibit suspend for audio.
    let paths: Vec<glib::variant::ObjectPath> =
        optional(call(bus, SESSION, "GetInhibitors", None).await)?;
    let mut mode = IdleMode::Normal;
    for path in paths {
        let flags: u32 = call_on(bus, SESSION.0, &path, INHIBITOR, "GetFlags", None).await?;
        if flags & INHIBIT_IDLE == 0 {
            continue;
        }
        let app: String = call_on(bus, SESSION.0, &path, INHIBITOR, "GetAppId", None).await?;
        // OBS requests both idle and suspend inhibition during capture, not playback.
        if !is_obs(&app) {
            return Ok(IdleMode::Inhibited);
        }
        mode = IdleMode::Capture;
    }
    Ok(mode)
}

pub(super) async fn video_playing(bus: &gio::DBusConnection) -> Result<bool, glib::Error> {
    // Some players publish a video through MPRIS without inhibiting GNOME idle.
    let names: Vec<String> = call(bus, DBUS, "ListNames", None).await?;
    for name in names
        .iter()
        .filter(|n| n.starts_with("org.mpris.MediaPlayer2."))
    {
        let properties = call_on(
            bus,
            name,
            MPRIS_PATH,
            PROPERTIES,
            "GetAll",
            Some((PLAYER,).to_variant()),
        )
        .await;
        if properties.as_ref().is_ok_and(playing_video) {
            return Ok(true);
        }
    }
    Ok(false)
}

fn is_obs(app: &str) -> bool {
    matches!(
        app.trim_end_matches(".desktop"),
        "com.obsproject.Studio" | "obs-studio" | "obs"
    )
}

fn playing_video(properties: &glib::VariantDict) -> bool {
    if properties
        .lookup::<String>("PlaybackStatus")
        .ok()
        .flatten()
        .as_deref()
        != Some("Playing")
    {
        return false;
    }
    let Ok(Some(metadata)) = properties.lookup::<glib::VariantDict>("Metadata") else {
        return false;
    };
    for key in ["xesam:contentType", "xesam:mimeType"] {
        if let Ok(Some(mime)) = metadata.lookup::<String>(key) {
            if mime.starts_with("video/") {
                return true;
            }
            if mime.starts_with("audio/") {
                return false;
            }
        }
    }
    let Ok(Some(url)) = metadata.lookup::<String>("xesam:url") else {
        return false;
    };
    // Guess from the path only, without opening the file or requesting the URL.
    let path = url.split(['?', '#']).next().unwrap_or_default();
    gio::content_type_guess(Some(path), None)
        .0
        .starts_with("video/")
}

pub(super) enum Change {
    Inhibitors,
    Playback,
}

pub(super) fn watch(
    bus: &gio::DBusConnection,
    changed: impl Fn(&gio::DBusConnection, Change) + Clone + 'static,
) -> [gio::SignalSubscription; 3] {
    let inhibitors_changed = changed.clone();
    let player_changed = changed.clone();
    [
        bus.subscribe_to_signal(
            Some(SESSION.0),
            Some(SESSION.0),
            None,
            Some(SESSION.1),
            None,
            gio::DBusSignalFlags::NONE,
            move |signal| {
                if matches!(signal.signal_name, "InhibitorAdded" | "InhibitorRemoved") {
                    inhibitors_changed(signal.connection, Change::Inhibitors);
                }
            },
        ),
        bus.subscribe_to_signal(
            None,
            Some(PROPERTIES),
            Some("PropertiesChanged"),
            Some(MPRIS_PATH),
            Some(PLAYER),
            gio::DBusSignalFlags::NONE,
            move |signal| {
                let Some((_, updated, removed)) =
                    signal
                        .parameters
                        .get::<(String, glib::VariantDict, Vec<String>)>()
                else {
                    return;
                };
                if ["PlaybackStatus", "Metadata"]
                    .iter()
                    .any(|key| updated.contains(key) || removed.iter().any(|name| name == key))
                {
                    player_changed(signal.connection, Change::Playback);
                }
            },
        ),
        bus.subscribe_to_signal(
            Some(DBUS.0),
            Some(DBUS.0),
            Some("NameOwnerChanged"),
            Some(DBUS.1),
            Some("org.mpris.MediaPlayer2"),
            gio::DBusSignalFlags::MATCH_ARG0_NAMESPACE,
            move |signal| changed(signal.connection, Change::Playback),
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn player(status: &str, url: &str, mime: Option<&str>) -> glib::VariantDict {
        let metadata = glib::VariantDict::default();
        metadata.insert("xesam:url", url);
        if let Some(mime) = mime {
            metadata.insert("xesam:contentType", mime);
        }
        let player = glib::VariantDict::default();
        player.insert("PlaybackStatus", status);
        player.insert("Metadata", metadata);
        player
    }

    #[test]
    fn obs_capture_is_not_a_browser_video_request() {
        assert!(is_obs("com.obsproject.Studio"));
        assert!(is_obs("obs-studio.desktop"));
        assert!(!is_obs("librewolf"));
    }

    #[test]
    fn only_playing_video_blocks() {
        let video = "file:///video.mkv";
        assert!(playing_video(&player("Playing", video, None)));
        assert!(!playing_video(&player("Paused", video, None)));
        assert!(!playing_video(&player("Stopped", video, None)));
        assert!(!playing_video(&player(
            "Playing",
            "file:///music.mp3",
            None
        )));
        assert!(!playing_video(&player(
            "Playing",
            "https://example.org/watch?v=clip.mp4",
            None
        )));
    }

    #[test]
    fn explicit_media_type_takes_precedence_over_extension() {
        assert!(playing_video(&player(
            "Playing",
            "https://example.org/live",
            Some("video/webm")
        )));
        assert!(!playing_video(&player(
            "Playing",
            "file:///music.mp4",
            Some("audio/mp4")
        )));
    }
}

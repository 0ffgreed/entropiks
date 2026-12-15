use std::{error::Error, time::Duration};

use adw::{gio, glib, prelude::*};
use futures_util::StreamExt;

const PORTAL: &str = "org.freedesktop.portal.Desktop";
const DESKTOP: &str = "/org/freedesktop/portal/desktop";

#[derive(Debug, PartialEq)]
pub enum Autostart {
    Enable(u32),
    Disable,
}

impl Autostart {
    fn options(&self) -> glib::VariantDict {
        let options = glib::VariantDict::default();
        options.insert("handle_token", format!("entropiks_{}", glib::random_int()));
        options.insert("autostart", matches!(self, Self::Enable(_)));
        if let Self::Enable(seconds) = self {
            options.insert("reason", "Show the screensaver when you are inactive.");
            // At login, start the listener directly without requesting permission again.
            let command = [
                "entropiks",
                "--background",
                "--timeout",
                &seconds.to_string(),
            ];
            options.insert("commandline", command.to_variant());
        }
        options
    }

    pub async fn apply(self) -> Result<(), Box<dyn Error>> {
        let bus = gio::bus_get_future(gio::BusType::Session).await?;
        // The portal may send Response before the method reply reaches us. Queue
        // signals first, then match the exact request path returned by the portal.
        let mut responses = bus.receive_signal(
            Some(PORTAL),
            Some("org.freedesktop.portal.Request"),
            Some("Response"),
            None,
            None,
            gio::DBusSignalFlags::NONE,
            |signal| (signal.object_path.to_owned(), signal.parameters.clone()),
        );
        let reply = bus
            .call_future(
                Some(PORTAL),
                DESKTOP,
                "org.freedesktop.portal.Background",
                "RequestBackground",
                Some(&("", self.options()).to_variant()),
                Some(&<(glib::variant::ObjectPath,)>::static_variant_type()),
                gio::DBusCallFlags::NONE,
                -1,
            )
            .await?;
        let handle = reply.child_get::<glib::variant::ObjectPath>(0);
        glib::future_with_timeout(Duration::from_secs(120), async {
            while let Some((path, response)) = responses.next().await {
                if path == handle.as_str() {
                    return self.check_response(&response);
                }
            }
            Err("Background portal disconnected".into())
        })
        .await?
    }

    fn check_response(&self, response: &glib::Variant) -> Result<(), Box<dyn Error>> {
        let (status, results) = response.try_get::<(u32, glib::VariantDict)>()?;
        if status != 0 {
            return Err("Background request cancelled or denied".into());
        }
        let autostart = results.lookup::<bool>("autostart")?;
        match self {
            Self::Enable(_) => {
                if results.lookup::<bool>("background")? != Some(true) {
                    return Err("Background permission denied".into());
                }
                if autostart != Some(true) {
                    eprintln!("Login startup was not granted; running for this session only");
                }
            }
            Self::Disable if autostart != Some(false) => {
                return Err("Could not disable login startup".into());
            }
            Self::Disable => {}
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn login_command_uses_the_existing_listener() {
        let options = Autostart::Enable(60).options();
        assert_eq!(options.lookup::<bool>("autostart").unwrap(), Some(true));
        assert_eq!(
            options
                .lookup::<Vec<String>>("commandline")
                .unwrap()
                .unwrap(),
            ["entropiks", "--background", "--timeout", "60"]
        );
        let options = Autostart::Disable.options();
        assert_eq!(options.lookup::<bool>("autostart").unwrap(), Some(false));
        assert!(!options.contains("commandline"));
    }

    #[test]
    fn background_permission_and_login_startup_are_separate() {
        let response = |status: u32, background: bool, autostart: bool| {
            let results = glib::VariantDict::default();
            results.insert("background", background);
            results.insert("autostart", autostart);
            (status, results).to_variant()
        };
        let enable = Autostart::Enable(60);
        assert!(enable.check_response(&response(0, true, true)).is_ok());
        assert!(enable.check_response(&response(0, true, false)).is_ok());
        assert!(enable.check_response(&response(0, false, false)).is_err());
        assert!(enable.check_response(&response(1, true, true)).is_err());
        assert!(
            Autostart::Disable
                .check_response(&response(0, true, false))
                .is_ok()
        );
        assert!(
            Autostart::Disable
                .check_response(&response(0, true, true))
                .is_err()
        );
    }
}

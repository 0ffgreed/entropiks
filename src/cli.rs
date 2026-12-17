use std::{ffi::OsString, num::NonZeroU32};

use clap::{Args, Parser};

use crate::{APP_ID, autostart::Autostart};

#[derive(Args)]
struct Session {
    /// Show the screensaver when the GNOME session is idle
    #[arg(long)]
    background: bool,

    /// Quit Entropiks, including the background listener
    #[arg(long, exclusive = true)]
    quit: bool,
}

/// Open a fullscreen preview of the Entropiks screensaver.
#[derive(Parser)]
#[command(version)]
struct Native {
    #[command(flatten)]
    session: Session,

    /// Idle delay for --background in seconds
    #[arg(
        long,
        value_name = "SECONDS",
        requires = "background",
        default_value = "300"
    )]
    timeout: NonZeroU32,
}

/// Start the Entropiks screensaver now and at login.
#[derive(Parser)]
#[command(version)]
struct Flatpak {
    #[command(flatten)]
    session: Session,

    /// Idle delay in seconds (300 with --background)
    #[arg(
        long,
        value_name = "SECONDS",
        default_value = "60",
        default_value_if("background", "true", "300")
    )]
    timeout: NonZeroU32,

    /// Show the fullscreen window without changing login startup
    #[arg(long, exclusive = true)]
    preview: bool,

    /// Disable startup at login and quit Entropiks
    #[arg(long, exclusive = true)]
    disable_autostart: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Launch {
    Preview,
    Background(u32),
    Quit,
}

pub fn parse() -> (Launch, Option<Autostart>) {
    let flatpak = std::env::var("FLATPAK_ID").as_deref() == Ok(APP_ID);
    parse_from(std::env::args_os(), flatpak).unwrap_or_else(|error| error.exit())
}

fn parse_from(
    args: impl IntoIterator<Item = impl Into<OsString> + Clone>,
    flatpak: bool,
) -> Result<(Launch, Option<Autostart>), clap::Error> {
    let (session, timeout) = if flatpak {
        let args = Flatpak::try_parse_from(args)?;
        if args.preview {
            return Ok((Launch::Preview, None));
        }
        if args.disable_autostart {
            return Ok((Launch::Quit, Some(Autostart::Disable)));
        }
        (args.session, args.timeout)
    } else {
        let args = Native::try_parse_from(args)?;
        (args.session, args.timeout)
    };

    let seconds = timeout.get();
    Ok(if session.quit {
        (Launch::Quit, None)
    } else if session.background {
        (Launch::Background(seconds), None)
    } else if flatpak {
        (
            Launch::Background(seconds),
            Some(Autostart::Enable(seconds)),
        )
    } else {
        (Launch::Preview, None)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::error::ErrorKind;

    #[test]
    fn native_launch_previews_and_flatpak_launch_enables_login() {
        assert_eq!(
            parse_from(["entropiks"], false).unwrap(),
            (Launch::Preview, None)
        );
        for (args, seconds) in [
            (&["entropiks"][..], 60),
            (&["entropiks", "--timeout", "90"], 90),
        ] {
            assert_eq!(
                parse_from(args, true).unwrap(),
                (
                    Launch::Background(seconds),
                    Some(Autostart::Enable(seconds))
                )
            );
        }
    }

    #[test]
    fn explicit_background_and_quit_leave_login_unchanged() {
        for flatpak in [false, true] {
            assert_eq!(
                parse_from(["entropiks", "--background"], flatpak).unwrap(),
                (Launch::Background(300), None)
            );
            assert_eq!(
                parse_from(["entropiks", "--background", "--timeout=90"], flatpak).unwrap(),
                (Launch::Background(90), None)
            );
            assert_eq!(
                parse_from(["entropiks", "--quit"], flatpak).unwrap(),
                (Launch::Quit, None)
            );
        }
    }

    #[test]
    fn desktop_actions_are_flatpak_only() {
        for (flag, launch) in [
            ("--preview", (Launch::Preview, None)),
            (
                "--disable-autostart",
                (Launch::Quit, Some(Autostart::Disable)),
            ),
        ] {
            assert_eq!(parse_from(["entropiks", flag], true).unwrap(), launch);
            assert_eq!(
                parse_from(["entropiks", flag], false).unwrap_err().kind(),
                ErrorKind::UnknownArgument
            );
        }
    }

    #[test]
    fn timeout_requires_a_listener_and_positive_seconds() {
        assert_eq!(
            parse_from(["entropiks", "--timeout", "60"], false)
                .unwrap_err()
                .kind(),
            ErrorKind::MissingRequiredArgument
        );
        for invalid in ["0", "-1", "", "1.5", "4294967296"] {
            assert!(
                parse_from(["entropiks", "--background", "--timeout", invalid], false).is_err()
            );
            assert!(parse_from(["entropiks", "--timeout", invalid], true).is_err());
        }
    }

    #[test]
    fn launch_modes_are_exclusive() {
        for flag in ["--quit", "--preview", "--disable-autostart"] {
            for other in ["--background", "--timeout=60", "--quit", "--preview"] {
                assert_eq!(
                    parse_from(["entropiks", flag, other], true)
                        .unwrap_err()
                        .kind(),
                    ErrorKind::ArgumentConflict
                );
            }
        }
    }
}

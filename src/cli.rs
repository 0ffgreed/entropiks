use std::{ffi::OsString, num::NonZeroU32};

use clap::{Args, Parser};

use crate::{APP_ID, autostart::Autostart};

#[derive(Args)]
struct Session {
    /// Listen for inactivity this session only (default: 300 seconds)
    #[arg(long)]
    background: bool,

    /// Quit Entropiks, including the background listener
    #[arg(long, exclusive = true)]
    quit: bool,
}

/// Open a windowed preview of the Entropiks screensaver.
#[derive(Parser)]
#[command(version)]
struct Native {
    #[command(flatten)]
    session: Session,

    /// Idle delay for --background in seconds
    #[arg(long, value_name = "SECONDS", requires = "background")]
    timeout: Option<NonZeroU32>,
}

/// Open a windowed preview of the Entropiks screensaver.
#[derive(Parser)]
#[command(version)]
struct Flatpak {
    #[command(flatten)]
    session: Session,

    /// Start listening in the background now and at login (default: 60 seconds)
    #[arg(long, conflicts_with = "background")]
    enable_autostart: bool,

    /// Idle delay in seconds; implies --enable-autostart unless used with --background
    #[arg(long, value_name = "SECONDS")]
    timeout: Option<NonZeroU32>,

    /// Open the windowed preview (default)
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
        if args.disable_autostart {
            return Ok((Launch::Quit, Some(Autostart::Disable)));
        }
        // Keep supporting --timeout alone as a request to configure login startup.
        if !args.session.background && (args.enable_autostart || args.timeout.is_some()) {
            let seconds = args.timeout.map_or(60, NonZeroU32::get);
            return Ok((
                Launch::Background(seconds),
                Some(Autostart::Enable(seconds)),
            ));
        }
        (args.session, args.timeout)
    } else {
        let args = Native::try_parse_from(args)?;
        (args.session, args.timeout)
    };

    Ok(if session.quit {
        (Launch::Quit, None)
    } else if session.background {
        let seconds = timeout.map_or(300, NonZeroU32::get);
        (Launch::Background(seconds), None)
    } else {
        (Launch::Preview, None)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::error::ErrorKind;

    #[test]
    fn no_arguments_preview_without_changing_login_startup() {
        for flatpak in [false, true] {
            assert_eq!(
                parse_from(["entropiks"], flatpak).unwrap(),
                (Launch::Preview, None)
            );
        }
    }

    #[test]
    fn flatpak_autostart_starts_the_listener_now_and_at_login() {
        for (args, seconds) in [
            (&["entropiks", "--enable-autostart"][..], 60),
            (&["entropiks", "--enable-autostart", "--timeout", "90"], 90),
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
    fn preview_and_autostart_flags_are_flatpak_only() {
        assert_eq!(
            parse_from(["entropiks", "--preview"], true).unwrap(),
            (Launch::Preview, None)
        );
        assert_eq!(
            parse_from(["entropiks", "--disable-autostart"], true).unwrap(),
            (Launch::Quit, Some(Autostart::Disable))
        );
        for flag in ["--preview", "--enable-autostart", "--disable-autostart"] {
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
            for other in [
                "--background",
                "--timeout=60",
                "--quit",
                "--preview",
                "--enable-autostart",
            ] {
                assert_eq!(
                    parse_from(["entropiks", flag, other], true)
                        .unwrap_err()
                        .kind(),
                    ErrorKind::ArgumentConflict
                );
            }
        }
        assert_eq!(
            parse_from(["entropiks", "--enable-autostart", "--background"], true)
                .unwrap_err()
                .kind(),
            ErrorKind::ArgumentConflict
        );
    }
}

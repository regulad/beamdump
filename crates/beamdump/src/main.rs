//! beamdump: a playback device for Windows that plays nowhere.
//!
//! Windows gets a speaker, `Speakers (beamdump)`, in stereo at 48 kHz, and
//! what a program plays to it goes nowhere: the program runs as it would with
//! sound, and nobody hears it. It's a USB Audio Class 2 device that
//! usbip-audio (network-audio/usbip-audio, MIT) emulates and serves over
//! USB/IP on the loopback, attached through usbip-win2's client, so that
//! Windows' own USB audio driver binds it, as Koala (regulad/Koala) gives
//! Windows an iPhone's microphones.
//!
//! - **IDs:** pid.codes' 1209:4244 (`BD`), requested. The serial is fixed:
//!   Windows sees the same device each time, keeps its name and settings, and
//!   a program that chose it finds it again.
//! - **One at a time,** in any session: a second would attach the same
//!   device again ([`console::only_one`]).
//! - **As a service:** the package installs beamdump as the `beamdump`
//!   service, which starts with Windows and keeps the speaker attached until
//!   Windows stops it ([`service`]), logging to the Event Log. Run from a
//!   console, it attaches the speaker until Ctrl+C ([`console`]).
//! - **Windows' defaults:** Windows makes the speaker its default playback
//!   device as it appears, so beamdump puts back the defaults it found
//!   ([`defaults`]), as Parker decided once beamdump became a service.
//! - **Stopping:** it detaches the device first: only the port it attached,
//!   as usbip-audio asks of everything sharing usbip-win2's driver.
//! - **Diagnostics:** releases send errors and crash reports to Sentry, with
//!   nothing identifying ([`diagnostics`]).

mod console;
mod defaults;
mod diagnostics;
mod service;
mod speaker;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{CommandFactory, FromArgMatches, Parser, Subcommand};

/// A playback device for Windows that plays nowhere: `Speakers (beamdump)`,
/// until Ctrl+C.
#[derive(Parser)]
struct Args {
    /// Also stop when this file exists.
    #[arg(long, value_name = "PATH")]
    stop_file: Option<PathBuf>,
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Runs as the beamdump service, as Windows' service manager starts it.
    #[command(hide = true)]
    Service,
    /// Has the service manager start the beamdump service again after it
    /// fails. The package runs it, as SYSTEM, once the service is installed.
    #[command(hide = true)]
    Setup,
}

/// beamdump's version, as its releases are named and tagged: a date,
/// `2026.12.11`, or a later release of the same day, `2026.12.11_1`, which
/// Cargo can't spell, so Cargo.toml has `2026.12.11+1`, as Koala's.
pub fn version() -> String {
    diagnostics::BUILD.version()
}

fn main() -> ExitCode {
    let matches = Args::command().version(version()).get_matches();
    let args = Args::from_arg_matches(&matches).unwrap_or_else(|e| e.exit());
    // Diagnostics last until the process ends, the service's run included:
    // dropping them sends what's left.
    let (result, _diagnostics) = match args.command {
        Some(Command::Service) => {
            service::log_to_event_log();
            let diagnostics = diagnostics::start("beamdump-service");
            (service::dispatch(), diagnostics)
        }
        Some(Command::Setup) => {
            console::log_to_console();
            let diagnostics = diagnostics::start("beamdump-setup");
            (service::setup(), diagnostics)
        }
        None => {
            console::log_to_console();
            let diagnostics = diagnostics::start("beamdump");
            (console::run(args.stop_file.as_deref()), diagnostics)
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            log::error!("{e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_arguments_are_well_formed() {
        Args::command().version(version()).debug_assert();
    }

    /// A later release of the day, `+1` in Cargo.toml, is `_1`, as it's
    /// tagged; the workspace's own version is a date.
    #[test]
    fn the_version_is_a_date() {
        let own = version();
        let parts: Vec<&str> = own.split(['.', '_']).collect();
        assert!(parts.len() == 3 || parts.len() == 4, "{own}");
        assert!(parts.iter().all(|p| p.parse::<u32>().is_ok()), "{own}");
        assert!(!own.contains('+'), "{own}");
    }
}

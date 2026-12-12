//! Diagnostics: crash reports, errors, and how long beamdump runs, sent to
//! Sentry with nothing that identifies the user or this computer
//! (`PRIVACY.md`), through sentry-util (regulad/sentry-util-rs), as Warlock
//! and Koala send theirs.
//!
//! - **Only in releases:** a tagged build has the DSN built in, as does one
//!   built with `BEAMDUMP_DIAGNOSTICS=1`, for a trial. Any other, from
//!   source or a `testing` run, sends nothing.
//! - **Off** when `DO_NOT_TRACK` is set (to anything but empty, `0` or
//!   `false`) in beamdump's own environment: the service sees only the
//!   system's variables.
//! - **Sent:** panics; errors, with the warnings and what beamdump did before
//!   them as breadcrumbs (`log`, through `sentry_util::logger`); a session
//!   per run, for release health; and this computer's Windows version,
//!   processor, memory and architecture.
//! - **Never sent:** names (the user's, this computer's, audio devices'),
//!   user or device IDs, network addresses. A device's name can hold its
//!   owner's (`Headphones (Somebody's AirPods)`), and nothing can redact
//!   it, so what names a device is logged with `sentry_util::LOCAL`: the
//!   console and the Event Log have it, and Sentry doesn't.

use sentry_util::sentry::SessionMode;
use sentry_util::{BuildInfo, Diagnostics, Status};

/// This build of beamdump: its version, and the commit and tag `build.rs`
/// found.
pub const BUILD: BuildInfo = sentry_util::build_info!("beamdump");

/// beamdump's Sentry project, `regulad/beamdump`, made by homelab's
/// `tofu/sentry`.
const PROJECT: &str = "https://3a11117fdf2116e75ca90eb959e13dc6@o4506961510596608.ingest.us.sentry.io/4512585043148800";

/// Starts diagnostics for `program` (`beamdump`, `beamdump-service`,
/// `beamdump-setup`), with a session for the run, and says why if a release
/// sends none. Logging is set up first, so that this is logged.
pub fn start(program: &'static str) -> Diagnostics {
    let diagnostics = sentry_util::start(&BUILD, program, PROJECT, |options| {
        options.auto_session_tracking = true;
        options.session_mode = SessionMode::Application;
    });
    match diagnostics.status() {
        Status::On | Status::NotARelease => {}
        Status::DoNotTrack => log::info!("DO_NOT_TRACK is set, so no diagnostics are sent"),
        Status::BadDsn => log::error!("beamdump's Sentry DSN doesn't parse, so no diagnostics are sent"),
    }
    diagnostics
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_release_or_a_trial_has_the_dsn() {
        assert_eq!(BUILD.dsn(PROJECT).is_empty(), !BUILD.tagged && !BUILD.trial);
        assert!(PROJECT.parse::<sentry_util::sentry::types::Dsn>().is_ok());
        assert_eq!(BUILD.version(), crate::version());
    }

    /// What a run would send: what beamdump logs, an error among it, but not
    /// what names a device.
    #[test]
    fn nothing_identifying_leaves() {
        let options = sentry_util::options(&BUILD, "beamdump-test", None);
        let text = sentry_util::test::captured(options, || {
            sentry_util::set_context("system", &sentry_util::system());
            let logger = sentry_util::logger(sentry_util::sentry::integrations::log::NoopLogger);
            let record = |level, target, message: std::fmt::Arguments| {
                log::Log::log(&logger, &log::Record::builder().level(level).target(target).args(message).build());
            };
            record(log::Level::Info, "beamdump", format_args!("attached to usbip-win2's port 1: Speakers (beamdump)"));
            record(
                log::Level::Info,
                sentry_util::LOCAL,
                format_args!(
                    "put Windows' default playback devices back: Headphones (Somebody's AirPods) as the default device"
                ),
            );
            record(log::Level::Error, "beamdump", format_args!("the speaker's endpoint didn't appear within 30 s"));
        });
        sentry_util::test::assert_nothing_identifying(&text, "beamdump-test");
        assert!(text.contains("speakers (beamdump)") && text.contains("didn't appear"), "{text}");
        assert!(!text.contains("airpods"), "a device's name: {text}");
    }
}

//! The speaker: the device, its USB/IP server on the loopback, attaching it
//! through usbip-win2's client, putting Windows' defaults back, and
//! detaching it.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use usbip_audio::uac2::{Uac2Config, Uac2Device, Uac2Streams};
use usbip_audio::{MonotonicClock, Server, usbip_exe};

use crate::defaults;

/// pid.codes' VID, and the PID asked for there.
const VENDOR: u16 = 0x1209;
const PRODUCT: u16 = 0x4244;
/// The device's product string, which Windows names its speaker after.
pub const NAME: &str = "beamdump";
const RATE: u32 = 48_000;
const CHANNELS: u16 = 2;
/// The one device the server serves.
const BUSID: &str = "1-1";
/// How often a wait looks again.
pub const POLL: Duration = Duration::from_millis(100);
/// Between attempts to attach, when there's more than one.
const RETRY: Duration = Duration::from_secs(5);

/// Attaches the speaker, puts Windows' default playback devices back, and
/// waits for `stopping()`, then detaches it and says what it took.
/// `attach_for` is how long to keep trying to attach: none, from a
/// console, which reports a failure at once; as the service, long enough
/// for usbip-win2 to be ready as Windows starts.
pub fn run(stopping: &dyn Fn() -> bool, attach_for: Duration) -> Result<(), String> {
    let usbip = usbip_exe::find().ok_or("usbip-win2 isn't installed: its usbip.exe wasn't found (README)")?;
    let dump = Arc::new(Dump::default());
    let device = Uac2Device::new(config(), dump.clone())?;
    let server = Server::start(0, Arc::new(MonotonicClock::new())).map_err(|e| format!("USB/IP server: {e}"))?;
    server.add(BUSID, Arc::new(device));
    // Before the speaker exists, so that it can't be among them.
    let before = defaults::read().map_err(|e| log::warn!("couldn't read the default playback devices: {e}")).ok();
    let deadline = Instant::now() + attach_for;
    let port = loop {
        match usbip_exe::attach(&usbip, server.port(), BUSID) {
            Ok(port) => break port,
            Err(e) if Instant::now() < deadline && !stopping() => {
                log::warn!("{e}; trying again in {} s", RETRY.as_secs());
                let wait = Instant::now() + RETRY;
                while Instant::now() < wait && !stopping() {
                    std::thread::sleep(POLL);
                }
            }
            Err(e) => return Err(e),
        }
    };
    log::info!("attached to usbip-win2's port {port}: Speakers ({NAME})");
    if let Some(before) = &before {
        match defaults::put_back(before, stopping) {
            Ok(put) if put.is_empty() => log::info!("Windows' default playback devices stayed as they were"),
            // Devices' names, which diagnostics mustn't have (`diagnostics`).
            Ok(put) => {
                log::info!(target: sentry_util::LOCAL, "put Windows' default playback devices back: {}", put.join("; "))
            }
            Err(e) => log::warn!("couldn't put Windows' default playback devices back: {e}"),
        }
    }
    while !stopping() {
        std::thread::sleep(POLL);
    }
    let detached = usbip_exe::detach(&usbip, port);
    drop(server);
    log::info!("{}", dump.summary());
    detached
}

fn config() -> Uac2Config {
    Uac2Config {
        vendor_id: VENDOR,
        product_id: PRODUCT,
        bcd_device: 0x0100,
        manufacturer: NAME.into(),
        product: NAME.into(),
        serial: "1".into(),
        sample_rate: RATE,
        playback_channels: CHANNELS,
        capture_channels: 0,
        playback_name: None,
        capture_name: None,
        capture_connector: false,
    }
}

/// What Windows plays: counted, and dropped.
#[derive(Default)]
struct Dump {
    frames: AtomicU64,
    /// The loudest sample's magnitude, of a full scale of 2^31.
    peak: AtomicU32,
}

impl Uac2Streams for Dump {
    fn playback(&self, _frame: u64, samples: &[i32]) {
        self.frames.fetch_add((samples.len() / usize::from(CHANNELS)) as u64, Ordering::Relaxed);
        let peak = samples.iter().map(|s| s.unsigned_abs()).max().unwrap_or(0);
        self.peak.fetch_max(peak, Ordering::Relaxed);
    }

    /// The device has no capture stream, so Windows never asks.
    fn capture(&self, _frame: u64, samples: &mut [i32]) {
        samples.fill(0);
    }
}

impl Dump {
    /// How much Windows played, and how loud, which says whether a program
    /// played to the device at all.
    fn summary(&self) -> String {
        let seconds = self.frames.load(Ordering::Relaxed) as f64 / f64::from(RATE);
        match self.peak.load(Ordering::Relaxed) {
            0 => format!("took {seconds:.1} s of audio, all of it silence"),
            peak => {
                let dbfs = 20.0 * (f64::from(peak) / f64::from(1u32 << 31)).log10();
                format!("took {seconds:.1} s of audio, peaking at {dbfs:.1} dBFS")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_device_fits_a_high_speed_endpoint() {
        config().validate().unwrap();
    }

    #[test]
    fn silence_is_reported_as_silence() {
        let dump = Dump::default();
        dump.playback(0, &[0; 2 * 48_000]);
        assert_eq!(dump.summary(), "took 1.0 s of audio, all of it silence");
    }

    #[test]
    fn the_loudest_sample_is_reported_in_dbfs() {
        let dump = Dump::default();
        // Half of full scale, negative, among quieter samples: -6.0 dBFS.
        dump.playback(0, &[1 << 20, -(1 << 30), 0, 1 << 24]);
        assert_eq!(dump.summary(), "took 0.0 s of audio, peaking at -6.0 dBFS");
    }
}

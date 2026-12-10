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
//! - **One at a time:** a second would attach the same device again.
//! - **Stopping:** Ctrl+C, Ctrl+Break, closing its console, or the file
//!   `--stop-file` names appearing, as usbip-audio's `uac2_probe` stops. It
//!   detaches the device first: only the port it attached, as usbip-audio
//!   asks of everything sharing usbip-win2's driver.

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::time::Duration;

use clap::Parser;
use usbip_audio::uac2::{Uac2Config, Uac2Device, Uac2Streams};
use usbip_audio::{MonotonicClock, Server, usbip_exe};

/// pid.codes' VID, and the PID asked for there.
const VENDOR: u16 = 0x1209;
const PRODUCT: u16 = 0x4244;
/// The device's product string, which Windows names its speaker after.
const NAME: &str = "beamdump";
const RATE: u32 = 48_000;
const CHANNELS: u16 = 2;
/// The one device the server serves.
const BUSID: &str = "1-1";

/// A playback device for Windows that plays nowhere: `Speakers (beamdump)`,
/// until Ctrl+C.
#[derive(Parser)]
#[command(version)]
struct Args {
    /// Also stop when this file exists.
    #[arg(long, value_name = "PATH")]
    stop_file: Option<PathBuf>,
}

fn main() -> ExitCode {
    let args = Args::parse();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("beamdump: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: &Args) -> Result<(), String> {
    console::only_one()?;
    console::catch_stops()?;
    let usbip = usbip_exe::find().ok_or("usbip-win2 isn't installed: its usbip.exe wasn't found (README)")?;
    let dump = Arc::new(Dump::default());
    let device = Uac2Device::new(config(), dump.clone())?;
    let server = Server::start(0, Arc::new(MonotonicClock::new())).map_err(|e| format!("USB/IP server: {e}"))?;
    server.add(BUSID, Arc::new(device));
    let port = usbip_exe::attach(&usbip, server.port(), BUSID)?;
    println!("attached to usbip-win2's port {port}: Speakers ({NAME}), until Ctrl+C");
    while !console::stopping() && !args.stop_file.as_ref().is_some_and(|f| f.exists()) {
        std::thread::sleep(Duration::from_millis(100));
    }
    let detached = usbip_exe::detach(&usbip, port);
    drop(server);
    println!("{}", dump.summary());
    console::stopped();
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

/// Stopping on the console's events, and running one at a time.
mod console {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::{Duration, Instant};

    use windows_sys::Win32::Foundation::{BOOL, ERROR_ALREADY_EXISTS, TRUE};
    use windows_sys::Win32::System::Console::{CTRL_BREAK_EVENT, CTRL_C_EVENT, SetConsoleCtrlHandler};
    use windows_sys::Win32::System::Threading::CreateMutexW;

    static STOPPING: AtomicBool = AtomicBool::new(false);
    static STOPPED: AtomicBool = AtomicBool::new(false);

    /// Refuses to run beside another beamdump, in any session: the device
    /// is the machine's.
    pub fn only_one() -> Result<(), String> {
        let name: Vec<u16> = r"Global\beamdump".encode_utf16().chain([0]).collect();
        // Never closed: Windows releases it when the process ends.
        let mutex = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
        let error = std::io::Error::last_os_error();
        if mutex.is_null() {
            return Err(format!("another beamdump may be running: {error}"));
        }
        if error.raw_os_error() == Some(ERROR_ALREADY_EXISTS as i32) {
            return Err("another beamdump is running".into());
        }
        Ok(())
    }

    pub fn catch_stops() -> Result<(), String> {
        if unsafe { SetConsoleCtrlHandler(Some(on_event), TRUE) } == 0 {
            return Err(format!("SetConsoleCtrlHandler: {}", std::io::Error::last_os_error()));
        }
        Ok(())
    }

    pub fn stopping() -> bool {
        STOPPING.load(Ordering::SeqCst)
    }

    /// The device is detached: a closing console may end the process.
    pub fn stopped() {
        STOPPED.store(true, Ordering::SeqCst);
    }

    /// Runs on a thread of Windows' own. Closing the console, logging off and
    /// shutting down end the process as soon as this returns, so it waits for
    /// the device to be detached first, within the 5 s that Windows gives.
    unsafe extern "system" fn on_event(event: u32) -> BOOL {
        STOPPING.store(true, Ordering::SeqCst);
        if event != CTRL_C_EVENT && event != CTRL_BREAK_EVENT {
            let start = Instant::now();
            while !STOPPED.load(Ordering::SeqCst) && start.elapsed() < Duration::from_millis(4_500) {
                std::thread::sleep(Duration::from_millis(20));
            }
        }
        TRUE
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn the_arguments_are_well_formed() {
        Args::command().debug_assert();
    }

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

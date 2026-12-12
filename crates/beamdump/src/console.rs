//! Running from a console: logging there, stopping on the console's events
//! or a file, and running one at a time.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{BOOL, ERROR_ALREADY_EXISTS, TRUE};
use windows_sys::Win32::System::Console::{CTRL_BREAK_EVENT, CTRL_C_EVENT, SetConsoleCtrlHandler};
use windows_sys::Win32::System::Threading::CreateMutexW;

use crate::speaker;

static STOPPING: AtomicBool = AtomicBool::new(false);
static STOPPED: AtomicBool = AtomicBool::new(false);

/// Attaches the speaker until Ctrl+C, Ctrl+Break, the console closing, or
/// `stop_file` appearing, as usbip-audio's `uac2_probe` stops.
pub fn run(stop_file: Option<&Path>) -> Result<(), String> {
    only_one()?;
    if unsafe { SetConsoleCtrlHandler(Some(on_event), TRUE) } == 0 {
        return Err(format!("SetConsoleCtrlHandler: {}", std::io::Error::last_os_error()));
    }
    let stopping = || STOPPING.load(Ordering::SeqCst) || stop_file.is_some_and(Path::exists);
    let result = speaker::run(&stopping, Duration::ZERO);
    // The device is detached: a closing console may end the process.
    STOPPED.store(true, Ordering::SeqCst);
    result
}

/// Refuses to run beside another beamdump, in any session, the service
/// included: the device is the machine's. Creating a `Global\` object
/// takes `SeCreateGlobalPrivilege`, which the service keeps (beamdump-msi).
pub fn only_one() -> Result<(), String> {
    let name: Vec<u16> = r"Global\beamdump".encode_utf16().chain([0]).collect();
    // Never closed: Windows releases it when the process ends.
    let mutex = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
    let error = std::io::Error::last_os_error();
    if mutex.is_null() {
        return Err(format!("another beamdump may be running, the service perhaps: {error}"));
    }
    if error.raw_os_error() == Some(ERROR_ALREADY_EXISTS as i32) {
        return Err("another beamdump is running".into());
    }
    Ok(())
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

/// Logs what beamdump says to the console: what it did to standard output,
/// as scripts read it (the interposer's `beamdump.ps1` reads the port), and
/// warnings and errors to standard error. Diagnostics have it too
/// (`diagnostics`).
pub fn log_to_console() {
    if log::set_boxed_logger(Box::new(sentry_util::logger(Console))).is_ok() {
        log::set_max_level(log::LevelFilter::Info);
    }
}

struct Console;

impl log::Log for Console {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        metadata.level() <= log::Level::Info
    }

    fn log(&self, record: &log::Record) {
        match record.level() {
            log::Level::Error => eprintln!("beamdump: {}", record.args()),
            log::Level::Warn => eprintln!("beamdump: warning: {}", record.args()),
            log::Level::Info => println!("{}", record.args()),
            _ => {}
        }
    }

    fn flush(&self) {}
}

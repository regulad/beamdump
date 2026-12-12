//! Running as the `beamdump` service, as Warlock (regulad/Warlock) runs as
//! its own.
//!
//! The package installs it to start with Windows, delayed, and to run as
//! LocalService (beamdump-msi). It keeps the speaker attached until Windows
//! stops it, and logs what it did to the Event Log, under the source
//! `beamdump` in the Application log, which the package registers.

use std::ffi::OsString;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use windows_service::service::{
    ServiceAccess, ServiceAction, ServiceActionType, ServiceControl, ServiceControlAccept, ServiceExitCode,
    ServiceFailureActions, ServiceFailureResetPeriod, ServiceState, ServiceStatus, ServiceType,
};
use windows_service::service_control_handler::{self, ServiceControlHandlerResult, ServiceStatusHandle};
use windows_service::service_manager::{ServiceManager, ServiceManagerAccess};
use windows_service::{define_windows_service, service_dispatcher};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, TerminateProcess};

use crate::{console, speaker};

/// The service's name, and its Event Log source's.
pub const NAME: &str = "beamdump";

/// How long to keep trying to attach as the service starts, in case
/// usbip-win2 isn't ready yet. Past it, the service fails, and its failure
/// actions start it again ([`setup`]).
const ATTACH_FOR: Duration = Duration::from_secs(60);

/// How long a stop may take. Detaching takes well under a second; past this,
/// usbip-win2 isn't answering, and the process ends without it.
const STOP_LIMIT: Duration = Duration::from_secs(15);

static STOP: AtomicBool = AtomicBool::new(false);
static STATUS: OnceLock<ServiceStatusHandle> = OnceLock::new();

/// Tells the service manager the service's state. A failure is a
/// service-specific error, so that the failure actions take it as one (the
/// package sets the flag that has them do so).
fn report(state: ServiceState, failed: bool) {
    let Some(status) = STATUS.get() else { return };
    let controls = match state {
        ServiceState::Running => ServiceControlAccept::STOP | ServiceControlAccept::SHUTDOWN,
        _ => ServiceControlAccept::empty(),
    };
    let pending = state == ServiceState::StopPending;
    let _ = status.set_service_status(ServiceStatus {
        service_type: ServiceType::OWN_PROCESS,
        current_state: state,
        controls_accepted: controls,
        exit_code: if failed { ServiceExitCode::ServiceSpecific(1) } else { ServiceExitCode::Win32(0) },
        checkpoint: u32::from(pending),
        wait_hint: if pending { STOP_LIMIT } else { Duration::ZERO },
        process_id: None,
    });
}

/// Logs to the Event Log, and to diagnostics (`diagnostics`). Without the
/// source the package registers, Windows still logs each message, under a
/// note that its description wasn't found.
pub fn log_to_event_log() {
    let Ok(event_log) = eventlog::EventLog::new(NAME, log::Level::Info) else { return };
    if log::set_boxed_logger(Box::new(sentry_util::logger(event_log))).is_ok() {
        log::set_max_level(log::LevelFilter::Info);
    }
}

define_windows_service!(ffi_service_main, service_main);

/// Hands the process to the service manager; returns when the service stops.
pub fn dispatch() -> Result<(), String> {
    service_dispatcher::start(NAME, ffi_service_main)
        .map_err(|e| format!("beamdump service runs only as Windows starts it: {e}"))
}

fn service_main(_arguments: Vec<OsString>) {
    if let Err(e) = run() {
        log::error!("{e}");
    }
}

fn run() -> Result<(), String> {
    let status = service_control_handler::register(NAME, |control| match control {
        ServiceControl::Stop | ServiceControl::Shutdown => {
            if !STOP.swap(true, Ordering::SeqCst) {
                // Said at once: until it reports Stopped, the service manager
                // otherwise takes the stop as failed, as Warlock found.
                report(ServiceState::StopPending, false);
                std::thread::spawn(|| {
                    std::thread::sleep(STOP_LIMIT);
                    log::error!("stopping took over {} s: stopping without detaching", STOP_LIMIT.as_secs());
                    report(ServiceState::Stopped, true);
                    // Exiting would run destructors that may wait on what's
                    // stuck.
                    unsafe { TerminateProcess(GetCurrentProcess(), 1) };
                });
            }
            ServiceControlHandlerResult::NoError
        }
        ServiceControl::Interrogate => ServiceControlHandlerResult::NoError,
        _ => ServiceControlHandlerResult::NotImplemented,
    })
    .map_err(|e| format!("registering with the service manager: {e}"))?;
    let _ = STATUS.set(status);
    report(ServiceState::Running, false);
    log::info!("beamdump {} started", crate::version());
    let result = console::only_one().and_then(|()| speaker::run(&|| STOP.load(Ordering::SeqCst), ATTACH_FOR));
    if let Err(e) = &result {
        log::error!("{e}");
    }
    report(ServiceState::Stopped, result.is_err());
    Ok(())
}

/// Restart after 5 s, 10 s, then 60 s; failures forgiven after a day, as
/// Warlock's. The package's `MsiServiceConfigFailureActions` can't set
/// restarts: they need the service opened with start access too, and Windows
/// Installer fails with error 1939, as Warlock found. So the package runs
/// `beamdump setup`, as SYSTEM, once it has installed the service.
pub fn setup() -> Result<(), String> {
    let manager = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT)
        .map_err(|e| format!("opening the service manager: {e}"))?;
    let service = manager
        .open_service(NAME, ServiceAccess::CHANGE_CONFIG | ServiceAccess::START)
        .map_err(|e| format!("opening the {NAME} service: {e}"))?;
    let restart =
        |seconds| ServiceAction { action_type: ServiceActionType::Restart, delay: Duration::from_secs(seconds) };
    service
        .update_failure_actions(ServiceFailureActions {
            reset_period: ServiceFailureResetPeriod::After(Duration::from_secs(86_400)),
            reboot_msg: None,
            command: None,
            actions: Some(vec![restart(5), restart(10), restart(60)]),
        })
        .map_err(|e| format!("setting the {NAME} service's failure actions: {e}"))?;
    log::info!("set the {NAME} service to start again after it fails");
    Ok(())
}

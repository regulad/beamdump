//! Windows' default playback devices, which it moves to the speaker as it
//! appears: read before it's attached, and put back after.
//!
//! The defaults are three, one for each role a program may play in: the
//! console's (Windows' "Default Device", which the multimedia role follows
//! in its sound settings) and communications'. Windows moved them within
//! 2 s of the speaker appearing, and on a second attach in a row left them
//! alone (the interposer's `beamdump.ps1`, which did this before beamdump
//! did). Setting one takes `IPolicyConfig`, which Windows doesn't document,
//! through com-policy-config.

use std::time::{Duration, Instant};

use com_policy_config::{IPolicyConfig, PolicyConfigClient};
use windows::Win32::Devices::FunctionDiscovery::{PKEY_Device_FriendlyName, PKEY_DeviceInterface_FriendlyName};
use windows::Win32::Foundation::{ERROR_NOT_FOUND, PROPERTYKEY, RPC_E_CHANGED_MODE};
use windows::Win32::Media::Audio::{
    DEVICE_STATE_ACTIVE, ERole, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, eCommunications, eConsole,
    eMultimedia, eRender,
};
use windows::Win32::System::Com::StructuredStorage::PropVariantClear;
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, STGM_READ,
};
use windows::Win32::System::Variant::VT_LPWSTR;
use windows::core::PCWSTR;

use crate::speaker;

/// The roles, with what Windows' sound settings call the default of each.
const ROLES: [(ERole, &str); 3] = [
    (eConsole, "default device"),
    (eMultimedia, "default multimedia device"),
    (eCommunications, "default communication device"),
];
/// How long to wait for the speaker's endpoint to appear once attached.
const APPEAR: Duration = Duration::from_secs(30);
/// How long the defaults must stay put before they're taken as settled.
const SETTLE: Duration = Duration::from_secs(5);
/// How long to keep putting them back, at most.
const PUT_BACK_FOR: Duration = Duration::from_secs(30);

/// Each role's default playback device, by its endpoint ID, if it has one.
pub struct Defaults([Option<String>; 3]);

/// COM, on this thread, for as long as it lives.
struct Com {
    owned: bool,
}

impl Com {
    fn new() -> Result<Self, String> {
        let result = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        match result {
            // Another apartment is already here: it serves as well.
            r if r == RPC_E_CHANGED_MODE => Ok(Self { owned: false }),
            r => r.ok().map(|()| Self { owned: true }).map_err(|e| format!("CoInitializeEx: {e}")),
        }
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.owned {
            unsafe { CoUninitialize() };
        }
    }
}

fn enumerator() -> Result<IMMDeviceEnumerator, String> {
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }.map_err(|e| format!("MMDeviceEnumerator: {e}"))
}

fn id(device: &IMMDevice) -> Result<String, String> {
    unsafe {
        let id = device.GetId().map_err(|e| format!("IMMDevice::GetId: {e}"))?;
        let text = id.to_string().map_err(|e| format!("an endpoint's ID: {e}"));
        CoTaskMemFree(Some(id.0.cast()));
        text
    }
}

/// A string property of an endpoint, if it has it.
fn property(device: &IMMDevice, key: &PROPERTYKEY) -> Option<String> {
    unsafe {
        let store = device.OpenPropertyStore(STGM_READ).ok()?;
        let mut value = store.GetValue(key).ok()?;
        let inner = &value.Anonymous.Anonymous;
        let text = if inner.vt == VT_LPWSTR { inner.Anonymous.pwszVal.to_string().ok() } else { None };
        let _ = PropVariantClear(&mut value);
        text
    }
}

/// What Windows calls an endpoint, as `Speakers (beamdump)`, or its ID.
fn name(enumerator: &IMMDeviceEnumerator, id: &str) -> String {
    let wide: Vec<u16> = id.encode_utf16().chain([0]).collect();
    unsafe { enumerator.GetDevice(PCWSTR(wide.as_ptr())) }
        .ok()
        .and_then(|device| property(&device, &PKEY_Device_FriendlyName))
        .unwrap_or_else(|| id.to_owned())
}

fn defaults(enumerator: &IMMDeviceEnumerator) -> Result<Defaults, String> {
    let mut ids = [None, None, None];
    for (slot, (role, _)) in ids.iter_mut().zip(ROLES) {
        *slot = match unsafe { enumerator.GetDefaultAudioEndpoint(eRender, role) } {
            Ok(device) => Some(id(&device)?),
            // No playback device at all.
            Err(e) if e.code() == ERROR_NOT_FOUND.to_hresult() => None,
            Err(e) => return Err(format!("GetDefaultAudioEndpoint: {e}")),
        };
    }
    Ok(Defaults(ids))
}

/// Reads the default playback devices.
pub fn read() -> Result<Defaults, String> {
    let _com = Com::new()?;
    defaults(&enumerator()?)
}

/// The speaker's endpoint ID, once Windows has it, found by the name of the
/// device it belongs to, which no rename of the endpoint changes.
fn speaker(enumerator: &IMMDeviceEnumerator) -> Option<String> {
    let endpoints = unsafe { enumerator.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE) }.ok()?;
    let count = unsafe { endpoints.GetCount() }.ok()?;
    (0..count).filter_map(|i| unsafe { endpoints.Item(i) }.ok()).find_map(|device| {
        (property(&device, &PKEY_DeviceInterface_FriendlyName).as_deref() == Some(speaker::NAME))
            .then(|| id(&device).ok())
            .flatten()
    })
}

/// Waits for the speaker's endpoint, then puts back each default that moved
/// from `before`, again whenever Windows moves it, until they've stayed put
/// for [`SETTLE`]. Returns what it put back, as `<endpoint> as the <role>`.
pub fn put_back(before: &Defaults, stopping: &dyn Fn() -> bool) -> Result<Vec<String>, String> {
    let _com = Com::new()?;
    let enumerator = enumerator()?;
    let deadline = Instant::now() + APPEAR;
    let speaker = loop {
        if let Some(id) = speaker(&enumerator) {
            break id;
        }
        if stopping() {
            return Ok(Vec::new());
        }
        if Instant::now() >= deadline {
            return Err(format!("the speaker's endpoint didn't appear within {} s", APPEAR.as_secs()));
        }
        std::thread::sleep(speaker::POLL);
    };
    let policy: IPolicyConfig = unsafe { CoCreateInstance(&PolicyConfigClient, None, CLSCTX_ALL) }
        .map_err(|e| format!("IPolicyConfig: {e}"))?;
    let mut put = Vec::new();
    let start = Instant::now();
    let mut settled_since = Instant::now();
    while settled_since.elapsed() < SETTLE && start.elapsed() < PUT_BACK_FOR && !stopping() {
        let now = defaults(&enumerator)?;
        for (((role, what), was), is) in ROLES.iter().zip(&before.0).zip(&now.0) {
            // A default that was the speaker itself, left from a beamdump that
            // ended without detaching, isn't worth putting back.
            let Some(was) = was.as_ref().filter(|was| **was != speaker) else { continue };
            if is.as_ref() == Some(was) {
                continue;
            }
            let wide: Vec<u16> = was.encode_utf16().chain([0]).collect();
            unsafe { policy.SetDefaultEndpoint(PCWSTR(wide.as_ptr()), *role) }
                // Without the device's name, which diagnostics mustn't have
                // (`diagnostics`).
                .map_err(|e| format!("putting back the {what}: {e}"))?;
            put.push(format!("{} as the {what}", name(&enumerator, was)));
            settled_since = Instant::now();
        }
        std::thread::sleep(speaker::POLL);
    }
    Ok(put)
}

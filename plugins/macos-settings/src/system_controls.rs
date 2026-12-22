//! Direct Windows device controls used by the macOS-style settings surface.
//! All mutations go through documented Win32 / WinRT / Core Audio APIs.
use std::{ptr::{null, null_mut}, sync::{Mutex, OnceLock}, time::{Duration, Instant}};
use windows::Devices::Radios::{Radio, RadioAccessStatus, RadioKind, RadioState};
use windows::Win32::{
    Media::Audio::{Endpoints::IAudioEndpointVolume},
    System::Com::{CoInitializeEx, CLSCTX_ALL, COINIT_APARTMENTTHREADED},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::{EnumDisplayMonitors, HDC, HMONITOR},
    NetworkManagement::WiFi::*,
    System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS},
};

pub fn init() {
    unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
}

fn radios() -> Vec<Radio> {
    let _ = Radio::RequestAccessAsync().and_then(|op| op.join());
    Radio::GetRadiosAsync().and_then(|op| op.join())
        .map(|items| items.into_iter().collect()).unwrap_or_default()
}

static WIFI_RADIO_CACHE: OnceLock<Mutex<Option<(Instant, Option<bool>)>>> = OnceLock::new();
static WIFI_WLAN_CACHE: OnceLock<Mutex<Option<(Instant, Option<(bool, bool)>)>>> = OnceLock::new();
static BT_RADIO_CACHE: OnceLock<Mutex<Option<(Instant, Option<bool>)>>> = OnceLock::new();
static WIFI_LIST_CACHE: OnceLock<Mutex<Option<(Instant, Vec<(String, u32, bool)>)>>> = OnceLock::new();
static BRIGHTNESS_CACHE: OnceLock<Mutex<Option<(Instant, Option<(u32, u32, u32)>)>>> = OnceLock::new();

pub fn radio_state(kind: RadioKind) -> Option<bool> {
    let cache = if kind == RadioKind::WiFi { &WIFI_RADIO_CACHE } else { &BT_RADIO_CACHE };
    if let Some((at, value)) = cache.get_or_init(|| Mutex::new(None)).lock().ok().and_then(|v| *v) {
        if at.elapsed() < Duration::from_secs(1) { return value; }
    }
    let all = radios();
    let matching: Vec<_> = all.into_iter()
        .filter(|r| r.Kind().is_ok_and(|k| k == kind)).collect();
    let value = (!matching.is_empty()).then(|| matching.iter().any(|r| r.State().is_ok_and(|s| s == RadioState::On)));
    if let Ok(mut slot) = cache.get_or_init(|| Mutex::new(None)).lock() { *slot = Some((Instant::now(), value)); }
    value
}

pub fn set_radio(kind: RadioKind, on: bool) -> Result<(), &'static str> {
    let all = radios();
    let matching: Vec<_> = all.into_iter()
        .filter(|r| r.Kind().is_ok_and(|k| k == kind)).collect();
    if matching.is_empty() { return Err("No compatible radio was detected."); }
    let wanted = if on { RadioState::On } else { RadioState::Off };
    let mut denied = false;
    for radio in matching {
        match radio.SetStateAsync(wanted).and_then(|op| op.join()) {
            Ok(RadioAccessStatus::Allowed) => {}
            _ => denied = true,
        }
    }
    let cache = if kind == RadioKind::WiFi { &WIFI_RADIO_CACHE } else { &BT_RADIO_CACHE };
    if let Ok(mut slot) = cache.get_or_init(|| Mutex::new(None)).lock() { *slot = None; }
    if kind == RadioKind::WiFi { if let Ok(mut slot) = WIFI_WLAN_CACHE.get_or_init(|| Mutex::new(None)).lock() { *slot = None; } }
    if denied { Err("Windows denied radio control. Check the device-radio privacy permission or hardware switch.") }
    else { Ok(()) }
}

/// Read the first WLAN adapter's software radio state. Hardware-disabled radios are reported separately.
pub fn wifi_radio() -> Option<(bool, bool)> {
    if let Some((at, value)) = WIFI_WLAN_CACHE.get_or_init(|| Mutex::new(None)).lock().ok().and_then(|v| *v) {
        if at.elapsed() < Duration::from_secs(1) { return value; }
    }
    let value = unsafe {
        let (mut version, mut handle) = (0u32, null_mut());
        if WlanOpenHandle(WLAN_API_VERSION_2_0, null(), &mut version, &mut handle) != ERROR_SUCCESS { return None; }
        let mut list: *mut WLAN_INTERFACE_INFO_LIST = null_mut();
        if WlanEnumInterfaces(handle, null(), &mut list) != ERROR_SUCCESS || list.is_null() {
            WlanCloseHandle(handle, null()); return None;
        }
        let interfaces = std::slice::from_raw_parts((*list).InterfaceInfo.as_ptr(), (*list).dwNumberOfItems as usize);
        let mut found = false;
        let (mut soft, mut hard) = (false, true);
        for iface in interfaces {
            let (mut bytes, mut data, mut kind) = (0u32, null_mut(), 0);
            if WlanQueryInterface(handle, &iface.InterfaceGuid, wlan_intf_opcode_radio_state,
                null(), &mut bytes, &mut data, &mut kind) == ERROR_SUCCESS && !data.is_null() {
                let state = &*(data as *const WLAN_RADIO_STATE);
                let phys = &state.PhyRadioState[..(state.dwNumberOfPhys as usize).min(64)];
                soft |= phys.iter().any(|p| p.dot11SoftwareRadioState == dot11_radio_state_on);
                hard &= phys.iter().all(|p| p.dot11HardwareRadioState == dot11_radio_state_on);
                found = true;
                WlanFreeMemory(data);
            }
        }
        WlanFreeMemory(list as _);
        WlanCloseHandle(handle, null());
        found.then_some((soft, hard))
    };
    if let Ok(mut slot) = WIFI_WLAN_CACHE.get_or_init(|| Mutex::new(None)).lock() {
        *slot = Some((Instant::now(), value));
    }
    value
}


pub fn wifi_scan() -> bool {
    unsafe {
        let (mut version, mut handle) = (0u32, null_mut());
        if WlanOpenHandle(WLAN_API_VERSION_2_0, null(), &mut version, &mut handle) != ERROR_SUCCESS { return false; }
        let mut interfaces: *mut WLAN_INTERFACE_INFO_LIST = null_mut();
        if WlanEnumInterfaces(handle, null(), &mut interfaces) != ERROR_SUCCESS || interfaces.is_null() {
            WlanCloseHandle(handle, null()); return false;
        }
        let list = std::slice::from_raw_parts((*interfaces).InterfaceInfo.as_ptr(), (*interfaces).dwNumberOfItems as usize);
        let mut started = false;
        for iface in list { started |= WlanScan(handle, &iface.InterfaceGuid, null(), null(), null()) == ERROR_SUCCESS; }
        WlanFreeMemory(interfaces as _);
        WlanCloseHandle(handle, null());
        if let Ok(mut slot) = WIFI_LIST_CACHE.get_or_init(|| Mutex::new(None)).lock() { *slot = None; }
        if started {
            std::thread::spawn(|| {
                std::thread::sleep(Duration::from_secs(2));
                if let Ok(mut slot) = WIFI_LIST_CACHE.get_or_init(|| Mutex::new(None)).lock() { *slot = None; }
            });
        }
        started
    }
}

pub fn wifi_networks() -> Vec<(String, u32, bool)> {
    if let Some((at, value)) = WIFI_LIST_CACHE.get_or_init(|| Mutex::new(None)).lock().ok().and_then(|v| v.clone()) {
        if at.elapsed() < Duration::from_secs(3) { return value; }
    }
    unsafe {
        let (mut version, mut handle) = (0u32, null_mut());
        if WlanOpenHandle(WLAN_API_VERSION_2_0, null(), &mut version, &mut handle) != ERROR_SUCCESS { return vec![]; }
        let mut interfaces: *mut WLAN_INTERFACE_INFO_LIST = null_mut();
        if WlanEnumInterfaces(handle, null(), &mut interfaces) != ERROR_SUCCESS || interfaces.is_null() {
            WlanCloseHandle(handle, null()); return vec![];
        }
        let mut out = Vec::new();
        let list = std::slice::from_raw_parts((*interfaces).InterfaceInfo.as_ptr(), (*interfaces).dwNumberOfItems as usize);
        for iface in list {
            let mut available: *mut WLAN_AVAILABLE_NETWORK_LIST = null_mut();
            if WlanGetAvailableNetworkList(handle, &iface.InterfaceGuid, 0, null(), &mut available) != ERROR_SUCCESS || available.is_null() { continue; }
            let items = std::slice::from_raw_parts((*available).Network.as_ptr(), (*available).dwNumberOfItems as usize);
            for item in items.iter().filter(|n| n.dot11BssType == dot11_BSS_type_infrastructure) {
                let n = (item.dot11Ssid.uSSIDLength as usize).min(32);
                let ssid = String::from_utf8_lossy(&item.dot11Ssid.ucSSID[..n]).into_owned();
                if !ssid.is_empty() && !out.iter().any(|(s, _, _)| s == &ssid) {
                    out.push((ssid, item.wlanSignalQuality, item.dwFlags & WLAN_AVAILABLE_NETWORK_CONNECTED != 0));
                }
            }
            WlanFreeMemory(available as _);
        }
        WlanFreeMemory(interfaces as _);
        WlanCloseHandle(handle, null());
        out.sort_by(|a, b| b.2.cmp(&a.2).then(b.1.cmp(&a.1)));
        if let Ok(mut slot) = WIFI_LIST_CACHE.get_or_init(|| Mutex::new(None)).lock() {
            *slot = Some((Instant::now(), out.clone()));
        }
        out
    }
}

fn endpoint() -> Option<IAudioEndpointVolume> {
    unsafe {
        winrust_common::audio::default_device(false)?
            .Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None).ok()
    }
}

/// Connects to an already-saved WLAN profile matching the visible SSID.
pub fn wifi_connect_saved(ssid: &str) -> bool {
    unsafe {
        let (mut version, mut handle) = (0u32, null_mut());
        if WlanOpenHandle(WLAN_API_VERSION_2_0, null(), &mut version, &mut handle) != ERROR_SUCCESS { return false; }
        let mut interfaces: *mut WLAN_INTERFACE_INFO_LIST = null_mut();
        if WlanEnumInterfaces(handle, null(), &mut interfaces) != ERROR_SUCCESS || interfaces.is_null() {
            WlanCloseHandle(handle, null()); return false;
        }
        let list = std::slice::from_raw_parts((*interfaces).InterfaceInfo.as_ptr(), (*interfaces).dwNumberOfItems as usize);
        let mut connected = false;
        'adapters: for iface in list {
            let mut available: *mut WLAN_AVAILABLE_NETWORK_LIST = null_mut();
            if WlanGetAvailableNetworkList(handle, &iface.InterfaceGuid, 0, null(), &mut available) != ERROR_SUCCESS || available.is_null() { continue; }
            let items = std::slice::from_raw_parts((*available).Network.as_ptr(), (*available).dwNumberOfItems as usize);
            for item in items {
                let n = (item.dot11Ssid.uSSIDLength as usize).min(32);
                if String::from_utf8_lossy(&item.dot11Ssid.ucSSID[..n]) != ssid || item.dwFlags & WLAN_AVAILABLE_NETWORK_HAS_PROFILE == 0 { continue; }
                let end = item.strProfileName.iter().position(|&v| v == 0).unwrap_or(item.strProfileName.len());
                let profile: Vec<u16> = item.strProfileName[..end].iter().copied().chain([0]).collect();
                let params = WLAN_CONNECTION_PARAMETERS {
                    wlanConnectionMode: wlan_connection_mode_profile, strProfile: profile.as_ptr(),
                    pDot11Ssid: null_mut(), pDesiredBssidList: null_mut(),
                    dot11BssType: dot11_BSS_type_infrastructure, dwFlags: 0,
                };
                connected = WlanConnect(handle, &iface.InterfaceGuid, &params, null()) == ERROR_SUCCESS;
                WlanFreeMemory(available as _);
                break 'adapters;
            }
            WlanFreeMemory(available as _);
        }
        WlanFreeMemory(interfaces as _); WlanCloseHandle(handle, null()); connected
    }
}

pub fn wifi_disconnect() -> bool {
    unsafe {
        let (mut version, mut handle) = (0u32, null_mut());
        if WlanOpenHandle(WLAN_API_VERSION_2_0, null(), &mut version, &mut handle) != ERROR_SUCCESS { return false; }
        let mut interfaces: *mut WLAN_INTERFACE_INFO_LIST = null_mut();
        if WlanEnumInterfaces(handle, null(), &mut interfaces) != ERROR_SUCCESS || interfaces.is_null() { WlanCloseHandle(handle, null()); return false; }
        let list = std::slice::from_raw_parts((*interfaces).InterfaceInfo.as_ptr(), (*interfaces).dwNumberOfItems as usize);
        let mut done = false;
        for iface in list { done |= WlanDisconnect(handle, &iface.InterfaceGuid, null()) == ERROR_SUCCESS; }
        WlanFreeMemory(interfaces as _); WlanCloseHandle(handle, null()); done
    }
}

pub fn volume() -> Option<f32> {
    unsafe { endpoint()?.GetMasterVolumeLevelScalar().ok() }
}

pub fn set_volume(value: f32) -> bool {
    unsafe { endpoint().is_some_and(|e| e.SetMasterVolumeLevelScalar(value.clamp(0.0, 1.0), null()).is_ok()) }
}

pub fn muted() -> Option<bool> {
    unsafe { Some(endpoint()?.GetMute().ok()?.as_bool()) }
}

pub fn set_muted(value: bool) -> bool {
    unsafe { endpoint().is_some_and(|e| e.SetMute(value, null()).is_ok()) }
}

// Power-plan operations use the documented PowrProf API. Names and the selected scheme
// are always read from Windows; WinRust never invents a local plan state.
use windows_sys::core::GUID;

fn same_guid(a: &GUID, b: &GUID) -> bool {
    (a.data1, a.data2, a.data3, a.data4) == (b.data1, b.data2, b.data3, b.data4)
}

fn power_schemes() -> Vec<GUID> {
    let mut out = Vec::new();
    for index in 0.. {
        let mut guid: GUID = unsafe { std::mem::zeroed() };
        let mut bytes = std::mem::size_of::<GUID>() as u32;
        let result = unsafe {
            windows_sys::Win32::System::Power::PowerEnumerate(
                null_mut(), null(), null(), windows_sys::Win32::System::Power::ACCESS_SCHEME,
                index, &mut guid as *mut GUID as *mut u8, &mut bytes,
            )
        };
        if result != ERROR_SUCCESS { break; }
        out.push(guid);
        if out.len() >= 64 { break; }
    }
    out
}

fn active_power_scheme() -> Option<GUID> {
    let mut ptr: *mut GUID = null_mut();
    if unsafe { windows_sys::Win32::System::Power::PowerGetActiveScheme(null_mut(), &mut ptr) } != ERROR_SUCCESS || ptr.is_null() {
        return None;
    }
    let guid = unsafe { *ptr };
    unsafe { LocalFree(ptr as _) };
    Some(guid)
}

fn power_scheme_name(guid: &GUID) -> String {
    use windows_sys::Win32::System::Power::PowerReadFriendlyName;
    let mut bytes = 0u32;
    unsafe { PowerReadFriendlyName(null_mut(), guid, null(), null(), null_mut(), &mut bytes); }
    if !(2..=64 * 1024).contains(&bytes) { return "Unknown plan".into(); }
    let mut buffer = vec![0u8; bytes as usize];
    if unsafe { PowerReadFriendlyName(null_mut(), guid, null(), null(), buffer.as_mut_ptr(), &mut bytes) } != ERROR_SUCCESS {
        return "Unknown plan".into();
    }
    let units = buffer.as_chunks::<2>().0.iter().map(|b| u16::from_le_bytes(*b))
        .take_while(|&unit| unit != 0).collect::<Vec<_>>();
    String::from_utf16_lossy(&units)
}

/// Available Windows power plans and the index of the plan currently active.
pub fn power_plans() -> (Vec<String>, Option<usize>) {
    let schemes = power_schemes();
    let active = active_power_scheme();
    let selected = active.as_ref().and_then(|current| schemes.iter().position(|g| same_guid(g, current)));
    (schemes.iter().map(power_scheme_name).collect(), selected)
}

/// Activate a plan by its current Windows enumeration index.
pub fn set_power_plan(index: usize) -> bool {
    let Some(guid) = power_schemes().get(index).copied() else { return false; };
    unsafe { windows_sys::Win32::System::Power::PowerSetActiveScheme(null_mut(), &guid) == ERROR_SUCCESS }
}

// Screen and sleep idle settings for the active Windows power scheme.
// The currently active power source is read each time; AC and DC values remain separate.
#[derive(Clone, Copy)]
pub enum PowerTimeout { Display, Sleep }

const DISPLAY_SUBGROUP: windows_sys::core::GUID = windows_sys::core::GUID {
    data1: 0x7516b95f, data2: 0xf776, data3: 0x4464,
    data4: [0x8c, 0x53, 0x06, 0x16, 0x7f, 0x40, 0xcc, 0x99],
};
const DISPLAY_IDLE: windows_sys::core::GUID = windows_sys::core::GUID {
    data1: 0x3c0bc021, data2: 0xc8a8, data3: 0x4e07,
    data4: [0xa9, 0x73, 0x6b, 0x14, 0xcb, 0xcb, 0x2b, 0x7e],
};
const SLEEP_SUBGROUP: windows_sys::core::GUID = windows_sys::core::GUID {
    data1: 0x238c9fa8, data2: 0x0aad, data3: 0x41ed,
    data4: [0x83, 0xf4, 0x97, 0xbe, 0x24, 0x2c, 0x8f, 0x20],
};
const SLEEP_IDLE: windows_sys::core::GUID = windows_sys::core::GUID {
    data1: 0x29f6c1db, data2: 0x86da, data3: 0x48c5,
    data4: [0x9f, 0xdb, 0xf2, 0xb6, 0x7b, 0x1f, 0x44, 0xda],
};
// PowrProf stores idle timeout indexes in minutes (zero means Never).
const TIMEOUT_STEPS: [u32; 7] = [1, 5, 10, 15, 30, 60, 0];

fn power_timeout_ids(kind: PowerTimeout) -> (&'static windows_sys::core::GUID, &'static windows_sys::core::GUID) {
    match kind {
        PowerTimeout::Display => (&DISPLAY_SUBGROUP, &DISPLAY_IDLE),
        PowerTimeout::Sleep => (&SLEEP_SUBGROUP, &SLEEP_IDLE),
    }
}

fn on_battery_power() -> bool {
    let mut status: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
    unsafe { GetSystemPowerStatus(&mut status) != 0 && status.ACLineStatus == 0 }
}

/// Returns the timeout in seconds (zero means Never), for the active power source.
pub fn power_timeout(kind: PowerTimeout) -> Option<u32> {
    let guid = active_power_scheme()?;
    let (subgroup, setting) = power_timeout_ids(kind);
    let mut value = 0u32;
    let result = unsafe {
        if on_battery_power() {
            windows_sys::Win32::System::Power::PowerReadDCValueIndex(null_mut(), &guid, subgroup, setting, &mut value)
        } else {
            windows_sys::Win32::System::Power::PowerReadACValueIndex(null_mut(), &guid, subgroup, setting, &mut value)
        }
    };
    (result == ERROR_SUCCESS).then_some(value)
}

/// Writes one of the values exposed by power_timeout_choices and reapplies the active plan.
pub fn set_power_timeout(kind: PowerTimeout, choice: usize) -> bool {
    let Some(&seconds) = TIMEOUT_STEPS.get(choice) else { return false; };
    let Some(guid) = active_power_scheme() else { return false; };
    let (subgroup, setting) = power_timeout_ids(kind);
    let result = unsafe {
        let write = if on_battery_power() {
            windows_sys::Win32::System::Power::PowerWriteDCValueIndex(null_mut(), &guid, subgroup, setting, seconds)
        } else {
            windows_sys::Win32::System::Power::PowerWriteACValueIndex(null_mut(), &guid, subgroup, setting, seconds)
        };
        if write != ERROR_SUCCESS { return false; }
        windows_sys::Win32::System::Power::PowerSetActiveScheme(null_mut(), &guid)
    };
    result == ERROR_SUCCESS
}

/// Display labels and selected index; None means Windows has an unusual custom timeout.
pub fn power_timeout_choices(kind: PowerTimeout) -> (Vec<&'static str>, Option<usize>) {
    let labels = vec!["1 min", "5 min", "10 min", "15 min", "30 min", "1 hour", "Never"];
    let selected = power_timeout(kind).and_then(|seconds| TIMEOUT_STEPS.iter().position(|&s| s == seconds));
    (labels, selected)
}

pub fn battery() -> Option<(u8, bool, bool)> {
    let mut s: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
    (unsafe { GetSystemPowerStatus(&mut s) } != 0)
        .then_some((s.BatteryLifePercent, s.ACLineStatus == 1, s.BatteryFlag != 128 && s.BatteryFlag != 255 && s.BatteryLifePercent <= 100))
}

// DDC/CI brightness control for external monitors. Built-in laptop panels often do not expose DDC/CI;
// those devices need the Windows WMI brightness interface and are reported as unsupported here.
#[repr(C)]
struct PhysicalMonitor { handle: HANDLE, description: [u16; 128] }
#[link(name = "Dxva2")]
unsafe extern "system" {
    fn GetNumberOfPhysicalMonitorsFromHMONITOR(monitor: isize, count: *mut u32) -> i32;
    fn GetPhysicalMonitorsFromHMONITOR(monitor: isize, count: u32, out: *mut PhysicalMonitor) -> i32;
    fn GetMonitorBrightness(monitor: HANDLE, min: *mut u32, current: *mut u32, max: *mut u32) -> i32;
    fn SetMonitorBrightness(monitor: HANDLE, value: u32) -> i32;
    fn DestroyPhysicalMonitor(monitor: HANDLE) -> i32;
}

struct BrightnessMonitors(Vec<PhysicalMonitor>);
impl Drop for BrightnessMonitors {
    fn drop(&mut self) { for m in &self.0 { unsafe { DestroyPhysicalMonitor(m.handle); } } }
}

unsafe extern "system" fn collect_monitor(monitor: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> i32 {
    // EnumDisplayMonitors invokes this callback synchronously with the Vec pointer
    // supplied by physical_monitors; the Win32 monitor APIs write into owned storage.
    unsafe {
        let out = &mut *(data as *mut Vec<PhysicalMonitor>);
        let mut count = 0u32;
        if GetNumberOfPhysicalMonitorsFromHMONITOR(monitor as isize, &mut count) == 0 || count == 0 || count > 16 { return 1; }
        let mut items: Vec<PhysicalMonitor> = (0..count).map(|_| std::mem::zeroed()).collect();
        if GetPhysicalMonitorsFromHMONITOR(monitor as isize, count, items.as_mut_ptr()) != 0 { out.extend(items); }
        1
    }
}

fn physical_monitors() -> BrightnessMonitors {
    let mut out = Vec::new();
    unsafe { EnumDisplayMonitors(null_mut(), null(), Some(collect_monitor), &mut out as *mut _ as LPARAM); }
    BrightnessMonitors(out)
}

pub fn brightness() -> Option<(u32, u32, u32)> {
    if let Some((at, value)) = BRIGHTNESS_CACHE.get_or_init(|| Mutex::new(None)).lock().ok().and_then(|v| *v) {
        if at.elapsed() < Duration::from_secs(2) { return value; }
    }
    let monitors = physical_monitors();
    for m in &monitors.0 {
        let (mut min, mut cur, mut max) = (0, 0, 0);
        if unsafe { GetMonitorBrightness(m.handle, &mut min, &mut cur, &mut max) } != 0 {
            let value = Some((min, cur, max));
            if let Ok(mut slot) = BRIGHTNESS_CACHE.get_or_init(|| Mutex::new(None)).lock() {
                *slot = Some((Instant::now(), value));
            }
            return value;
        }
    }
    if let Ok(mut slot) = BRIGHTNESS_CACHE.get_or_init(|| Mutex::new(None)).lock() {
        *slot = Some((Instant::now(), None));
    }
    None
}

pub fn set_brightness(percent: u32) -> bool {
    let monitors = physical_monitors();
    let mut changed = false;
    for m in &monitors.0 {
        let (mut min, mut cur, mut max) = (0, 0, 0);
        if unsafe { GetMonitorBrightness(m.handle, &mut min, &mut cur, &mut max) } != 0 && max > min {
            let value = min + (max - min) * percent.min(100) / 100;
            changed |= unsafe { SetMonitorBrightness(m.handle, value) } != 0;
        }
    }
    if let Ok(mut slot) = BRIGHTNESS_CACHE.get_or_init(|| Mutex::new(None)).lock() { *slot = None; }
    changed
}

//! Bridge macOS-style preference panes to the native Windows Settings app.
//!
//! Windows owns the actual controls and persists the changes. WinRust only launches
//! documented Settings URI pages; it does not mirror settings with stale local state.

use std::ffi::c_void;
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

/// Native Windows Settings page for each cross-platform preference pane.
/// Apple-only services deliberately return None.
pub fn uri(page: usize) -> Option<&'static str> {
    Some(match page {
        5 => "ms-settings:network-wifi",
        6 => "ms-settings:bluetooth",
        7 => "ms-settings:network-status",
        8 => "ms-settings:network-vpn",
        9 => "ms-settings:powersleep",
        10 => "ms-settings:notifications",
        11 => "ms-settings:sound",
        12 => "ms-settings:quiethours",
        13 => "ms-settings:family-group",
        14 => "ms-settings:about",
        15 => "ms-settings:easeofaccess",
        16 => "ms-settings:taskbar",
        18 => "ms-settings:search",
        19 => "ms-settings:privacy",
        20 => "ms-settings:display",
        21 => "ms-settings:personalization-background",
        22 => "ms-settings:lockscreen",
        23 => "ms-settings:lockscreen",
        24 => "ms-settings:signinoptions",
        25 => "ms-settings:otherusers",
        26 => "ms-settings:typing",
        27 => "ms-settings:devices-touchpad",
        28 => "ms-settings:devices-mouse",
        29 => "ms-settings:emailandaccounts",
        32 => "ms-settings:signinoptions",
        33 => "ms-settings:printers",
        34 => "ms-settings:taskbar",
        // Apple Account, Siri/Apple Intelligence, Wallet & Apple Pay, and Game Center
        // are Apple services, not Windows settings. Never fake their availability.
        _ => return None,
    })
}

/// Open the real Windows Settings page using the Windows Shell URI activation API.
pub fn open(page: usize) -> bool {
    let Some(target) = uri(page) else { return false };
    let verb: Vec<u16> = "open".encode_utf16().chain(std::iter::once(0)).collect();
    let target: Vec<u16> = target.encode_utf16().chain(std::iter::once(0)).collect();
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            target.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    result as *mut c_void as isize > 32
}

#[cfg(test)]
mod tests {
    use super::uri;

    #[test]
    fn supported_panes_have_real_windows_targets() {
        for page in [5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 32, 33, 34] {
            assert!(uri(page).is_some(), "missing Windows target for pane {page}");
            assert!(uri(page).unwrap().starts_with("ms-settings:"));
        }
    }

    #[test]
    fn apple_only_panes_stay_unavailable() {
        for page in [4, 17, 30, 31] {
            assert_eq!(uri(page), None, "Apple-only pane {page} must not be simulated");
        }
    }
}

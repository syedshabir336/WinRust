//! In-app macOS-style preference panes for Windows-backed WinRust.
use rust_glass::prelude::*;

struct Pane {
    intro: &'static str,
    group: &'static str,
    first: &'static str,
    second: &'static str,
    choices: [&'static str; 3],
    note: &'static str,
}

fn pane(page: usize) -> Option<Pane> {
    let (intro, group, first, second, choices, note) = match page {
        5 => ("Choose how this PC discovers and joins wireless networks.", "Wi-Fi", "Ask to join new networks", "Show Wi-Fi status in the menu bar", ["Automatic", "Ask", "Never"], "Network credentials and radio state are not changed by this visual preference pane."),
        6 => ("Manage nearby devices and how they appear to this PC.", "Bluetooth", "Show Bluetooth in the menu bar", "Notify when a new device is nearby", ["Discoverable", "Paired only", "Off"], "Pairing and radio power require a Windows device integration that is not enabled yet."),
        7 => ("Review connection preferences and network visibility.", "Network", "Show connection status", "Notify about new networks", ["Private", "Public", "Ask each time"], "These choices describe the WinRust presentation only; they do not alter the Windows network profile."),
        8 => ("Keep your VPN preferences together in one place.", "VPN", "Show VPN status in the menu bar", "Reconnect when the app starts", ["Automatic", "Manual", "Off"], "VPN profiles and credentials are not created or modified here."),
        9 => ("Tune the way WinRust presents battery and power information.", "Battery", "Show battery percentage", "Show low-power reminders", ["Automatic", "Always", "Never"], "Battery telemetry and power plans are not changed by this pane."),
        10 => ("Choose which app alerts should be surfaced in the WinRust experience.", "Notifications", "Show notification previews", "Play alert sounds", ["Always", "When unlocked", "Never"], "This controls the WinRust preference model, not Windows notification permissions."),
        11 => ("Set the sound presentation preferences for this desktop.", "Sound", "Show volume in the menu bar", "Show audio-device changes", ["Default", "Headphones", "Speakers"], "Audio routing and volume are not modified by these prototype controls."),
        12 => ("Create a quieter workspace by choosing when focus indicators appear.", "Focus", "Enable focus status", "Silence visual badges", ["Do Not Disturb", "Work", "Personal"], "Focus modes are presented locally; Windows Focus Assist is not changed."),
        13 => ("A family-friendly overview of time and app-use preferences.", "Screen Time", "Show daily usage summary", "Remind me to take a break", ["15 minutes", "30 minutes", "1 hour"], "Usage monitoring and parental controls are not active in this pane."),
        14 => ("Personalise general behaviour and the information shown by WinRust.", "General", "Check for WinRust updates", "Show feature tips", ["Automatic", "Manual", "Off"], "These are WinRust interface preferences, not Windows system policies."),
        15 => ("Adjust visual comfort and accessibility presentation.", "Accessibility", "Reduce motion in WinRust", "Increase interface contrast", ["Standard", "Enhanced", "Maximum"], "The options affect this app's presentation; they do not change Windows accessibility settings."),
        16 => ("Choose which quick controls are visible in the WinRust menu bar.", "Control Center", "Show Control Center icon", "Show status indicators", ["Expanded", "Compact", "Minimal"], "The menu bar preview uses these local preferences; hardware controls are not exposed here."),
        18 => ("Choose how search behaves in the WinRust interface.", "Spotlight", "Include app names in search", "Show recent searches", ["Top hits", "Applications", "Everything"], "This configures WinRust search presentation and does not index private Windows content."),
        19 => ("Review privacy-oriented interface preferences.", "Privacy & Security", "Hide sensitive previews", "Clear recent search suggestions", ["Balanced", "Private", "Strict"], "Windows permissions, firewall rules, and app access are not changed here."),
        20 => ("Choose how display information and layout hints appear.", "Displays", "Show display arrangement hints", "Remember window layout", ["Default", "Scaled", "More space"], "Resolution, refresh rate, and monitor arrangement are not modified by this pane."),
        21 => ("Personalise the desktop with wallpaper presentation options.", "Wallpaper", "Show wallpaper preview", "Rotate preview suggestions", ["Dynamic", "Light", "Dark"], "The current Windows wallpaper remains untouched; these options affect the WinRust preview only."),
        22 => ("Set the look of the screen saver preview.", "Screen Saver", "Show screen saver preview", "Show clock in preview", ["Flurry", "Classic", "None"], "This pane does not install or activate a Windows screen saver."),
        23 => ("Choose what the lock-screen preview should display.", "Lock Screen", "Show clock and date", "Show notification previews", ["Photo", "Slideshow", "Solid colour"], "Windows sign-in and lock-screen policy are not changed."),
        24 => ("Review sign-in related presentation and convenience options.", "Touch ID & Password", "Show sign-in help", "Suggest Windows Hello when available", ["Windows Hello", "Password", "Security key"], "Touch ID is Apple hardware; Windows Hello availability is not asserted or changed here."),
        25 => ("A local overview of people and profiles on this device.", "Users & Groups", "Show profile switcher", "Show account avatars", ["List", "Grid", "Compact"], "User accounts, passwords, and permissions are never edited by this prototype pane."),
        26 => ("Choose keyboard behaviour in the WinRust interface.", "Keyboard", "Show keyboard shortcuts in menus", "Enable key feedback hints", ["Default", "Fast", "Accessible"], "Keyboard layout and repeat-rate settings are not changed."),
        27 => ("Tune the way trackpad gestures are described in WinRust.", "Trackpad", "Show gesture hints", "Show tap-to-click help", ["Natural", "Standard", "Custom"], "Trackpad hardware settings are not modified by these controls."),
        28 => ("Choose mouse presentation and pointer hints.", "Mouse", "Show pointer location on request", "Show scroll-direction hint", ["Natural", "Standard", "Custom"], "Pointer speed, buttons, and hardware settings are not changed."),
        29 => ("Keep a simple overview of connected account types.", "Internet Accounts", "Show account status badges", "Show sync indicators", ["Mail", "Calendar", "Contacts"], "No account credentials are requested or stored by WinRust."),
        32 => ("A privacy-first landing page for password-related shortcuts.", "Passwords", "Show password safety tips", "Hide sensitive previews", ["On this device", "Cloud services", "Ask each time"], "WinRust does not store, sync, or reveal passwords."),
        33 => ("Choose how printer and scanner information appears.", "Printers & Scanners", "Show device status", "Show recently used printers", ["Default printer", "Last used", "Ask each time"], "Printer queues and device drivers are not changed by this visual pane."),
        34 => ("Customise the macOS-style menu bar shown by WinRust.", "Menu Bar", "Show date and time", "Show Wi-Fi and battery indicators", ["Full", "Compact", "Minimal"], "These options affect the WinRust menu-bar presentation only."),
        _ => return None,
    };
    Some(Pane { intro, group, first, second, choices, note })
}

/// Open the corresponding native Windows Settings page. These are real OS settings
/// pages; the macOS-style shell remains a WinRust window.
fn windows_settings_uri(page: usize) -> Option<&'static str> {
    Some(match page {
        5 => "ms-settings:network-wifi",
        6 => "ms-settings:bluetooth",
        7 => "ms-settings:network-status",
        8 => "ms-settings:network-vpn",
        9 => "ms-settings:batterysaver",
        10 => "ms-settings:notifications",
        11 => "ms-settings:sound",
        12 => "ms-settings:quiethours",
        14 => "ms-settings:windowsupdate",
        15 => "ms-settings:easeofaccess",
        16 => "ms-settings:taskbar",
        18 => "ms-settings:search",
        19 => "ms-settings:privacy",
        // Windows exposes brightness under System > Display (when the monitor supports it).
        20 => "ms-settings:display",
        21 => "ms-settings:personalization-background",
        22 => "ms-settings:lockscreen",
        23 => "ms-settings:lockscreen",
        24 => "ms-settings:signinoptions",
        25 => "ms-settings:otherusers",
        26 => "ms-settings:typing",
        27 => "ms-settings:devices-touchpad",
        28 => "ms-settings:mousetouchpad",
        29 => "ms-settings:emailandaccounts",
        32 => "ms-settings:signinoptions",
        33 => "ms-settings:printers",
        _ => return None,
    })
}

fn open_windows_settings(uri: &str) {
    // All URIs above are compile-time constants, not user-provided command text.
    let _ = std::process::Command::new("explorer.exe").arg(uri).spawn();
}

/// Show a native Windows Settings entry point instead of presenting fake toggles.
/// Windows owns the actual device controls and applies its own permission/elevation rules.
pub fn show(ui: &mut Ui, page: usize, _flags: &mut [bool; 70], _modes: &mut [usize; 35]) {
    let Some(p) = pane(page) else { return };
    ui.caption(p.intro);
    ui.space(10.0);
    section(ui, "Windows system controls", |ui| {
        ui.caption("These controls are managed by Windows. Open the matching Windows Settings page to view or change the real device and system preferences.");
        ui.space(6.0);
        let label = match page {
            5 => "Open Wi-Fi settings",
            6 => "Open Bluetooth settings",
            7 => "Open Network settings",
            8 => "Open VPN settings",
            9 => "Open Battery and power settings",
            10 => "Open Notification settings",
            11 => "Open Sound settings",
            12 => "Open Focus settings",
            15 => "Open Accessibility settings",
            20 => "Open Display and brightness settings",
            21 => "Open Wallpaper settings",
            26 => "Open Keyboard settings",
            27 => "Open Touchpad settings",
            28 => "Open Mouse settings",
            33 => "Open Printers and scanners",
            _ => "Open Windows Settings",
        };
        if let Some(uri) = windows_settings_uri(page) {
            if ui.link(label).clicked() {
                open_windows_settings(uri);
            }
        } else {
            ui.caption("This category has no direct Windows Settings destination; it remains an informational WinRust page.");
        }
        if page == 20 {
            ui.caption("Brightness controls appear here when Windows detects a supported built-in display or compatible monitor. External monitor support depends on its hardware.");
        }
        if page == 5 {
            ui.caption("Wi-Fi on/off, available networks, connection and saved network options are managed by Windows.");
        }
        if page == 6 {
            ui.caption("Bluetooth radio state, pairing and connected devices are managed by Windows.");
        }
        if page == 11 {
            ui.caption("Master volume, output devices, input devices and per-app volume are managed by Windows.");
        }
    });
    ui.space(8.0);
    section(ui, "About these controls", |ui| {
        ui.caption("WinRust opens the native Windows Settings page. Changes are applied by Windows, not stored as simulated WinRust preferences.");
        ui.caption("Some settings pages and brightness controls depend on the Windows version, hardware and device permissions.");
    });
}

#[cfg(test)]
mod tests {
    use super::pane;

    #[test]
    fn every_cross_platform_category_has_its_own_pane() {
        for page in [5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 32, 33, 34] {
            assert!(pane(page).is_some(), "missing in-app pane for category {page}");
        }
    }

    #[test]
    fn apple_service_categories_are_not_faked_as_windows_features() {
        for page in [4, 17, 30, 31] {
            assert!(pane(page).is_none(), "Apple-only category {page} must remain unavailable");
        }
    }
}

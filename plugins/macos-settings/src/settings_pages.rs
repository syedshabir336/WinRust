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
        9 => ("Tune the way WinRust presents battery and power information.", "Battery", "Show battery percentage", "Show low-power reminders", ["Automatic", "Always", "Never"], "Battery telemetry is read-only; power plans and display/sleep timeouts are changed through Windows power APIs."),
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

/// Live device controls. Values are read from Windows on every frame; a change is sent
/// back through the matching Windows API rather than kept in the prototype flag arrays.
pub fn show(ui: &mut Ui, page: usize, _flags: &mut [bool; 70], _modes: &mut [usize; 35]) {
    let Some(p) = pane(page) else { return };
    ui.caption(p.intro);
    ui.space(10.0);
    match page {
        5 => {
            section(ui, "Wi-Fi", |ui| {
                match crate::system_controls::wifi_radio() {
                    Some((enabled, hardware)) => {
                        let mut on = enabled;
                        SettingsRow::new("Wi-Fi").icon(Icon::Wifi, Color::BLUE).show(ui, |ui| {
                            ui.add(Toggle::new(&mut on));
                        });
                        if on != enabled {
                            std::thread::spawn(move || {
                                let _ = crate::system_controls::set_radio(windows::Devices::Radios::RadioKind::WiFi, on);
                            });
                        }
                        if !hardware { ui.caption("The Wi-Fi hardware switch is off."); }
                    }
                    None => { ui.caption("No WLAN adapter is available, or Windows WLAN AutoConfig is unavailable."); }
                }
                ui.space(8.0);
                SettingsRow::new("Available networks").icon(Icon::Wifi, Color::BLUE).show(ui, |ui| {
                    if ui.link("Scan").clicked() {
                        let _ = crate::system_controls::wifi_scan();
                    }
                });
                let networks = crate::system_controls::wifi_networks();
                if networks.is_empty() {
                    ui.caption("No networks are currently visible. Check that Wi-Fi is enabled and location access permits network scanning.");
                } else {
                    let mut action_result: Option<&str> = None;
                    for (name, signal, connected) in networks.iter().take(12) {
                        ui.horizontal(|ui| {
                            ui.secondary(&if *connected { format!("✓  {name}") } else { name.clone() });
                            ui.secondary(&format!("{signal}%"));
                            if *connected {
                                if ui.link("Disconnect").clicked() {
                                    action_result = Some(if crate::system_controls::wifi_disconnect() { "Disconnected." } else { "Windows could not disconnect this adapter." });
                                }
                            } else if ui.link("Connect").clicked() {
                                action_result = Some(if crate::system_controls::wifi_connect_saved(name) { "Connecting to the saved network…" } else { "No saved profile for this network, or Windows refused the connection." });
                            }
                        });
                    }
                    if let Some(message) = action_result { ui.caption(message); }
                }
                ui.caption("Network discovery, saved-profile connection and disconnect use the Windows WLAN API. New networks that need a password are not yet supported in this pane.");
            });
        }
        6 => {
            section(ui, "Bluetooth", |ui| {
                match crate::system_controls::radio_state(windows::Devices::Radios::RadioKind::Bluetooth) {
                    Some(enabled) => {
                        let mut on = enabled;
                        SettingsRow::new("Bluetooth").icon(Icon::Bluetooth, Color::INDIGO).show(ui, |ui| {
                            ui.add(Toggle::new(&mut on));
                        });
                        if on != enabled {
                            std::thread::spawn(move || {
                                let _ = crate::system_controls::set_radio(windows::Devices::Radios::RadioKind::Bluetooth, on);
                            });
                        }
                    }
                    None => { ui.caption("No Bluetooth radio was detected."); },
                }
                ui.caption("The switch changes the actual Windows Bluetooth radio. Device discovery and pairing are not yet exposed here.");
            });
        }
        9 => {
            section(ui, "Battery", |ui| {
                match crate::system_controls::battery() {
                    Some((percent, plugged, present)) if present => {
                        SettingsRow::new("Battery level").icon(Icon::Battery, Color::GREEN).show(ui, |ui| {
                            ui.heading(&format!("{percent}%"));
                        });
                        SettingsRow::new("Power source").icon(Icon::BatteryCharging, Color::TEAL).show(ui, |ui| {
                            ui.secondary(if plugged { "AC adapter" } else { "Battery" });
                        });
                    }
                    Some(_) => { ui.caption("Windows reports that this PC has no battery."); },
                    None => { ui.caption("Windows could not read battery status."); },
                }
            });
            section(ui, "Power mode", |ui| {
                let (plans, active) = crate::system_controls::power_plans();
                if plans.is_empty() {
                    ui.caption("Windows did not return any configurable power plans.");
                } else if let Some(active) = active {
                    let labels: Vec<&str> = plans.iter().map(String::as_str).collect();
                    let mut selected = active.min(labels.len() - 1);
                    SettingsRow::new("Active Windows power plan").icon(Icon::Settings, Color::ORANGE).show(ui, |ui| {
                        ui.secondary(&plans[selected]);
                    });
                    let before = selected;
                    ui.add(Segmented::new(&mut selected, &labels).fit());
                    if selected != before && !crate::system_controls::set_power_plan(selected) {
                        ui.caption("Windows could not activate the selected power plan. Check device policy and permissions.");
                    }
                    ui.caption("Changes are applied to the active Windows power scheme using PowrProf. Battery and plugged-in policies remain managed by Windows.");
                } else {
                    ui.caption("Windows power plans are available, but the active plan could not be identified.");
                }
            });
            section(ui, "Display & sleep", |ui| {
                for (kind, title) in [
                    (crate::system_controls::PowerTimeout::Display, "Turn display off after"),
                    (crate::system_controls::PowerTimeout::Sleep, "Put device to sleep after"),
                ] {
                    SettingsRow::new(title).icon(
                        if matches!(kind, crate::system_controls::PowerTimeout::Display) { Icon::Monitor } else { Icon::Moon },
                        if matches!(kind, crate::system_controls::PowerTimeout::Display) { Color::BLUE } else { Color::PURPLE },
                    ).show(ui, |ui| {
                        ui.caption(if matches!(kind, crate::system_controls::PowerTimeout::Display) { "Display idle timeout" } else { "System idle timeout" });
                    });
                    let (labels, current) = crate::system_controls::power_timeout_choices(kind);
                    if let Some(current) = current {
                        let mut selected = current;
                        let before = selected;
                        ui.add(Segmented::new(&mut selected, &labels).fit());
                        if selected != before && !crate::system_controls::set_power_timeout(kind, selected) {
                            ui.caption("Windows could not save this timeout. The active power plan or device policy may restrict changes.");
                        }
                    } else {
                        ui.caption("Windows could not read this setting, or it uses a custom timeout not represented here.");
                    }
                    ui.space(6.0);
                }
                ui.caption("These controls update the active Windows power plan for the current power source (AC or battery). The other power-source setting is preserved.");
            });
        }
        11 => {
            section(ui, "Sound", |ui| {
                match crate::system_controls::volume() {
                    Some(value) => {
                        SettingsRow::new("Output volume").icon(Icon::Volume, Color::BLUE).show(ui, |ui| {
                            ui.secondary(&format!("{}%", (value * 100.0).round() as u32));
                        });
                        let mut level = ((value * 4.0).round() as usize).min(4);
                        let before = level;
                        ui.add(Segmented::new(&mut level, &["0%", "25%", "50%", "75%", "100%"]).fit());
                        if level != before {
                            let _ = crate::system_controls::set_volume(level as f32 / 4.0);
                        }
                    }
                    None => { ui.caption("No active default audio output device was found."); },
                }
                if let Some(muted) = crate::system_controls::muted() {
                    let mut on = muted;
                    SettingsRow::new("Mute output").icon(Icon::VolumeX, Color::PURPLE).show(ui, |ui| {
                        ui.add(Toggle::new(&mut on));
                    });
                    if on != muted { let _ = crate::system_controls::set_muted(on); }
                }
                ui.caption("Volume and mute are applied to the current Windows default output device using Core Audio.");
            });
        }
        20 => {
            section(ui, "Display brightness", |ui| {
                match crate::system_controls::brightness() {
                    Some((min, current, max)) if max > min => {
                        let percent = ((current - min) * 100 / (max - min)).min(100);
                        SettingsRow::new("Brightness").icon(Icon::Sun, Color::ORANGE).show(ui, |ui| {
                            ui.secondary(&format!("{percent}%"));
                        });
                        let mut level = ((percent + 12) / 25).min(4) as usize;
                        let before = level;
                        ui.add(Segmented::new(&mut level, &["0%", "25%", "50%", "75%", "100%"]).fit());
                        if level != before {
                            let _ = crate::system_controls::set_brightness(level as u32 * 25);
                        }
                    }
                    _ => { ui.caption("No DDC/CI brightness control was detected. Many built-in laptop panels require the Windows WMI brightness interface, which is not yet supported here; external monitors must support DDC/CI."); },
                }
                ui.caption("Brightness changes are sent directly to compatible physical monitors through the Windows monitor API.");
            });
        }
        _ => {
            section(ui, p.group, |ui| {
                ui.caption("This category is not connected to a Windows device API yet. No simulated toggle is shown.");
                ui.caption("The in-app control will appear when its native Windows integration is implemented.");
            });
        }
    }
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

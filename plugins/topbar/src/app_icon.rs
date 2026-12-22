//! The app-icon size rule, kept free of Windows calls so it can be tested on any host.
//!
//! Two settings decide it: the bar size (small / normal / large / very small) and the app-icon size
//! (Auto, or 16 / 20 / 24 / 28 / 32 px). Auto follows Explorer: 16 / 24 / 32 px with the
//! bar size. The general "Icons" percentage scales status symbols and automatic button icons.
//! Applying it to app icons on top of Auto made the default 48 px
//! bar draw 14 px app icons (#490).

/// The app-icon sizes the settings offer, logical px; anything else in the file reads as the nearest one.
pub const APP_ICON_SIZES: [u32; 5] = [16, 20, 24, 28, 32];

/// What Auto draws: Explorer's icon for each bar size (small / normal / large / very small).
const AUTO: [i32; 4] = [16, 24, 32, 16];

/// The nearest offered size to `v` (a tie keeps the smaller one: 30 -> 28).
pub fn nearest(v: u32) -> i32 {
    APP_ICON_SIZES
        .iter()
        .copied()
        .min_by_key(|&s| s.abs_diff(v))
        .unwrap_or(24) as i32
}

/// The app icon's size in logical px, before the display scale: follows the bar size when
/// `setting` is 0 (Auto), else the chosen size rounded to the nearest one offered.
/// `icons_pct` is the general "Icons" percentage; see the module comment for why Auto ignores it.
pub fn logical(bar_size: u8, icons_pct: u8, setting: u32) -> i32 {
    let _ = icons_pct; // the general "Icons" percentage is for the bar's other symbols, not the app icon
    match setting {
        0 => AUTO[bar_size as usize % AUTO.len()],
        px => nearest(px),
    }
}

/// The fixed taskbar button size includes Start, shortcuts and power. Keep a logical pixel
/// free on either side when the bar compresses its buttons.
pub fn navigation_px(setting: u32, scale: f32, slot: i32) -> Option<i32> {
    if !APP_ICON_SIZES.contains(&setting) { return None; }
    let margin = (scale as i32).max(1);
    Some(((setting as f32 * scale).round() as i32).min(slot - 2 * margin).max(1))
}

/// The requested width includes the gap between the two tiles.
pub fn start_tile(px: Option<i32>, gap: i32, original: i32) -> i32 {
    px.map_or(original, |width| (width / 2 - gap).max(1))
}


/// The macOS Dock's hover magnification. `progress` is the eased hover amount (0..1);
/// `near` includes the hovered cell and its immediate neighbours. The fixed cell width remains
/// the hit target, so magnification cannot make adjacent buttons steal one another's clicks.
/// A stronger lift on the hovered icon and a softer response from its neighbours give the Dock
/// the more pronounced, fluid focus effect of the macOS 26 design.
pub fn dock_magnified(base: f32, cell: i32, hovered: bool, near: bool, progress: f32) -> f32 {
    if !near { return base; }
    let gain = if hovered { 0.38 } else { 0.16 };
    let cap = (cell - 4).max(8) as f32;
    (base * (1.0 + gain * progress.clamp(0.0, 1.0))).min(cap).round()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dock_magnification_is_eased_local_and_stays_inside_its_hit_cell() {
        assert_eq!(dock_magnified(40.0, 58, true, true, 0.0), 40.0);
        assert_eq!(dock_magnified(40.0, 58, true, true, 1.0), 54.0);
        assert_eq!(dock_magnified(40.0, 58, false, true, 1.0), 46.0);
        assert_eq!(dock_magnified(40.0, 58, false, false, 1.0), 40.0);
        assert_eq!(dock_magnified(80.0, 58, true, true, 1.0), 54.0);
        assert_eq!(dock_magnified(40.0, 58, true, true, 2.0), 54.0);
    }

    #[test]
    fn navigation_icons_keep_auto_and_invalid_values_on_the_original_path() {
        for setting in [0, 1, 15, 21, 33, u32::MAX] {
            assert_eq!(navigation_px(setting, 1.0, 56), None);
        }
    }

    #[test]
    fn navigation_icons_scale_once_and_leave_room_in_crowded_buttons() {
        for size in APP_ICON_SIZES {
            assert_eq!(navigation_px(size, 1.0, 56), Some(size as i32));
        }
        assert_eq!(navigation_px(24, 1.25, 70), Some(30));
        assert_eq!(navigation_px(24, 2.0, 112), Some(48));
        assert_eq!(navigation_px(32, 1.0, 16), Some(14));
        assert_eq!(navigation_px(32, 1.0, 0), Some(1));
        assert_eq!(start_tile(Some(24), 1, 6), 11);
        assert_eq!(start_tile(Some(48), 2, 12), 22);
        assert_eq!(start_tile(None, 1, 6), 6);
        assert_eq!(start_tile(Some(1), 1, 6), 1);
    }

    #[test]
    fn auto_follows_the_bar_size_not_the_icon_percentage() {
        // a normal bar draws Explorer's 24 px icon whatever the "Icons" percentage says
        assert_eq!(logical(1, 60, 0), 24);
        assert_eq!(logical(1, 100, 0), 24);
        assert_eq!(logical(0, 60, 0), 16);
        assert_eq!(logical(2, 60, 0), 32);
        assert_eq!(logical(3, 60, 0), 16); // very small: the small bar's icon
    }

    #[test]
    fn a_chosen_size_is_used_as_offered() {
        assert_eq!(logical(1, 60, 16), 16);
        assert_eq!(logical(1, 60, 24), 24);
        assert_eq!(logical(1, 60, 32), 32);
        assert_eq!(logical(1, 60, 21), 20); // nearest
        assert_eq!(logical(1, 60, 30), 28); // a tie keeps the first
        assert_eq!(logical(1, 60, 99), 32);
    }
}

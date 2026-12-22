// The macOS menu bar. Kept separate from the dock: it is a non-activating topmost window
// on the dock's monitor, and only exists visually while the Mac style is selected.
use super::*;

static WINDOW: AtomicIsize = AtomicIsize::new(0);
static RESERVED: AtomicBool = AtomicBool::new(false);
const HEIGHT: i32 = 28;
const MENU_APP: u32 = 1;
const MENU_FILE: u32 = 2;
const MENU_EDIT: u32 = 3;
const MENU_VIEW: u32 = 4;
const MENU_WINDOW: u32 = 5;
const MENU_HELP: u32 = 6;

fn height() -> i32 { (HEIGHT as f32 * super::display_scale()).round().max(22.0) as i32 }

unsafe fn place(hwnd: HWND) {
    let [left, top, right, _] = barmon::rect();
    SetWindowPos(hwnd, HWND_TOPMOST, left, top, right - left, height(), SWP_NOACTIVATE | SWP_SHOWWINDOW);
}

// Reserve a real top-edge appbar strip while the Mac menu is enabled. A topmost
// overlay alone paints over maximized apps (including Chrome's tab/title area).
unsafe fn reserve_top(hwnd: HWND) {
    let mut ab: APPBARDATA = zeroed();
    ab.cbSize = size_of::<APPBARDATA>() as u32;
    ab.hWnd = hwnd;
    if !RESERVED.swap(true, Relaxed) {
        SHAppBarMessage(ABM_NEW, &mut ab);
    }
    let [left, top, right, _] = barmon::rect();
    ab.uEdge = ABE_TOP;
    ab.rc = RECT { left, top, right, bottom: top + height() };
    SHAppBarMessage(ABM_QUERYPOS, &mut ab);
    ab.rc.bottom = ab.rc.top + height();
    SHAppBarMessage(ABM_SETPOS, &mut ab);
}

unsafe fn release_top(hwnd: HWND) {
    if RESERVED.swap(false, Relaxed) {
        let mut ab: APPBARDATA = zeroed();
        ab.cbSize = size_of::<APPBARDATA>() as u32;
        ab.hWnd = hwnd;
        SHAppBarMessage(ABM_REMOVE, &mut ab);
    }
}

unsafe fn sync(hwnd: HWND) {
    if !mac_dock() {
        release_top(hwnd);
        if IsWindowVisible(hwnd) != 0 { ShowWindow(hwnd, SW_HIDE); }
        return;
    }
    // Normal maximized windows stay below the reserved menu strip. True fullscreen
    // releases that reservation and reveals the menu only at the top screen edge.
    if fullscreen_now(hwnd) {
        release_top(hwnd);
        let [_, top, _, _] = barmon::rect();
        let mut pt: POINT = zeroed();
        GetCursorPos(&mut pt);
        if pt.y <= top + height() {
            place(hwnd);
            if IsWindowVisible(hwnd) == 0 { ShowWindow(hwnd, SW_SHOWNOACTIVATE); }
        } else if IsWindowVisible(hwnd) != 0 {
            ShowWindow(hwnd, SW_HIDE);
        }
    } else {
        reserve_top(hwnd);
        place(hwnd);
        if IsWindowVisible(hwnd) == 0 { ShowWindow(hwnd, SW_SHOWNOACTIVATE); }
    }
}

unsafe fn label(dc: HDC, value: &str, x: i32, width: i32, color: COLORREF, font: HFONT) {
    let old = SelectObject(dc, font);
    SetTextColor(dc, color);
    SetBkMode(dc, TRANSPARENT as i32);
    let mut r = RECT { left: x, top: 0, right: x + width, bottom: height() };
    let text = wide(value);
    DrawTextW(dc, text.as_ptr(), -1, &mut r, DT_SINGLELINE | DT_VCENTER | DT_LEFT | DT_NOPREFIX);
    SelectObject(dc, old);
}

unsafe fn active_app_name() -> String {
    let foreground = GetForegroundWindow();
    if foreground.is_null() || foreground == WINDOW.load(Relaxed) as HWND { return "WinRust".to_string(); }
    let mut class = [0u16; 128];
    let n = GetClassNameW(foreground, class.as_mut_ptr(), class.len() as i32).max(0) as usize;
    if String::from_utf16_lossy(&class[..n]) == "RustExplorer" { return "Finder".to_string(); }
    let mut title = [0u16; 256];
    let n = GetWindowTextW(foreground, title.as_mut_ptr(), title.len() as i32).max(0) as usize;
    let name = String::from_utf16_lossy(&title[..n]).trim().to_string();
    if name.is_empty() { "WinRust".to_string() } else { name.chars().take(22).collect() }
}

unsafe fn paint(hwnd: HWND) {
    let mut ps: PAINTSTRUCT = zeroed();
    let dc = BeginPaint(hwnd, &mut ps);
    let mut r: RECT = zeroed();
    GetClientRect(hwnd, &mut r);
    let p = pal();
    let bg = CreateSolidBrush(p.bg);
    FillRect(dc, &r, bg);
    DeleteObject(bg);
    let scale = super::display_scale();
    let font = CreateFontW(
        -(13.0 * scale).round() as i32, 0, 0, 0, FW_NORMAL as i32, 0, 0, 0,
        DEFAULT_CHARSET as u32, OUT_DEFAULT_PRECIS as u32, CLIP_DEFAULT_PRECIS as u32,
        CLEARTYPE_QUALITY as u32, (DEFAULT_PITCH | FF_DONTCARE) as u32, wide("Segoe UI Variable").as_ptr()
    );
    let text_color = p.text;
    let dim = p.dim;
    let h = height();
    // A compact Apple-like application menu, with a heavier app name and generous spacing.
    label(dc, "◉", 14, 24, text_color, font);
    let app_name = active_app_name();
    label(dc, &app_name, 42, 78, text_color, font);
    label(dc, "File", 126, 40, text_color, font);
    label(dc, "Edit", 174, 40, text_color, font);
    label(dc, "View", 222, 42, text_color, font);
    label(dc, "Window", 272, 64, text_color, font);
    label(dc, "Help", 344, 44, text_color, font);
    // macOS 26-inspired menu extras: separate Wi-Fi and battery indicators plus Control Center.
    let mut st: SYSTEMTIME = zeroed();
    GetLocalTime(&mut st);
    let clock = format!("{:02}:{:02}", st.wHour, st.wMinute);
    let date = format!("{:02}/{:02}/{:04}", st.wDay, st.wMonth, st.wYear);
    let right = r.right;
    let cc_left = right - 62;
    let cc_rect = RECT { left: cc_left, top: 4, right: right - 8, bottom: h - 4 };
    let cc_brush = CreateSolidBrush(mix(p.accent, p.bg, 0.78));
    let cc_region = CreateRoundRectRgn(cc_rect.left, cc_rect.top, cc_rect.right, cc_rect.bottom, 12, 12);
    FillRgn(dc, cc_region, cc_brush);
    DeleteObject(cc_region);
    DeleteObject(cc_brush);
    // Three grouped slider marks are the Control Center affordance.
    label(dc, "☷", cc_left + 7, 42, text_color, font);
    label(dc, &clock, right - 126, 48, text_color, font);
    label(dc, &date, right - 210, 76, dim, font);
    net_icon(dc, right - 238, h / 2, icon_sc(15), font);
    let (battery, on_ac) = BAT.get();
    let battery_label = if battery >= 0 {
        format!("▰ {}{}%", if on_ac { "⚡ " } else { "" }, battery)
    } else {
        "▰".to_string()
    };
    let battery_color = if battery >= 0 && battery <= 15 { BAD } else { text_color };
    label(dc, &battery_label, right - 318, 68, battery_color, font);
    DeleteObject(font);
    EndPaint(hwnd, &ps);
    let _ = h;
}

unsafe fn open_macos_settings() {
    let Some(exe) = std::env::current_exe().ok().map(|p| p.with_file_name("macos-settings.exe")).filter(|p| p.exists()) else {
        MessageBoxW(WINDOW.load(Relaxed) as HWND, wide("macos-settings.exe was not found beside WinRust. Reinstall WinRust to restore the macOS Settings app.").as_ptr(), wide("System Settings").as_ptr(), MB_OK | MB_ICONWARNING);
        return;
    };
    let _ = winrust_common::launch::executable_args(&exe, &[]);
}

// Send a shortcut to the application active before the flyout opened.
unsafe fn send_app_key(target: HWND, key: u8, control: bool, shift: bool) {
    if target.is_null() || IsWindow(target) == 0 { return; }
    SetForegroundWindow(target);
    if control { keybd_event(VK_CONTROL as u8, 0, 0, 0); }
    if shift { keybd_event(VK_SHIFT as u8, 0, 0, 0); }
    keybd_event(key, 0, 0, 0);
    keybd_event(key, 0, KEYEVENTF_KEYUP, 0);
    if shift { keybd_event(VK_SHIFT as u8, 0, KEYEVENTF_KEYUP, 0); }
    if control { keybd_event(VK_CONTROL as u8, 0, KEYEVENTF_KEYUP, 0); }
}

unsafe fn is_finder_window(hwnd: HWND) -> bool {
    if hwnd.is_null() || IsWindow(hwnd) == 0 { return false; }
    let mut class = [0u16; 128];
    let n = GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32).max(0) as usize;
    String::from_utf16_lossy(&class[..n]) == "RustExplorer"
}

unsafe fn open_finder(path: Option<&str>) {
    let Some(exe) = std::env::current_exe().ok().map(|p| p.with_file_name("rust-explorer.exe")).filter(|p| p.exists()) else {
        let _ = Command::new("explorer.exe").spawn();
        return;
    };
    let mut cmd = Command::new(exe);
    if let Some(path) = path { cmd.arg(path); }
    let _ = cmd.spawn();
}

unsafe fn show_menu(_hwnd: HWND, which: u32) {
    use fly::MItem;
    let edit_target = GetForegroundWindow();
    let finder = is_finder_window(edit_target);
    let (labels, action_ids): (Vec<&str>, Vec<u32>) = if finder {
        match which {
            MENU_APP => (vec!["About Finder", "New Finder Window"], vec![101, 113]),
            MENU_FILE => (vec!["New Tab", "New Folder", "Close Tab", "", "Open Downloads"], vec![114, 115, 116, 0, 104]),
            MENU_EDIT => (vec!["Undo", "Redo", "", "Cut", "Copy", "Paste", "Delete", "Select All"], vec![107, 117, 108, 109, 110, 111, 112, 118]),
            MENU_VIEW => (vec!["Refresh", "Show Hidden Files", "Toggle Thumbnail View"], vec![119, 120, 121]),
            MENU_WINDOW => (vec!["New Finder Window", "Close Tab"], vec![113, 116]),
            _ => (vec!["Finder Help"], vec![101]),
        }
    } else {
        match which {
            MENU_APP => (vec!["About WinRust", "System Settings…", "", "Open File Explorer"], vec![101, 102, 0, 103]),
            MENU_FILE => (vec!["New Explorer Window", "Open Downloads"], vec![103, 104]),
            MENU_EDIT => (vec!["Undo", "Cut", "Copy", "Paste", "Delete", "Select All"], vec![107, 108, 109, 110, 111, 112]),
            MENU_VIEW => (vec!["Show Desktop", "Appearance Settings…"], vec![105, 102]),
            MENU_WINDOW => (vec!["Minimize All", "Show Desktop"], vec![106, 105]),
            _ => (vec!["About WinRust", "System Settings…"], vec![101, 102]),
        }
    };
    let items = labels.iter().map(|label| {
        if label.is_empty() { MItem::new("").sep() } else { MItem::new(*label) }
    }).collect();
    let mut pt: POINT = zeroed();
    GetCursorPos(&mut pt);
    fly::menu(pt.x, None, items, move |index| {
        let Some(id) = action_ids.get(index).copied() else { return };
        unsafe {
            match id {
                101 => { MessageBoxW(WINDOW.load(Relaxed) as HWND, wide("WinRust brings a macOS-inspired desktop experience to Windows.").as_ptr(), wide("About WinRust").as_ptr(), MB_OK | MB_ICONINFORMATION); }
                102 => open_macos_settings(),
                103 | 113 => open_finder(None),
                104 => { let path = std::env::var("USERPROFILE").unwrap_or_default() + "\\Downloads"; if finder { open_finder(Some(&path)); } else { let _ = Command::new("explorer.exe").arg(path).spawn(); } }
                105 | 106 => { winrust_common::desktop::toggle(); }
                107 => send_app_key(edit_target, b'Z', true, false),
                108 => send_app_key(edit_target, b'X', true, false),
                109 => send_app_key(edit_target, b'C', true, false),
                110 => send_app_key(edit_target, b'V', true, false),
                111 => send_app_key(edit_target, 0x2E, false, false),
                112 | 118 => send_app_key(edit_target, b'A', true, false),
                114 => send_app_key(edit_target, b'T', true, false),
                115 => send_app_key(edit_target, b'N', true, true),
                116 => send_app_key(edit_target, b'W', true, false),
                117 => send_app_key(edit_target, b'Y', true, false),
                119 => send_app_key(edit_target, 0x74, false, false), // F5
                120 => send_app_key(edit_target, b'H', true, false),
                121 => send_app_key(edit_target, b'M', true, false),
                _ => {}
            }
        }
    });
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => { paint(hwnd); 0 }
        WM_ERASEBKGND => 1,
        WM_TIMER => { sync(hwnd); InvalidateRect(hwnd, null(), 0); 0 }
        WM_LBUTTONUP => {
            let x = (lp & 0xFFFF) as i16 as i32;
            let mut r: RECT = zeroed();
            GetClientRect(hwnd, &mut r);
            if x >= r.right - 66 {
                fly::toggle(fly::Kind::Quick); // macOS 26-style Control Center
            } else if x >= r.right - 260 && x < r.right - 220 {
                fly::toggle(fly::Kind::Wifi);
            } else if x >= r.right - 326 && x < r.right - 260 {
                fly::toggle(fly::Kind::Quick); // battery and power controls
            } else {
                let which = if x < 116 { MENU_APP } else if x < 166 { MENU_FILE } else if x < 214 { MENU_EDIT } else if x < 264 { MENU_VIEW } else if x < 336 { MENU_WINDOW } else if x < 400 { MENU_HELP } else { 0 };
                if which != 0 { show_menu(hwnd, which); }
            }
            0
        }
        WM_DPICHANGED => { sync(hwnd); InvalidateRect(hwnd, null(), 0); 0 }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

pub(crate) unsafe fn init(instance: HINSTANCE) {
    let class = wide("winrust_macos_menu_bar");
    RegisterClassW(&WNDCLASSW {
        lpfnWndProc: Some(wndproc),
        hInstance: instance,
        hCursor: LoadCursorW(null_mut(), IDC_ARROW),
        lpszClassName: class.as_ptr(),
        ..zeroed()
    });
    let [left, top, right, _] = barmon::rect();
    let hwnd = CreateWindowExW(
        WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_LAYERED,
        class.as_ptr(), null(), WS_POPUP, left, top, right - left, height(),
        null_mut(), null_mut(), instance, null()
    );
    if hwnd.is_null() { return; }
    SetLayeredWindowAttributes(hwnd, 0, 238, LWA_ALPHA);
    WINDOW.store(hwnd as isize, Relaxed);
    sync(hwnd);
    SetTimer(hwnd, 1, 100, None); // poll the fullscreen reveal edge responsively
}

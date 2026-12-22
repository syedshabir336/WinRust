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
    if mac_dock() {
        reserve_top(hwnd);
        place(hwnd);
        if IsWindowVisible(hwnd) == 0 { ShowWindow(hwnd, SW_SHOWNOACTIVATE); }
    } else {
        release_top(hwnd);
        if IsWindowVisible(hwnd) != 0 { ShowWindow(hwnd, SW_HIDE); }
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
    label(dc, "WinRust", 42, 72, text_color, font);
    label(dc, "File", 126, 40, text_color, font);
    label(dc, "Edit", 174, 40, text_color, font);
    label(dc, "View", 222, 42, text_color, font);
    label(dc, "Window", 272, 64, text_color, font);
    label(dc, "Help", 344, 44, text_color, font);
    // Right-side status cluster: date/time and compact connectivity/power glyphs.
    let mut st: SYSTEMTIME = zeroed();
    GetLocalTime(&mut st);
    let clock = format!("{:02}:{:02}", st.wHour, st.wMinute);
    let date = format!("{:02}/{:02}/{:04}", st.wDay, st.wMonth, st.wYear);
    let right = r.right;
    label(dc, &clock, right - 64, 50, text_color, font);
    label(dc, &date, right - 148, 76, dim, font);
    label(dc, "⌁  ◖", right - 202, 48, text_color, font);
    DeleteObject(font);
    EndPaint(hwnd, &ps);
    let _ = h;
}

unsafe fn show_menu(hwnd: HWND, which: u32) {
    let menu = CreatePopupMenu();
    if menu.is_null() { return; }
    match which {
        MENU_APP => {
            AppendMenuW(menu, MF_STRING, 101, wide("About WinRust").as_ptr());
            AppendMenuW(menu, MF_STRING, 102, wide("System Settings…").as_ptr());
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
            AppendMenuW(menu, MF_STRING, 103, wide("Open File Explorer").as_ptr());
        }
        MENU_FILE => {
            AppendMenuW(menu, MF_STRING, 103, wide("New Explorer Window").as_ptr());
            AppendMenuW(menu, MF_STRING, 104, wide("Open Downloads").as_ptr());
        }
        MENU_EDIT => {
            AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, wide("Undo").as_ptr());
            AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, wide("Cut").as_ptr());
            AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, wide("Copy").as_ptr());
            AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, wide("Paste").as_ptr());
        }
        MENU_VIEW => {
            AppendMenuW(menu, MF_STRING, 105, wide("Show Desktop").as_ptr());
            AppendMenuW(menu, MF_STRING, 102, wide("Appearance Settings…").as_ptr());
        }
        MENU_WINDOW => {
            AppendMenuW(menu, MF_STRING, 106, wide("Minimize All").as_ptr());
            AppendMenuW(menu, MF_STRING, 105, wide("Show Desktop").as_ptr());
        }
        _ => {
            AppendMenuW(menu, MF_STRING, 101, wide("About WinRust").as_ptr());
            AppendMenuW(menu, MF_STRING, 102, wide("System Settings…").as_ptr());
        }
    }
    let mut pt: POINT = zeroed();
    GetCursorPos(&mut pt);
    let chosen = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_LEFTALIGN | TPM_TOPALIGN, pt.x, pt.y, 0, hwnd, null());
    DestroyMenu(menu);
    match chosen {
        101 => { MessageBoxW(hwnd, wide("WinRust brings a macOS-inspired desktop experience to Windows.").as_ptr(), wide("About WinRust").as_ptr(), MB_OK | MB_ICONINFORMATION); }
        102 => { let _ = Command::new("cmd").args(["/C", "start", "", "ms-settings:"]).creation_flags(0x08000000).spawn(); }
        103 => { let _ = Command::new("explorer.exe").spawn(); }
        104 => { let path = std::env::var("USERPROFILE").unwrap_or_default() + "\\Downloads"; let _ = Command::new("explorer.exe").arg(path).spawn(); }
        105 => { let (down, up) = winrust_common::desktop::toggle_report(); let _ = (down, up); }
        106 => { let mut w = GetTopWindow(null_mut()); while !w.is_null() { let next = GetWindow(w, GW_HWNDNEXT); if w != hwnd && IsWindowVisible(w) != 0 && IsIconic(w) == 0 { ShowWindow(w, SW_MINIMIZE); } w = next; } }
        _ => {}
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => { paint(hwnd); 0 }
        WM_ERASEBKGND => 1,
        WM_TIMER => { sync(hwnd); InvalidateRect(hwnd, null(), 0); 0 }
        WM_LBUTTONUP => {
            let x = (lp & 0xFFFF) as i16 as i32;
            let which = if x < 116 { MENU_APP } else if x < 166 { MENU_FILE } else if x < 214 { MENU_EDIT } else if x < 264 { MENU_VIEW } else if x < 336 { MENU_WINDOW } else if x < 400 { MENU_HELP } else { 0 };
            if which != 0 { show_menu(hwnd, which); }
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
    SetTimer(hwnd, 1, 1000, None);
}

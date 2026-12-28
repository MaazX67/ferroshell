#![windows_subsystem = "windows"]

use anyhow::Result;
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;
use std::sync::Mutex;

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreateSolidBrush, DeleteObject, DrawTextW, EndPaint, FillRect,
    InvalidateRect, SelectObject, SetBkMode, SetTextColor, TextOutW, DT_LEFT, DT_SINGLELINE,
    DT_VCENTER, HFONT, HGDIOBJ, PAINTSTRUCT, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_SZ};
use windows::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DispatchMessageW,
    GetClientRect, GetCursorPos, GetMessageW, GetSystemMetrics, LoadCursorW, PostQuitMessage,
    RegisterClassW, SetWindowPos, ShowWindow, TrackPopupMenu, TranslateMessage, HICON, HMENU,
    IDC_ARROW, MF_STRING, MSG, SM_CXSCREEN, SM_CYSCREEN, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SW_SHOW, TPM_RIGHTBUTTON, WM_COMMAND, WM_CONTEXTMENU, WM_CREATE, WM_DESTROY,
    WM_LBUTTONDBLCLK, WM_PAINT, WM_RBUTTONUP, WNDCLASSW, WS_POPUP, WS_VISIBLE,
};
use windows::Win32::UI::WindowsAndMessaging::HWND_BOTTOM;
use windows::Win32::UI::Shell::ShellExecuteW;

static ICONS: Mutex<Vec<DesktopIcon>> = Mutex::new(Vec::new());

#[derive(Clone)]
struct DesktopIcon {
    name: String,
    path: PathBuf,
    x: i32,
    y: i32,
}

fn wide(s: &str) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    std::ffi::OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

fn read_wallpaper() -> Option<PathBuf> {
    unsafe {
        let mut buf = vec![0u16; 512];
        let mut len: u32 = (buf.len() * 2) as u32;
        let name = wide("WallPaper");
        let sub = wide("Control Panel\\Desktop");
        let status = RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(sub.as_ptr()),
            PCWSTR(name.as_ptr()),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr() as *mut _),
            Some(&mut len),
        );
        if status.0 != 0 {
            return None;
        }
        let chars = (len as usize / 2).saturating_sub(1);
        let s = OsString::from_wide(&buf[..chars]).to_string_lossy().into_owned();
        if s.trim().is_empty() { None } else { Some(PathBuf::from(s)) }
    }
}

fn desktop_dir() -> PathBuf {
    if let Ok(p) = std::env::var("USERPROFILE") {
        return PathBuf::from(p).join("Desktop");
    }
    PathBuf::from(".")
}

fn load_icons() -> Vec<DesktopIcon> {
    let mut icons = Vec::new();
    let dir = desktop_dir();
    let mut x = 20;
    let mut y = 20;
    let step_y = 90;
    let col_w = 100;
    let max_y = unsafe { GetSystemMetrics(SM_CYSCREEN) } - 120;

    if let Ok(rd) = std::fs::read_dir(&dir) {
        for entry in rd.flatten() {
            let path = entry.path();
            let name = path.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            if name.is_empty() { continue; }
            icons.push(DesktopIcon { name, path, x, y });
            y += step_y;
            if y > max_y {
                y = 20;
                x += col_w;
            }
        }
    }
    icons
}

fn rgb(hex: &str) -> COLORREF {
    let h = hex.trim_start_matches('#');
    let r = u8::from_str_radix(&h.get(0..2).unwrap_or("20"), 16).unwrap_or(32);
    let g = u8::from_str_radix(&h.get(2..4).unwrap_or("20"), 16).unwrap_or(32);
    let b = u8::from_str_radix(&h.get(4..6).unwrap_or("20"), 16).unwrap_or(32);
    COLORREF((r as u32) | ((g as u32) << 8) | ((b as u32) << 16))
}

fn shell_open(path: &PathBuf) {
    unsafe {
        let op = wide("open");
        let p = wide(&path.to_string_lossy());
        let _ = ShellExecuteW(None, PCWSTR(op.as_ptr()), PCWSTR(p.as_ptr()), PCWSTR::null(), PCWSTR::null(), SW_SHOW);
    }
}

fn open_ferro_settings() {
    let exe = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("ferro-settings.exe")));
    if let Some(p) = exe { let _ = CommandLike::spawn(&p); }
}

fn open_ferro_explorer() {
    let exe = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("ferro-explorer.exe")));
    if let Some(p) = exe { let _ = CommandLike::spawn(&p); }
}

struct CommandLike;
impl CommandLike {
    fn spawn(path: &PathBuf) -> std::io::Result<std::process::Child> {
        std::process::Command::new(path).spawn()
    }
}

fn paint(hwnd: HWND) {
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let hdc = BeginPaint(hwnd, &mut ps);
        let mut rc = RECT::default();
        let _ = GetClientRect(hwnd, &mut rc);

        let brush = CreateSolidBrush(rgb("#0f1720"));
        let _ = FillRect(hdc, &rc, brush);
        let _ = DeleteObject(windows::Win32::Graphics::Gdi::HGDIOBJ(brush.0));

        SetBkMode(hdc, TRANSPARENT);
        SetTextColor(hdc, rgb("#e6edf3"));

        // Wallpaper path note (native draw; full image decode can be added via WIC)
        let wp = read_wallpaper();
        let top = if let Some(p) = wp {
            format!("FerroShell Desktop  |  Wallpaper: {}", p.file_name().unwrap_or_default().to_string_lossy())
        } else {
            "FerroShell Desktop  |  Native Rust shell".to_string()
        };
        let mut topw = wide(&top);
        let mut trc = RECT { left: 16, top: 10, right: rc.right - 16, bottom: 40 };
        DrawTextW(hdc, &mut topw, &mut trc, DT_LEFT | DT_SINGLELINE | DT_VCENTER);

        // icons
        let icons = ICONS.lock().unwrap().clone();
        for icon in icons {
            let mut ir = RECT { left: icon.x, top: icon.y, right: icon.x + 88, bottom: icon.y + 70 };
            // icon box
            let b = CreateSolidBrush(rgb("#1e2a36"));
            let _ = FillRect(hdc, &ir, b);
            let _ = DeleteObject(windows::Win32::Graphics::Gdi::HGDIOBJ(b.0));

            let label = if icon.name.len() > 14 { format!("{}...", &icon.name[..14]) } else { icon.name.clone() };
            let mut lw = wide(&label);
            let mut lrc = RECT { left: ir.left + 4, top: ir.top + 46, right: ir.right - 4, bottom: ir.bottom - 2 };
            DrawTextW(hdc, &mut lw, &mut lrc, DT_LEFT | DT_SINGLELINE);
        }

        let hint = "Right click: Explorer / Settings / Refresh   |   Double click icon: open";
        let mut hw = wide(hint);
        let mut hrc = RECT { left: 16, top: rc.bottom - 30, right: rc.right - 16, bottom: rc.bottom - 6 };
        SetTextColor(hdc, rgb("#9aa7b2"));
        DrawTextW(hdc, &mut hw, &mut hrc, DT_LEFT | DT_SINGLELINE | DT_VCENTER);

        let _ = EndPaint(hwnd, &ps);
    }
}

fn hit_icon(x: i32, y: i32) -> Option<PathBuf> {
    let icons = ICONS.lock().unwrap();
    for icon in icons.iter() {
        if x >= icon.x && x <= icon.x + 88 && y >= icon.y && y <= icon.y + 70 {
            return Some(icon.path.clone());
        }
    }
    None
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => {
            let mut icons = ICONS.lock().unwrap();
            *icons = load_icons();
            LRESULT(0)
        }
        WM_PAINT => {
            paint(hwnd);
            LRESULT(0)
        }
        WM_LBUTTONDBLCLK => {
            let x = (lparam.0 as i32) & 0xffff;
            let y = ((lparam.0 as i32) >> 16) & 0xffff;
            if let Some(path) = hit_icon(x, y) {
                shell_open(&path);
            }
            LRESULT(0)
        }
        WM_RBUTTONUP | WM_CONTEXTMENU => {
            let mut pt = windows::Win32::Foundation::POINT::default();
            let _ = GetCursorPos(&mut pt);
            let menu = CreatePopupMenu().unwrap();
            let _ = AppendMenuW(menu, MF_STRING, 1, w!("Open Ferro Explorer"));
            let _ = AppendMenuW(menu, MF_STRING, 2, w!("Settings"));
            let _ = AppendMenuW(menu, MF_STRING, 3, w!("Task Manager"));
            let _ = AppendMenuW(menu, MF_STRING, 4, w!("Refresh icons"));
            let _ = AppendMenuW(menu, MF_STRING, 5, w!("Exit desktop"));
            let _ = TrackPopupMenu(menu, TPM_RIGHTBUTTON, pt.x, pt.y, 0, hwnd, None);
            let _ = DestroyMenu(menu);
            LRESULT(0)
        }
        WM_COMMAND => {
            let cmd = (wparam.0 & 0xffff) as usize;
            match cmd {
                1 => open_ferro_explorer(),
                2 => open_ferro_settings(),
                3 => { let _ = std::process::Command::new("taskmgr.exe").spawn(); }
                4 => { *ICONS.lock().unwrap() = load_icons(); let _ = InvalidateRect(hwnd, None, true); }
                5 => PostQuitMessage(0),
                _ => {}
            }
            LRESULT(0)
        }
        WM_DESTROY => { PostQuitMessage(0); LRESULT(0) }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn main() -> Result<()> {
    let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    unsafe {
        let hinstance = GetModuleHandleW(None)?;
        let class_name = w!("FerroShell.Desktop");
        let wc = WNDCLASSW {
            hInstance: hinstance,
            lpszClassName: class_name,
            lpfnWndProc: Some(wnd_proc),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            ..Default::default()
        };
        RegisterClassW(&wc);

        let w = GetSystemMetrics(SM_CXSCREEN);
        let h = GetSystemMetrics(SM_CYSCREEN);
        let hwnd = CreateWindowExW(
            windows::Win32::UI::WindowsAndMessaging::WINDOW_EX_STYLE(0),
            class_name,
            w!("FerroShell Desktop"),
            WS_POPUP | WS_VISIBLE,
            0, 0, w, h,
            None, None, hinstance, None,
        )?;
        let _ = SetWindowPos(hwnd, HWND_BOTTOM, 0, 0, w, h, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE);
        let _ = ShowWindow(hwnd, SW_SHOW);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, HWND::default(), 0, 0).into() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    Ok(())
}

#![windows_subsystem = "windows"]

use anyhow::Result;
use shell_core::start_menu_apps;
use std::path::PathBuf;
use std::sync::Mutex;

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateSolidBrush, DeleteObject, DrawTextW, EndPaint, FillRect, InvalidateRect,
    SetBkMode, SetTextColor, DT_LEFT, DT_SINGLELINE, DT_VCENTER, PAINTSTRUCT, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Shutdown::{ExitWindowsEx, EWX_REBOOT, EWX_SHUTDOWN, SHUTDOWN_REASON};
use windows::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetClientRect, GetMessageW, GetSystemMetrics,
    LoadCursorW, PostQuitMessage, RegisterClassW, SetForegroundWindow, ShowWindow, TranslateMessage,
    IDC_ARROW, MSG, SM_CXSCREEN, SM_CYSCREEN, SW_SHOW, WM_CHAR, WM_CREATE, WM_DESTROY,
    WM_KEYDOWN, WM_LBUTTONDOWN, WM_PAINT, WNDCLASSW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
    WS_VISIBLE,
};
use windows::Win32::UI::Shell::ShellExecuteW;

static APPS: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
static FILTER: Mutex<String> = Mutex::new(String::new());
static SELECTED: Mutex<usize> = Mutex::new(0);

fn wide(s: &str) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    std::ffi::OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

fn rgb(hex: &str) -> COLORREF {
    let h = hex.trim_start_matches('#');
    let r = u8::from_str_radix(h.get(0..2).unwrap_or("20"), 16).unwrap_or(32);
    let g = u8::from_str_radix(h.get(2..4).unwrap_or("20"), 16).unwrap_or(32);
    let b = u8::from_str_radix(h.get(4..6).unwrap_or("20"), 16).unwrap_or(32);
    COLORREF((r as u32) | ((g as u32) << 8) | ((b as u32) << 16))
}

fn filtered_apps() -> Vec<PathBuf> {
    let apps = APPS.lock().unwrap().clone();
    let q = FILTER.lock().unwrap().to_lowercase();
    if q.is_empty() { return apps.into_iter().take(18).collect(); }
    apps.into_iter()
        .filter(|p| p.file_stem().map(|s| s.to_string_lossy().to_lowercase().contains(&q)).unwrap_or(false))
        .take(18)
        .collect()
}

fn launch(path: &PathBuf) {
    unsafe {
        let op = wide("open");
        let p = wide(&path.to_string_lossy());
        let _ = ShellExecuteW(None, PCWSTR(op.as_ptr()), PCWSTR(p.as_ptr()), PCWSTR::null(), PCWSTR::null(), SW_SHOW);
    }
}

fn power(action: &str) {
    unsafe {
        match action {
            "shutdown" => { let _ = ExitWindowsEx(EWX_SHUTDOWN, SHUTDOWN_REASON(0)); }
            "restart" => { let _ = ExitWindowsEx(EWX_REBOOT, SHUTDOWN_REASON(0)); }
            "lock" => { let _ = std::process::Command::new("rundll32.exe").args(["user32.dll,LockWorkStation"]).spawn(); }
            "sleep" => { let _ = std::process::Command::new("rundll32.exe").args(["powrprof.dll,SetSuspendState", "0,1,0"]).spawn(); }
            "taskmgr" => { let _ = std::process::Command::new("taskmgr.exe").spawn(); }
            _ => {}
        }
    }
}

fn draw_label(hdc: windows::Win32::Graphics::Gdi::HDC, text: &str, rc: &mut RECT, color: &str) {
    unsafe {
        SetTextColor(hdc, rgb(color));
        let mut w = wide(text);
        DrawTextW(hdc, &mut w, rc, DT_LEFT | DT_SINGLELINE | DT_VCENTER);
    }
}

fn paint(hwnd: HWND) {
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let hdc = BeginPaint(hwnd, &mut ps);
        let mut rc = RECT::default();
        let _ = GetClientRect(hwnd, &mut rc);

        let bg = CreateSolidBrush(rgb("#141414"));
        let _ = FillRect(hdc, &rc, bg);
        let _ = DeleteObject(windows::Win32::Graphics::Gdi::HGDIOBJ(bg.0));
        SetBkMode(hdc, TRANSPARENT);

        draw_label(hdc, "FerroShell", &mut RECT { left: 20, top: 16, right: rc.right - 20, bottom: 44 }, "#7dd3fc");
        draw_label(hdc, "Native Rust shell. Low RAM. Instant.", &mut RECT { left: 20, top: 44, right: rc.right - 20, bottom: 64 }, "#9aa7b2");

        let filter = FILTER.lock().unwrap().clone();
        let search = if filter.is_empty() { "Search apps... (type)".to_string() } else { format!("Search: {}", filter) };
        let sbr = CreateSolidBrush(rgb("#222222"));
        let mut src = RECT { left: 20, top: 76, right: rc.right - 20, bottom: 108 };
        let _ = FillRect(hdc, &src, sbr);
        let _ = DeleteObject(windows::Win32::Graphics::Gdi::HGDIOBJ(sbr.0));
        draw_label(hdc, &search, &mut RECT { left: 28, top: 78, right: rc.right - 28, bottom: 106 }, if filter.is_empty() { "#777777" } else { "#ffffff" });

        draw_label(hdc, "Apps", &mut RECT { left: 20, top: 120, right: 200, bottom: 142 }, "#9aa7b2");
        let apps = filtered_apps();
        let sel = *SELECTED.lock().unwrap();
        for (i, app) in apps.iter().enumerate() {
            let y = 148 + (i as i32) * 28;
            let mut row = RECT { left: 20, top: y, right: rc.right - 20, bottom: y + 26 };
            if i == sel {
                let br = CreateSolidBrush(rgb("#2a2a2a"));
                let _ = FillRect(hdc, &row, br);
                let _ = DeleteObject(windows::Win32::Graphics::Gdi::HGDIOBJ(br.0));
            }
            let name = app.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "app".into());
            draw_label(hdc, &name, &mut RECT { left: 28, top: y, right: rc.right - 28, bottom: y + 26 }, "#e6edf3");
        }

        // Power row
        let py = rc.bottom - 54;
        draw_label(hdc, "[L] Lock   [S] Sleep   [R] Restart   [U] Shutdown   [T] TaskMgr   [Esc] Close", &mut RECT { left: 20, top: py, right: rc.right - 20, bottom: py + 24 }, "#9aa7b2");

        let _ = EndPaint(hwnd, &ps);
    }
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => {
            let mut apps = APPS.lock().unwrap();
            *apps = start_menu_apps();
            LRESULT(0)
        }
        WM_PAINT => { paint(hwnd); LRESULT(0) }
        WM_CHAR => {
            let ch = char::from_u32(wparam.0 as u32).unwrap_or('\0');
            let mut filter = FILTER.lock().unwrap();
            if ch == '\u{8}' { filter.pop(); } // backspace
            else if ch >= ' ' && !ch.is_control() { filter.push(ch); }
            *SELECTED.lock().unwrap() = 0;
            let _ = InvalidateRect(hwnd, None, false);
            LRESULT(0)
        }
        WM_KEYDOWN => {
            let vk = wparam.0 as u16;
            if vk == VK_ESCAPE.0 { PostQuitMessage(0); return LRESULT(0); }
            let apps = filtered_apps();
            let mut sel = SELECTED.lock().unwrap();
            match vk {
                0x28 => { if *sel + 1 < apps.len() { *sel += 1; } } // down
                0x26 => { if *sel > 0 { *sel -= 1; } } // up
                0x0D => { // enter
                    if let Some(app) = apps.get(*sel) { launch(app); PostQuitMessage(0); }
                }
                0x4C => { power("lock"); PostQuitMessage(0); } // L
                0x53 => { power("sleep"); PostQuitMessage(0); } // S
                0x52 => { power("restart"); } // R
                0x55 => { power("shutdown"); } // U
                0x54 => { power("taskmgr"); PostQuitMessage(0); } // T
                _ => {}
            }
            let _ = InvalidateRect(hwnd, None, false);
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let y = ((lparam.0 >> 16) as i16) as i32;
            let idx = ((y - 148) / 28).max(0) as usize;
            let apps = filtered_apps();
            if let Some(app) = apps.get(idx) { launch(app); PostQuitMessage(0); }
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
        let class_name = w!("FerroShell.Start");
        let wc = WNDCLASSW {
            hInstance: hinstance.into(),
            lpszClassName: class_name,
            lpfnWndProc: Some(wnd_proc),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            ..Default::default()
        };
        RegisterClassW(&wc);

        let sw = GetSystemMetrics(SM_CXSCREEN);
        let sh = GetSystemMetrics(SM_CYSCREEN);
        let w_width = 520;
        let w_height = 640;
        let x = 8;
        let y = sh - 48 - w_height - 8;

        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            class_name,
            w!("FerroShell Start"),
            WS_POPUP | WS_VISIBLE,
            x, y, w_width, w_height,
            None, None, hinstance, None,
        )?;
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, HWND::default(), 0, 0).into() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    Ok(())
}

#![windows_subsystem = "windows"]

use anyhow::Result;
use shell_core::{list_windows, toggle_window, TaskbarConfig, AppWindow};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateSolidBrush, DeleteObject, DrawTextW, EndPaint, FillRect, InvalidateRect,
    SetBkMode, SetTextColor, DT_CENTER, DT_END_ELLIPSIS, DT_SINGLELINE, DT_VCENTER, HBRUSH,
    PAINTSTRUCT, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows::Win32::UI::Input::KeyboardAndMouse::SetCapture;
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DispatchMessageW,
    GetClientRect, GetCursorPos, GetMessageW, GetSystemMetrics, KillTimer, LoadCursorW,
    PostQuitMessage, RegisterClassW, SetForegroundWindow, SetTimer, SetWindowPos, ShowWindow,
    TrackPopupMenu, TranslateMessage, HMENU, HWND_TOPMOST, IDC_ARROW, MF_SEPARATOR, MF_STRING, MSG,
    SM_CXSCREEN, SM_CYSCREEN, SWP_NOMOVE, SWP_NOSIZE, SW_SHOW, TPM_RIGHTBUTTON, WM_COMMAND,
    WM_CREATE, WM_DESTROY, WM_LBUTTONDOWN, WM_PAINT, WM_RBUTTONUP, WM_TIMER, WNDCLASSW, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_POPUP, WS_VISIBLE,
};

static WINDOWS: Mutex<Vec<AppWindow>> = Mutex::new(Vec::new());
static LAST_REFRESH: Mutex<Option<Instant>> = Mutex::new(None);

const TIMER_REFRESH: usize = 1;
const ID_START: usize = 1000;
const ID_EXPLORER: usize = 1001;
const ID_SETTINGS: usize = 1002;
const ID_TASKMGR: usize = 1003;
const ID_EXIT: usize = 1004;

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

fn mem_usage_percent() -> u32 {
    unsafe {
        let mut ms: MEMORYSTATUSEX = std::mem::zeroed();
        ms.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
        if GlobalMemoryStatusEx(&mut ms).is_ok() {
            return ms.dwMemoryLoad;
        }
    }
    0
}

fn clock_text() -> String {
    // Local time via Win32
    use windows::Win32::System::SystemInformation::GetLocalTime;
    unsafe {
        let t = GetLocalTime();
        format!("{:02}:{:02}", t.wHour, t.wMinute)
    }
}

fn launch_nearby(name: &str) {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let p = dir.join(name);
            if p.exists() {
                let _ = std::process::Command::new(p).spawn();
                return;
            }
        }
    }
    let _ = std::process::Command::new(name).spawn();
}

fn draw_text(hdc: windows::Win32::Graphics::Gdi::HDC, text: &str, rc: &mut RECT, flags: windows::Win32::Graphics::Gdi::DRAW_TEXT_FORMAT) {
    let mut w = wide(text);
    unsafe { DrawTextW(hdc, &mut w, rc, flags); }
}

fn paint(hwnd: HWND) {
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let hdc = BeginPaint(hwnd, &mut ps);
        let mut rc = RECT::default();
        let _ = GetClientRect(hwnd, &mut rc);

        let bg = CreateSolidBrush(rgb("#181818"));
        let _ = FillRect(hdc, &rc, bg);
        let _ = DeleteObject(windows::Win32::Graphics::Gdi::HGDIOBJ(bg.0));

        SetBkMode(hdc, TRANSPARENT);

        // Start button
        let start_rc = RECT { left: 6, top: 6, right: 96, bottom: rc.bottom - 6 };
        let start_br = CreateSolidBrush(rgb("#2d6cdf"));
        let _ = FillRect(hdc, &start_rc, start_br);
        let _ = DeleteObject(windows::Win32::Graphics::Gdi::HGDIOBJ(start_br.0));
        SetTextColor(hdc, rgb("#ffffff"));
        let mut s = start_rc;
        draw_text(hdc, "Ferro", &mut s, DT_CENTER | DT_VCENTER | DT_SINGLELINE);

        // Window buttons
        let wins = WINDOWS.lock().unwrap().clone();
        let mut x = 110i32;
        let btn_w = 180i32;
        let btn_h = rc.bottom - 12;
        for (i, w) in wins.iter().take(10).enumerate() {
            let left = x + (i as i32) * (btn_w + 6);
            let right = left + btn_w;
            if right > rc.right - 260 { break; }
            let mut brc = RECT { left, top: 6, right, bottom: 6 + btn_h };
            let color = if w.active { "#3a3a3a" } else { "#252525" };
            let br = CreateSolidBrush(rgb(color));
            let _ = FillRect(hdc, &brc, br);
            let _ = DeleteObject(windows::Win32::Graphics::Gdi::HGDIOBJ(br.0));
            SetTextColor(hdc, if w.active { rgb("#ffffff") } else { rgb("#d0d0d0") });
            let mut label_rc = RECT { left: brc.left + 8, top: brc.top, right: brc.right - 8, bottom: brc.bottom };
            let label = if w.title.len() > 22 { format!("{}…", &w.title[..22]) } else { w.title.clone() };
            draw_text(hdc, &label, &mut label_rc, DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
        }

        // Right side: RAM + clock
        let mem = mem_usage_percent();
        let clock = clock_text();
        let right_text = format!("RAM {}%  {}", mem, clock);
        SetTextColor(hdc, rgb("#e6edf3"));
        let mut rrc = RECT { left: rc.right - 180, top: 0, right: rc.right - 10, bottom: rc.bottom };
        draw_text(hdc, &right_text, &mut rrc, DT_CENTER | DT_VCENTER | DT_SINGLELINE);

        let _ = EndPaint(hwnd, &ps);
    }
}

fn hit_test(x: i32, _y: i32, width: i32) -> Option<usize> {
    if x >= 6 && x <= 96 {
        return Some(usize::MAX); // start
    }
    let wins = WINDOWS.lock().unwrap().clone();
    let base = 110i32;
    let btn_w = 180i32;
    for (i, _) in wins.iter().take(10).enumerate() {
        let left = base + (i as i32) * (btn_w + 6);
        let right = left + btn_w;
        if right > width - 260 { break; }
        if x >= left && x <= right {
            return Some(i);
        }
    }
    None
}

fn refresh_windows() {
    let mut wins = list_windows();
    // stable-ish order by hwnd to reduce flicker
    wins.sort_by_key(|w| w.hwnd);
    *WINDOWS.lock().unwrap() = wins;
    *LAST_REFRESH.lock().unwrap() = Some(Instant::now());
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => {
            refresh_windows();
            let _ = SetTimer(hwnd, TIMER_REFRESH, 1000, None);
            LRESULT(0)
        }
        WM_TIMER => {
            if wparam.0 == TIMER_REFRESH {
                refresh_windows();
                let _ = InvalidateRect(hwnd, None, false);
            }
            LRESULT(0)
        }
        WM_PAINT => { paint(hwnd); LRESULT(0) }
        WM_LBUTTONDOWN => {
            let x = (lparam.0 as i16) as i32;
            let y = ((lparam.0 >> 16) as i16) as i32;
            let mut rc = RECT::default();
            let _ = GetClientRect(hwnd, &mut rc);
            if let Some(hit) = hit_test(x, y, rc.right) {
                if hit == usize::MAX {
                    launch_nearby("ferro-start.exe");
                } else {
                    let wins = WINDOWS.lock().unwrap().clone();
                    if let Some(w) = wins.get(hit) {
                        toggle_window(w.hwnd);
                    }
                }
            }
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let menu = CreatePopupMenu().unwrap();
            let _ = AppendMenuW(menu, MF_STRING, ID_EXPLORER, w!("File Explorer"));
            let _ = AppendMenuW(menu, MF_STRING, ID_SETTINGS, w!("Settings"));
            let _ = AppendMenuW(menu, MF_STRING, ID_TASKMGR, w!("Task Manager"));
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            let _ = AppendMenuW(menu, MF_STRING, ID_EXIT, w!("Exit Ferro Taskbar"));
            let _ = SetForegroundWindow(hwnd);
            let _ = TrackPopupMenu(menu, TPM_RIGHTBUTTON, pt.x, pt.y, 0, hwnd, None);
            let _ = DestroyMenu(menu);
            LRESULT(0)
        }
        WM_COMMAND => {
            let cmd = (wparam.0 & 0xffff) as usize;
            match cmd {
                ID_START => launch_nearby("ferro-start.exe"),
                ID_EXPLORER => launch_nearby("ferro-explorer.exe"),
                ID_SETTINGS => launch_nearby("ferro-settings.exe"),
                ID_TASKMGR => { let _ = std::process::Command::new("taskmgr.exe").spawn(); }
                ID_EXIT => PostQuitMessage(0),
                _ => {}
            }
            LRESULT(0)
        }
        WM_DESTROY => { let _ = KillTimer(hwnd, TIMER_REFRESH); PostQuitMessage(0); LRESULT(0) }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn main() -> Result<()> {
    let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    let cfg = TaskbarConfig::default();

    unsafe {
        let hinstance = GetModuleHandleW(None)?;
        let class_name = w!("FerroShell.Taskbar");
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
        let y = sh - cfg.height;

        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            class_name,
            w!("FerroShell Taskbar"),
            WS_POPUP | WS_VISIBLE,
            0, y, sw, cfg.height,
            None, None, hinstance, None,
        )?;

        let _ = SetWindowPos(hwnd, HWND_TOPMOST, 0, y, sw, cfg.height, SWP_NOMOVE | SWP_NOSIZE);
        let _ = ShowWindow(hwnd, SW_SHOW);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, HWND::default(), 0, 0).into() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    Ok(())
}

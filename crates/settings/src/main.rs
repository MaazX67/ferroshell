#![windows_subsystem = "windows"]

use anyhow::Result;
use std::sync::Mutex;

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateSolidBrush, DeleteObject, DrawTextW, EndPaint, FillRect, SetBkMode,
    SetTextColor, DT_LEFT, DT_SINGLELINE, DT_VCENTER, PAINTSTRUCT, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::{
    RegCloseKey, RegGetValueW, RegOpenKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
    HKEY_LOCAL_MACHINE, KEY_READ, KEY_SET_VALUE, REG_SZ, RRF_RT_REG_SZ,
};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetClientRect, GetMessageW, InvalidateRect,
    LoadCursorW, PostQuitMessage, RegisterClassW, SetForegroundWindow, ShowWindow, TranslateMessage,
    IDC_ARROW, MSG, SW_SHOW, WM_COMMAND, WM_CREATE, WM_DESTROY, WM_LBUTTONDOWN, WM_PAINT,
    WNDCLASSW, WS_EX_APPWINDOW, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
};
use windows::Win32::UI::Shell::ShellExecuteW;

static STATUS: Mutex<String> = Mutex::new(String::new());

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

fn draw_label(hdc: windows::Win32::Graphics::Gdi::HDC, text: &str, rc: &mut RECT, color: &str) {
    unsafe {
        SetTextColor(hdc, rgb(color));
        let mut w = wide(text);
        DrawTextW(hdc, &mut w, rc, DT_LEFT | DT_SINGLELINE | DT_VCENTER);
    }
}

fn mem_info() -> (u32, u64, u64) {
    unsafe {
        let mut ms: MEMORYSTATUSEX = std::mem::zeroed();
        ms.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
        if GlobalMemoryStatusEx(&mut ms).is_ok() {
            return (ms.dwMemoryLoad, ms.ullTotalPhys, ms.ullAvailPhys);
        }
    }
    (0, 0, 0)
}

fn reg_read_string(root: HKEY, sub: &str, name: &str) -> String {
    unsafe {
        let mut buf = vec![0u16; 1024];
        let mut len: u32 = (buf.len() * 2) as u32;
        let subw = wide(sub);
        let namew = wide(name);
        let status = RegGetValueW(root, PCWSTR(subw.as_ptr()), PCWSTR(namew.as_ptr()), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as *mut _), Some(&mut len));
        if status.0 != 0 { return String::new(); }
        let chars = (len as usize / 2).saturating_sub(1);
        String::from_utf16_lossy(&buf[..chars])
    }
}

fn current_shell() -> String {
    reg_read_string(HKEY_LOCAL_MACHINE, "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Winlogon", "Shell")
}

fn wallpaper() -> String {
    reg_read_string(HKEY_CURRENT_USER, "Control Panel\\Desktop", "WallPaper")
}

fn set_shell(value: &str) -> std::result::Result<(), String> {
    unsafe {
        let mut key: HKEY = std::mem::zeroed();
        let path = wide("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Winlogon");
        let status = RegOpenKeyExW(HKEY_LOCAL_MACHINE, PCWSTR(path.as_ptr()), 0, KEY_SET_VALUE, &mut key);
        if status.0 != 0 { return Err(format!("RegOpenKeyExW failed: {} (run as Administrator)", status.0)); }
        let name = wide("Shell");
        let data = wide(value);
        let bytes = (data.len() * 2) as u32;
        let status = RegSetValueExW(key, PCWSTR(name.as_ptr()), 0, REG_SZ, Some(std::slice::from_raw_parts(data.as_ptr() as *const u8, bytes as usize)));
        let _ = RegCloseKey(key);
        if status.0 != 0 { return Err(format!("RegSetValueExW failed: {}", status.0)); }
        Ok(())
    }
}

fn install_shell() {
    let exe = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("ferro-shell.exe")));
    let Some(exe) = exe else { *STATUS.lock().unwrap() = "ferro-shell.exe not found next to settings.".into(); return; };
    match set_shell(&exe.to_string_lossy()) {
        Ok(_) => *STATUS.lock().unwrap() = format!("Shell set to: {} (log off/on to apply). Explorer kept as fallback.", exe.to_string_lossy()),
        Err(e) => *STATUS.lock().unwrap() = e,
    }
}

fn restore_shell() {
    match set_shell("explorer.exe") {
        Ok(_) => *STATUS.lock().unwrap() = "Shell restored to explorer.exe.".into(),
        Err(e) => *STATUS.lock().unwrap() = e,
    }
}

fn open_url(url: &str) {
    unsafe {
        let op = wide("open");
        let u = wide(url);
        let _ = ShellExecuteW(None, PCWSTR(op.as_ptr()), PCWSTR(u.as_ptr()), PCWSTR::null(), PCWSTR::null(), SW_SHOW);
    }
}

fn paint(hwnd: HWND) {
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let hdc = BeginPaint(hwnd, &mut ps);
        let mut rc = RECT::default();
        let _ = GetClientRect(hwnd, &mut rc);
        let bg = CreateSolidBrush(rgb("#101418"));
        let _ = FillRect(hdc, &rc, bg);
        let _ = DeleteObject(windows::Win32::Graphics::Gdi::HGDIOBJ(bg.0));
        SetBkMode(hdc, TRANSPARENT);

        let mut y = 18;
        let step = 26;
        draw_label(hdc, "FerroShell Settings", &mut RECT { left: 20, top: y, right: rc.right-20, bottom: y+28 }, "#7dd3fc"); y += 40;
        draw_label(hdc, "Native Rust Windows shell replacement. No WebView. No Electron. No GC.", &mut RECT { left: 20, top: y, right: rc.right-20, bottom: y+24 }, "#9aa7b2"); y += 34;

        let (load, total, avail) = mem_info();
        let total_gb = total as f64 / (1024.0*1024.0*1024.0);
        let avail_gb = avail as f64 / (1024.0*1024.0*1024.0);
        draw_label(hdc, &format!("RAM: {}% used  |  {:.1} GB total  |  {:.1} GB available", load, total_gb, avail_gb), &mut RECT { left: 20, top: y, right: rc.right-20, bottom: y+24 }, "#e6edf3"); y += step;
        draw_label(hdc, &format!("Current shell: {}", current_shell()), &mut RECT { left: 20, top: y, right: rc.right-20, bottom: y+24 }, "#e6edf3"); y += step;
        draw_label(hdc, &format!("Wallpaper: {}", wallpaper()), &mut RECT { left: 20, top: y, right: rc.right-20, bottom: y+24 }, "#e6edf3"); y += step + 10;

        draw_label(hdc, "Why Rust shell:", &mut RECT { left: 20, top: y, right: rc.right-20, bottom: y+24 }, "#7dd3fc"); y += 28;
        for line in [
            "- Native Win32 binaries, no browser runtime, no garbage collector.",
            "- Release profile: opt-level=z, LTO, stripped, panic=abort (small + fast).",
            "- Shell components run as tiny processes; only active one uses CPU.",
            "- Designed to replace heavy Explorer shell surfaces with direct Rust code.",
        ] {
            draw_label(hdc, line, &mut RECT { left: 20, top: y, right: rc.right-20, bottom: y+24 }, "#d8e2ea"); y += 24;
        }
        y += 10;

        // Buttons
        let buttons = [
            (1, "Install FerroShell as Windows shell (Admin)"),
            (2, "Restore Explorer shell"),
            (3, "Open GitHub Repo"),
            (4, "Open Task Manager"),
        ];
        for (id, label) in buttons {
            let _ = id;
            let br = CreateSolidBrush(rgb("#243041"));
            let mut brc = RECT { left: 20, top: y, right: 520, bottom: y + 34 };
            let _ = FillRect(hdc, &brc, br);
            let _ = DeleteObject(windows::Win32::Graphics::Gdi::HGDIOBJ(br.0));
            draw_label(hdc, label, &mut RECT { left: 30, top: y+4, right: 510, bottom: y+30 }, "#ffffff");
            y += 44;
        }

        let status = STATUS.lock().unwrap().clone();
        if !status.is_empty() {
            draw_label(hdc, &status, &mut RECT { left: 20, top: y+10, right: rc.right-20, bottom: y+60 }, "#f2d48f");
        }

        draw_label(hdc, "Safe flow: install shell -> test -> approve -> then remove old Windows shell components.", &mut RECT { left: 20, top: rc.bottom-34, right: rc.right-20, bottom: rc.bottom-10 }, "#9aa7b2");
        let _ = EndPaint(hwnd, &ps);
    }
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => LRESULT(0),
        WM_PAINT => { paint(hwnd); LRESULT(0) }
        WM_LBUTTONDOWN => {
            let y = ((lparam.0 >> 16) as i16) as i32;
            // button hit boxes based on layout
            let base = 18 + 40 + 34 + 26 + 26 + (26 + 10) + 28 + (24*4) + 10;
            let mut by = base;
            let actions = [1,2,3,4];
            for action in actions {
                if y >= by && y <= by + 34 {
                    match action {
                        1 => install_shell(),
                        2 => restore_shell(),
                        3 => open_url("https://github.com/MaazX67/ferroshell"),
                        4 => { let _ = std::process::Command::new("taskmgr.exe").spawn(); }
                        _ => {}
                    }
                    let _ = InvalidateRect(hwnd, None, true);
                    return LRESULT(0);
                }
                by += 44;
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
        let class_name = w!("FerroShell.Settings");
        let wc = WNDCLASSW {
            hInstance: hinstance,
            lpszClassName: class_name,
            lpfnWndProc: Some(wnd_proc),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            ..Default::default()
        };
        RegisterClassW(&wc);
        let hwnd = CreateWindowExW(
            WS_EX_APPWINDOW,
            class_name,
            w!("FerroShell Settings"),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            120, 120, 860, 560,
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

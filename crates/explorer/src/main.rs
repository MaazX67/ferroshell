#![windows_subsystem = "windows"]

use anyhow::Result;
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::{PathBuf};
use std::sync::Mutex;

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateSolidBrush, DeleteObject, DrawTextW, EndPaint, FillRect, InvalidateRect,
    SetBkMode, SetTextColor, DT_LEFT, DT_SINGLELINE, DT_VCENTER, PAINTSTRUCT, TRANSPARENT,
};
use windows::Win32::Storage::FileSystem::GetLogicalDrives;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetClientRect, GetMessageW, GetSystemMetrics,
    LoadCursorW, PostQuitMessage, RegisterClassW, SetForegroundWindow, ShowWindow, TranslateMessage,
    IDC_ARROW, MSG, SM_CXSCREEN, SM_CYSCREEN, SW_SHOW, WM_CHAR, WM_CREATE, WM_DESTROY,
    WM_KEYDOWN, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_PAINT, WNDCLASSW, WS_EX_APPWINDOW, WS_OVERLAPPEDWINDOW,
    WS_VISIBLE,
};
use windows::Win32::UI::Shell::{ShellExecuteW, SHGetKnownFolderPath, FOLDERID_Desktop, KF_FLAG_DEFAULT};

#[derive(Clone)]
struct Entry {
    name: String,
    path: PathBuf,
    is_dir: bool,
    size: u64,
}

static CWD: Mutex<String> = Mutex::new(String::new());
static ENTRIES: Mutex<Vec<Entry>> = Mutex::new(Vec::new());
static SELECTED: Mutex<usize> = Mutex::new(0);
static PATH_INPUT: Mutex<String> = Mutex::new(String::new());
static PATH_EDIT: Mutex<bool> = Mutex::new(false);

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

fn default_start() -> PathBuf {
    if let Ok(p) = std::env::var("USERPROFILE") { return PathBuf::from(p); }
    PathBuf::from("C:\\")
}

fn list_drives() -> Vec<Entry> {
    unsafe {
        let mask = GetLogicalDrives();
        let mut out = Vec::new();
        for i in 0..26u32 {
            if (mask & (1 << i)) != 0 {
                let letter = (b'A' + i as u8) as char;
                let p = PathBuf::from(format!("{}:\\", letter));
                out.push(Entry { name: format!("{}:", letter), path: p, is_dir: true, size: 0 });
            }
        }
        out
    }
}

fn load_dir(path: &PathBuf) -> Vec<Entry> {
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(path) {
        for e in rd.flatten() {
            let p = e.path();
            let meta = e.metadata().ok();
            let is_dir = meta.as_ref().map(|m| m.is_dir()).unwrap_or(false);
            let size = meta.as_ref().map(|m| if m.is_file() { m.len() } else { 0 }).unwrap_or(0);
            let name = p.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            if name.is_empty() { continue; }
            out.push(Entry { name, path: p, is_dir, size });
        }
    }
    out.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    out
}

fn set_cwd(path: PathBuf) {
    let s = path.to_string_lossy().to_string();
    *CWD.lock().unwrap() = s.clone();
    *PATH_INPUT.lock().unwrap() = s;
    *ENTRIES.lock().unwrap() = load_dir(&path);
    *SELECTED.lock().unwrap() = 0;
}

fn open_entry(entry: &Entry) {
    if entry.is_dir {
        set_cwd(entry.path.clone());
    } else {
        unsafe {
            let op = wide("open");
            let p = wide(&entry.path.to_string_lossy());
            let _ = ShellExecuteW(None, PCWSTR(op.as_ptr()), PCWSTR(p.as_ptr()), PCWSTR::null(), PCWSTR::null(), SW_SHOW);
        }
    }
}

fn go_up() {
    let cwd = CWD.lock().unwrap().clone();
    let p = PathBuf::from(cwd);
    if let Some(parent) = p.parent() {
        set_cwd(parent.to_path_buf());
    } else {
        *ENTRIES.lock().unwrap() = list_drives();
        *CWD.lock().unwrap() = "This PC".to_string();
        *PATH_INPUT.lock().unwrap() = "This PC".to_string();
    }
}

fn draw_label(hdc: windows::Win32::Graphics::Gdi::HDC, text: &str, rc: &mut RECT, color: &str) {
    unsafe {
        SetTextColor(hdc, rgb(color));
        let mut w = wide(text);
        DrawTextW(hdc, &mut w, rc, DT_LEFT | DT_SINGLELINE | DT_VCENTER);
    }
}

fn fmt_size(bytes: u64) -> String {
    if bytes == 0 { return String::new(); }
    const KB: u64 = 1024;
    const MB: u64 = KB * 1024;
    const GB: u64 = MB * 1024;
    if bytes >= GB { format!("{:.1} GB", bytes as f64 / GB as f64) }
    else if bytes >= MB { format!("{:.1} MB", bytes as f64 / MB as f64) }
    else if bytes >= KB { format!("{:.0} KB", bytes as f64 / KB as f64) }
    else { format!("{} B", bytes) }
}

fn paint(hwnd: HWND) {
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let hdc = BeginPaint(hwnd, &mut ps);
        let mut rc = RECT::default();
        let _ = GetClientRect(hwnd, &mut rc);

        let bg = CreateSolidBrush(rgb("#11161c"));
        let _ = FillRect(hdc, &rc, bg);
        let _ = DeleteObject(windows::Win32::Graphics::Gdi::HGDIOBJ(bg.0));
        SetBkMode(hdc, TRANSPARENT);

        draw_label(hdc, "Ferro Explorer", &mut RECT { left: 16, top: 10, right: 260, bottom: 34 }, "#7dd3fc");
        draw_label(hdc, "[Backspace] Up   [Enter] Open   [Esc] Quit   Type path + Enter", &mut RECT { left: 260, top: 12, right: rc.right - 16, bottom: 32 }, "#8a96a3");

        // path bar
        let path = PATH_INPUT.lock().unwrap().clone();
        let editing = *PATH_EDIT.lock().unwrap();
        let pbr = CreateSolidBrush(rgb(if editing { "#2a3440" } else { "#1a222b" }));
        let mut prc = RECT { left: 16, top: 40, right: rc.right - 16, bottom: 68 };
        let _ = FillRect(hdc, &prc, pbr);
        let _ = DeleteObject(windows::Win32::Graphics::Gdi::HGDIOBJ(pbr.0));
        draw_label(hdc, &format!(" {}{}", path, if editing { "|" } else { "" }), &mut RECT { left: 20, top: 42, right: rc.right - 20, bottom: 66 }, "#e6edf3");

        // header
        draw_label(hdc, "Name", &mut RECT { left: 20, top: 76, right: rc.right - 160, bottom: 96 }, "#9aa7b2");
        draw_label(hdc, "Size", &mut RECT { left: rc.right - 150, top: 76, right: rc.right - 20, bottom: 96 }, "#9aa7b2");

        let entries = ENTRIES.lock().unwrap().clone();
        let sel = *SELECTED.lock().unwrap();
        let max_rows = ((rc.bottom - 110) / 26).max(0) as usize;
        let start = if sel >= max_rows { sel + 1 - max_rows } else { 0 };
        for (i, entry) in entries.iter().skip(start).take(max_rows).enumerate() {
            let idx = start + i;
            let y = 100 + (i as i32) * 26;
            let mut row = RECT { left: 16, top: y, right: rc.right - 16, bottom: y + 24 };
            if idx == sel {
                let br = CreateSolidBrush(rgb("#223041"));
                let _ = FillRect(hdc, &row, br);
                let _ = DeleteObject(windows::Win32::Graphics::Gdi::HGDIOBJ(br.0));
            }
            let prefix = if entry.is_dir { "[DIR] " } else { "      " };
            let name = format!("{}{}", prefix, entry.name);
            draw_label(hdc, &name, &mut RECT { left: 20, top: y, right: rc.right - 160, bottom: y + 24 }, if entry.is_dir { "#f2d48f" } else { "#d8e2ea" });
            draw_label(hdc, &fmt_size(entry.size), &mut RECT { left: rc.right - 150, top: y, right: rc.right - 20, bottom: y + 24 }, "#9aa7b2");
        }

        let count = format!("{} items", entries.len());
        draw_label(hdc, &count, &mut RECT { left: 16, top: rc.bottom - 28, right: rc.right - 16, bottom: rc.bottom - 6 }, "#8a96a3");

        let _ = EndPaint(hwnd, &ps);
    }
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => { set_cwd(default_start()); LRESULT(0) }
        WM_PAINT => { paint(hwnd); LRESULT(0) }
        WM_CHAR => {
            if !*PATH_EDIT.lock().unwrap() { return LRESULT(0); }
            let ch = char::from_u32(wparam.0 as u32).unwrap_or('\0');
            let mut p = PATH_INPUT.lock().unwrap();
            if ch == '\u{8}' { p.pop(); }
            else if ch == '\r' || ch == '\n' { /* handled in keydown */ }
            else if ch >= ' ' && !ch.is_control() { p.push(ch); }
            drop(p);
            let _ = InvalidateRect(hwnd, None, false);
            LRESULT(0)
        }
        WM_KEYDOWN => {
            let vk = wparam.0 as u16;
            let editing = *PATH_EDIT.lock().unwrap();
            if vk == VK_ESCAPE.0 { PostQuitMessage(0); return LRESULT(0); }
            if vk == 0x70 { // F1 toggle path edit
                let mut e = PATH_EDIT.lock().unwrap();
                *e = !*e;
                let _ = InvalidateRect(hwnd, None, false);
                return LRESULT(0);
            }
            if editing {
                if vk == 0x0D { // Enter
                    let p = PATH_INPUT.lock().unwrap().clone();
                    let pb = PathBuf::from(p.trim());
                    if pb.is_dir() { set_cwd(pb); *PATH_EDIT.lock().unwrap() = false; }
                    let _ = InvalidateRect(hwnd, None, false);
                }
                return LRESULT(0);
            }
            let mut sel = SELECTED.lock().unwrap();
            let entries = ENTRIES.lock().unwrap().clone();
            match vk {
                0x28 => { if *sel + 1 < entries.len() { *sel += 1; } } // down
                0x26 => { if *sel > 0 { *sel -= 1; } } // up
                0x0D => { if let Some(e) = entries.get(*sel) { open_entry(e); } } // enter
                0x08 => { go_up(); } // backspace
                0x72 => { set_cwd(PathBuf::from(&*CWD.lock().unwrap())); } // F3 refresh
                _ => {}
            }
            drop(sel);
            let _ = InvalidateRect(hwnd, None, false);
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let y = ((lparam.0 >> 16) as i16) as i32;
            let entries = ENTRIES.lock().unwrap().clone();
            let max_rows = 30usize;
            let start = 0usize;
            let idx = ((y - 100) / 26).max(0) as usize + start;
            if idx < entries.len() { *SELECTED.lock().unwrap() = idx; let _ = InvalidateRect(hwnd, None, false); }
            LRESULT(0)
        }
        WM_LBUTTONDBLCLK => {
            let y = ((lparam.0 >> 16) as i16) as i32;
            let idx = ((y - 100) / 26).max(0) as usize;
            let entries = ENTRIES.lock().unwrap().clone();
            if let Some(e) = entries.get(idx) { open_entry(e); let _ = InvalidateRect(hwnd, None, false); }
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
        let class_name = w!("FerroShell.Explorer");
        let wc = WNDCLASSW {
            hInstance: hinstance,
            lpszClassName: class_name,
            lpfnWndProc: Some(wnd_proc),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            ..Default::default()
        };
        RegisterClassW(&wc);

        let sw = GetSystemMetrics(SM_CXSCREEN);
        let sh = GetSystemMetrics(SM_CYSCREEN);
        let ww = 980;
        let wh = 680;
        let x = (sw - ww) / 2;
        let y = (sh - wh) / 2;

        let hwnd = CreateWindowExW(
            WS_EX_APPWINDOW,
            class_name,
            w!("FerroShell Explorer"),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            x, y, ww, wh,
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

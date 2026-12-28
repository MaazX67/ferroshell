use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;

use windows::Win32::Foundation::{BOOL, HWND, LPARAM, RECT};
use windows::Win32::System::ProcessStatus::K32GetProcessImageFileNameW;
use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetForegroundWindow, GetWindowLongPtrW, GetWindowRect, GetWindowTextLengthW,
    GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindowVisible, SetForegroundWindow,
    ShowWindow, GWL_EXSTYLE, GWL_STYLE, SW_MINIMIZE, SW_RESTORE, WS_EX_APPWINDOW,
    WS_EX_TOOLWINDOW,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppWindow {
    pub hwnd: isize,
    pub title: String,
    pub process: String,
    pub active: bool,
    pub minimized: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskbarConfig {
    pub height: i32,
    pub position: TaskbarPosition,
    pub accent: String,
    pub show_clock: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum TaskbarPosition {
    Bottom,
    Top,
}

impl Default for TaskbarConfig {
    fn default() -> Self {
        Self {
            height: 48,
            position: TaskbarPosition::Bottom,
            accent: "#1f1f1f".to_string(),
            show_clock: true,
        }
    }
}

pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

pub fn is_alt_tab_window(hwnd: HWND) -> bool {
    unsafe {
        if !IsWindowVisible(hwnd).as_bool() {
            return false;
        }
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
        // WS_VISIBLE is implied; skip toolwindows unless appwindow
        if (ex & WS_EX_TOOLWINDOW.0) != 0 && (ex & WS_EX_APPWINDOW.0) == 0 {
            return false;
        }
        // basic visible top-level window
        if style == 0 {
            return false;
        }
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return false;
        }
        // has a rect
        let mut rc = RECT::default();
        if GetWindowRect(hwnd, &mut rc).is_err() {
            return false;
        }
        let w = rc.right - rc.left;
        let h = rc.bottom - rc.top;
        w > 0 && h > 0
    }
}

pub fn window_title(hwnd: HWND) -> String {
    unsafe {
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; (len + 1) as usize];
        let n = GetWindowTextW(hwnd, &mut buf);
        OsString::from_wide(&buf[..n as usize])
            .to_string_lossy()
            .into_owned()
    }
}

pub fn window_process_name(hwnd: HWND) -> String {
    unsafe {
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 {
            return String::new();
        }
        let handle = match OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            Ok(h) => h,
            Err(_) => return format!("pid:{pid}"),
        };
        let mut buf = vec![0u16; 260];
        let n = K32GetProcessImageFileNameW(handle, &mut buf);
        let _ = windows::Win32::Foundation::CloseHandle(handle);
        if n == 0 {
            return format!("pid:{pid}");
        }
        let path = OsString::from_wide(&buf[..n as usize])
            .to_string_lossy()
            .into_owned();
        PathBuf::from(path)
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| format!("pid:{pid}"))
    }
}

pub fn list_windows() -> Vec<AppWindow> {
    unsafe {
        let fg = GetForegroundWindow();
        let mut out: Vec<AppWindow> = Vec::new();
        let ptr = &mut out as *mut Vec<AppWindow> as isize;

        unsafe extern "system" fn cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
            let out = &mut *(lparam.0 as *mut Vec<AppWindow>);
            if !is_alt_tab_window(hwnd) {
                return BOOL(1);
            }
            let title = window_title(hwnd);
            if title.is_empty() {
                return BOOL(1);
            }
            let fg = GetForegroundWindow();
            out.push(AppWindow {
                hwnd: hwnd.0 as isize,
                title,
                process: window_process_name(hwnd),
                active: hwnd == fg,
                minimized: IsIconic(hwnd).as_bool(),
            });
            BOOL(1)
        }

        let _ = EnumWindows(Some(cb), LPARAM(ptr));
        out
    }
}

pub fn toggle_window(hwnd: isize) {
    unsafe {
        let hwnd = HWND(hwnd as *mut core::ffi::c_void);
        let fg = GetForegroundWindow();
        if hwnd == fg && !IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_MINIMIZE);
        } else {
            let _ = ShowWindow(hwnd, SW_RESTORE);
            let _ = windows::Win32::UI::WindowsAndMessaging::SetForegroundWindow(hwnd);
        }
    }
}

pub fn activate_window(hwnd: isize) {
    unsafe {
        let hwnd = HWND(hwnd as *mut core::ffi::c_void);
        let _ = ShowWindow(hwnd, SW_RESTORE);
        let _ = windows::Win32::UI::WindowsAndMessaging::SetForegroundWindow(hwnd);
    }
}

pub fn start_menu_apps() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Ok(appdata) = std::env::var("APPDATA") {
        dirs.push(PathBuf::from(appdata).join("Microsoft\\Windows\\Start Menu\\Programs"));
    }
    if let Ok(programdata) = std::env::var("ProgramData") {
        dirs.push(PathBuf::from(programdata).join("Microsoft\\Windows\\Start Menu\\Programs"));
    }
    let mut out = Vec::new();
    for dir in dirs {
        collect_lnk(&dir, &mut out, 0);
    }
    out.sort();
    out.dedup();
    out
}

fn collect_lnk(dir: &PathBuf, out: &mut Vec<PathBuf>, depth: usize) {
    if depth > 4 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return; };
    for entry in rd.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_lnk(&path, out, depth + 1);
        } else if path.extension().and_then(|s| s.to_str()) == Some("lnk") {
            out.push(path);
        }
    }
}

pub fn human_bytes(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = 1024 * KB;
    const GB: u64 = 1024 * MB;
    if bytes >= GB {
        format!("{:.1} GB", bytes as f64 / GB as f64)
    } else if bytes >= MB {
        format!("{:.0} MB", bytes as f64 / MB as f64)
    } else {
        format!("{:.0} KB", bytes as f64 / KB as f64)
    }
}

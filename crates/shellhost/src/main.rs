#![windows_subsystem = "windows"]

use anyhow::{Context, Result};
use std::path::PathBuf;
use std::process::Command;
use std::{thread, time::Duration};
use windows::core::PCWSTR;
use windows::Win32::System::Registry::{
    RegCloseKey, RegOpenKeyExW, RegSetValueExW, HKEY, HKEY_LOCAL_MACHINE, KEY_SET_VALUE,
    REG_SZ,
};
use windows::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};

fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

fn spawn_child(name: &str) -> Option<std::process::Child> {
    let path = exe_dir().join(name);
    if !path.exists() {
        return None;
    }
    Command::new(path).spawn().ok()
}

fn ensure_running(name: &str, child: &mut Option<std::process::Child>) {
    let needs_spawn = match child {
        Some(c) => match c.try_wait() {
            Ok(Some(_)) => true,
            Ok(None) => false,
            Err(_) => true,
        },
        None => true,
    };
    if needs_spawn {
        *child = spawn_child(name);
    }
}

fn wide(s: &str) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    std::ffi::OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

fn set_shell_value(value: &str) -> Result<()> {
    unsafe {
        let mut key: HKEY = std::mem::zeroed();
        let path = wide("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Winlogon");
        let status = RegOpenKeyExW(HKEY_LOCAL_MACHINE, PCWSTR(path.as_ptr()), 0, KEY_SET_VALUE, &mut key);
        if status.0 != 0 {
            anyhow::bail!("RegOpenKeyExW failed: {}", status.0);
        }
        let name = wide("Shell");
        let mut data: Vec<u16> = wide(value);
        let bytes = (data.len() * 2) as u32;
        let status = RegSetValueExW(key, PCWSTR(name.as_ptr()), 0, REG_SZ, Some(std::slice::from_raw_parts(data.as_ptr() as *const u8, bytes as usize)));
        let _ = RegCloseKey(key);
        if status.0 != 0 {
            anyhow::bail!("RegSetValueExW failed: {}", status.0);
        }
        Ok(())
    }
}

fn install_shell() -> Result<()> {
    let exe = std::env::current_exe().context("current_exe")?;
    let value = exe.to_string_lossy().to_string();
    set_shell_value(&value)?;
    Ok(())
}

fn uninstall_shell() -> Result<()> {
    set_shell_value("explorer.exe")?;
    Ok(())
}

fn main() -> Result<()> {
    let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };

    let arg = std::env::args().nth(1).unwrap_or_default();
    match arg.as_str() {
        "--install-shell" => {
            install_shell()?;
            return Ok(());
        }
        "--uninstall-shell" | "--restore-explorer" => {
            uninstall_shell()?;
            return Ok(());
        }
        "--version" => {
            println!("ferro-shell {}", shell_core::version());
            return Ok(());
        }
        _ => {}
    }

    // Shell host: keep core components alive.
    let mut desktop = spawn_child("ferro-desktop.exe");
    let mut taskbar = spawn_child("ferro-taskbar.exe");

    loop {
        ensure_running("ferro-desktop.exe", &mut desktop);
        ensure_running("ferro-taskbar.exe", &mut taskbar);
        thread::sleep(Duration::from_secs(2));
    }
}

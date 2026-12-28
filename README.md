<div align="center">

# FerroShell

**A Windows shell, rebuilt in Rust.**  
Native. Tiny. No Electron. No WebView. No garbage collector.

[![Build](https://github.com/MaazX67/ferroshell/actions/workflows/build.yml/badge.svg)](https://github.com/MaazX67/ferroshell/actions/workflows/build.yml)
[![Latest Download](https://img.shields.io/badge/download-latest-0b7)](https://github.com/MaazX67/ferroshell/releases/tag/latest)
[![Release](https://img.shields.io/github/v/release/MaazX67/ferroshell?label=stable)](https://github.com/MaazX67/ferroshell/releases)
[![License: MIT](https://img.shields.io/badge/license-MIT-black.svg)](LICENSE)

</div>

---

FerroShell is a native Rust replacement for core Windows shell surfaces: desktop, taskbar, start menu, file explorer, and settings. It runs as small Win32 binaries and uses direct system APIs instead of web runtimes.

## Download

No local build needed.

- **Latest auto build:** [ferroshell-windows-x64.zip](https://github.com/MaazX67/ferroshell/releases/tag/latest)
- **Stable releases:** [Releases](https://github.com/MaazX67/ferroshell/releases)
- **Build logs/artifacts:** [Actions](https://github.com/MaazX67/ferroshell/actions/workflows/build.yml)

## What is inside

| Binary | Role | Status |
|---|---|---:|
| `ferro-shell.exe` | Shell host / watchdog / shell install-restore | active |
| `ferro-desktop.exe` | Desktop surface, wallpaper + desktop icons + right-click actions | active |
| `ferro-taskbar.exe` | Taskbar, running windows, start button, clock, RAM indicator | active |
| `ferro-start.exe` | Start menu, app search/launch, power actions | active |
| `ferro-explorer.exe` | File explorer (drives, folders, files, open/navigate/path) | active |
| `ferro-settings.exe` | System info, shell install/restore, safe-apply controls | active |

## Windows cheezen jo FerroShell replace karta / karega

| Windows component | Status | FerroShell me | Kya benefit |
|---|---:|---|---|
| Explorer.exe (shell host) | active | `ferro-shell.exe` | Chhota native host, watchdog, reversible shell install |
| Taskbar | active | `ferro-taskbar.exe` | Running apps, Start, clock, RAM indicator; no XAML/WebView |
| Desktop | active | `ferro-desktop.exe` | Wallpaper + icons + context actions; direct Win32 draw |
| Start Menu | active | `ferro-start.exe` | Fast app search/launch, power actions |
| File Explorer | active | `ferro-explorer.exe` | Drives/folders/files/path/nav; light native UI |
| Settings (shell/settings surface) | active | `ferro-settings.exe` | Shell control + system/RAM info |
| Windows Search UI surface | planned | Start search inside `ferro-start` | Fast local app search, no heavy web suggestions |
| Tray/Action center surface | planned | taskbar tray module | Native icons/clock/volume/network/battery |
| Run dialog / launcher | planned | start/run module | Instant launch |
| Notification/toast surface | planned | native notification module | Lightweight |
| Store app surface (heavy UI) | planned (light) | native app catalog/launcher (future) | Store *app* ko replace nahi, uska heavy shell surface replace/light karna |
| Lock/logon shell integration | planned | shellhost integration | Controlled, reversible |

> Note: Windows core kernel/services/drivers replace nahi hote. FerroShell shell/UI layer replace karta hai (Explorer/shell surfaces), safely aur reversible tareeqe se.

## Normal Windows vs FerroShell (Rust)

| Metric | Normal Windows shell (Explorer stack) | FerroShell (Rust, native Win32) |
|---|---|---|
| Runtime | Explorer + ShellExperienceHost + StartMenuExperienceHost + Search/UI components + services | Small native `.exe` per component, no web runtime |
| RAM (typical shell surfaces) | Explorer often hundreds of MB across shell pieces on a normal session (varies by system) | Target: single-digit to tens of MB per component (no GC, no Chromium/WebView) |
| CPU when idle | Background indexing/UI/services can wake CPU | Near 0% when idle; redraws on timer/input only |
| Open/start time | Shell components load large frameworks/assets | Native Win32 binary cold start target: ~10-50 ms on SSD (machine dependent) |
| Memory safety | Mixed native/managed codebase, large attack/crash surface | Rust ownership/borrowing prevents whole classes of memory bugs |
| Binary/build | Large OS component set | `opt-level="z"`, LTO, `codegen-units=1`, `strip=true`, `panic="abort"` |
| Dependencies | WinUI/XAML/COM/WebView layers | Direct Win32 APIs (`windows-rs`) |
| Replace/rollback | System components tightly coupled | Reversible: `--install-shell` / `--restore-explorer` |

Numbers above are targets/architecture outcomes, not fake benchmark claims. Actual RAM/ms depend on your PC; the repo is set up so builds are reproducible and measurable.

## Run

```powershell
# Full shell (desktop + taskbar, watchdog)
.\ferro-shell.exe

# Or run components separately
.\ferro-desktop.exe
.\ferro-taskbar.exe
.\ferro-start.exe
.\ferro-explorer.exe
.\ferro-settings.exe
```

## Replace Windows shell (safe, reversible)

This replaces the Winlogon shell entry point only. It does **not** delete Explorer/system files.

```powershell
# Run as Administrator
.\ferro-shell.exe --install-shell
```

Restore Explorer:

```powershell
# Run as Administrator
.\ferro-shell.exe --restore-explorer
```

After install, sign out and sign back in. Test first. Keep Explorer as fallback until FerroShell is approved for your setup.

## Build (cloud)

GitHub Actions builds every push to `main` on `windows-latest` and publishes a rolling download at:

- https://github.com/MaazX67/ferroshell/releases/tag/latest

Tag a version to publish a stable release:

```powershell
git tag v0.1.0
git push origin v0.1.0
```

## Local build (optional)

```powershell
cargo build --workspace --release
```

Requires Rust stable (`x86_64-pc-windows-msvc`).

## Architecture

```text
crates/
  shell-core/   shared window/config/app/system helpers
  shellhost/    ferro-shell (bootstrap + watchdog + install/restore)
  desktop/      ferro-desktop
  taskbar/      ferro-taskbar
  startmenu/    ferro-start
  explorer/     ferro-explorer
  settings/     ferro-settings
```

## Roadmap

- [x] Native taskbar with running windows + clock + RAM indicator
- [x] Desktop surface with wallpaper/icons/actions
- [x] Start menu with app search + power actions
- [x] File explorer (drives/folders/files)
- [x] Settings + shell install/restore
- [x] Cloud build + rolling release + tagged release
- [ ] Tray icons (Shell_NotifyIcon bridge)
- [ ] Real wallpaper rendering (WIC/GDI+)
- [ ] Desktop icon bitmaps / shell COM integration
- [ ] File operations (copy/move/rename/recycle bin UI)
- [ ] Volume/network/battery flyouts
- [ ] Multi-monitor taskbar
- [ ] Installer/MSI

## License

MIT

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

## Why Rust

The Windows shell stack carries heavy runtime cost. FerroShell's goal is the opposite: small native binaries with predictable memory use.

| Area | Typical Windows shell stack | FerroShell direction |
|---|---|---|
| Runtime | large system components + web/managed surfaces in places | native Win32 + Rust |
| RAM | high baseline, many background services | small per-component processes, no GC |
| CPU idle | background activity | draw/update only when needed |
| Binary size | large installed footprint | release build uses `opt-level=z`, LTO, strip, `panic=abort` |
| Safety | manual memory risks in native code | Rust memory safety for most shell logic |

Real numbers depend on machine and which components are running; the repo is built to make that measurable and improvable.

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

<div align="center">

# FerroShell

**A Windows shell, rebuilt in Rust.**  
Fast. Tiny. Native. No Electron. No web runtime.

[![Build](https://github.com/MaazX67/ferroshell/actions/workflows/build.yml/badge.svg)](https://github.com/MaazX67/ferroshell/actions/workflows/build.yml)
[![Release](https://img.shields.io/github/v/release/MaazX67/ferroshell?label=download)](https://github.com/MaazX67/ferroshell/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-black.svg)](LICENSE)

</div>

---

FerroShell recreates core Windows shell components as native Rust binaries. The goal is simple: same familiar Windows workflow, but with Rust-level performance, low RAM use, and no background bloat.

## Why Rust

| Windows shell piece | Typical cost | FerroShell target |
|---|---:|---:|
| Shell UI runtime | Heavy (WebView/managed stacks) | Native Win32 + Rust |
| RAM overhead | High / GC spikes | Low, predictable |
| Startup | Slow cold start | Instant native launch |
| Crash surface | Large runtime | Small, typed, memory-safe |

Rust gives memory safety without a garbage collector, direct Win32 access, and tiny release binaries.

## Components

| Component | Binary | Status | What it does |
|---|---|---:|---|
| Taskbar | `ferro-taskbar.exe` | active | Native topmost taskbar shell (bottom dock), Win32 window |
| Start Menu | `ferro-start.exe` | scaffold | App launcher / search surface |
| Explorer | `ferro-explorer.exe` | scaffold | File shell replacement |
| Core | `shell-core` | active | Shared config/types/window model |

## Download

No local build needed.

1. Open **[Releases](https://github.com/MaazX67/ferroshell/releases/latest)** and download `ferroshell-windows-x64.zip`.
2. Or grab the latest cloud build artifact from **[Actions](https://github.com/MaazX67/ferroshell/actions/workflows/build.yml)**.

## Run (Taskbar preview)

```powershell
.\ferro-taskbar.exe
```

The taskbar runs as a native topmost Win32 window. Exit with Task Manager / close signal (full tray controls coming).

## Replace Windows Shell (advanced)

FerroShell can be set as the Windows logon shell after it is stable.

```powershell
# Run as Administrator - replaces Explorer as the default shell for current machine
Set-ItemProperty -Path "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon" -Name "Shell" -Value "C:\FerroShell\ferro-taskbar.exe"
```

Restore Explorer:

```powershell
Set-ItemProperty -Path "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon" -Name "Shell" -Value "explorer.exe"
```

> Do not delete Explorer/system shell files. Replace the shell entry point only. Keep Explorer as fallback until FerroShell is stable.

## Build locally (optional)

```powershell
cargo build --workspace --release
```

Requires Rust stable (`x86_64-pc-windows-msvc`).

## Cloud builds

Every push builds on `windows-latest` via GitHub Actions. Tag a version (`v0.1.0`) to publish a Release with downloadable ZIP.

## Roadmap

- [x] Native Win32 taskbar window
- [x] Workspace + cloud build + release pipeline
- [ ] Running app buttons / window switcher
- [ ] Start menu (search + pinned apps)
- [ ] Tray, clock, volume, network, battery
- [ ] File explorer (fast, native)
- [ ] Settings panels
- [ ] Shell replacement installer (safe, reversible)
- [ ] Low-RAM mode / performance HUD

## License

MIT

<div align="center">

<img src="assets/banner.svg" alt="GullDock — featherweight floating dock &amp; app launcher for Windows 11" width="100%"/>

<br/>

[![Build & Release](https://github.com/neverjoskiy/gulldock/actions/workflows/build.yml/badge.svg)](https://github.com/neverjoskiy/gulldock/actions/workflows/build.yml)
[![Release](https://img.shields.io/github/v/release/neverjoskiy/gulldock?logo=github)](https://github.com/neverjoskiy/gulldock/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/neverjoskiy/gulldock/total?logo=download)](https://github.com/neverjoskiy/gulldock/releases)
[![Platform](https://img.shields.io/badge/platform-Windows%2011%20x64-0078D4?logo=windows11&logoColor=white)](https://github.com/neverjoskiy/gulldock)
[![Made with Rust](https://img.shields.io/badge/made%20with-Rust-DEA584?logo=rust&logoColor=white)](https://www.rust-lang.org)
[![Theme](https://img.shields.io/badge/theme-Catppuccin%20Mocha-cba6f7)](https://github.com/catppuccin/catppuccin)
[![License: MIT](https://img.shields.io/github/license/neverjoskiy/gulldock)](LICENSE)

*Replaces the native taskbar while it runs. Restores it the moment you quit — even after a crash.*

*Built with [Slint](https://slint.dev) · WinAPI via [`windows-rs`](https://github.com/microsoft/windows-rs) · No WebView, no Electron, no runtime dependencies.*

</div>

---

## ✨ Highlights

| | |
| --- | --- |
| ⚡ **Featherweight** | One small `.exe`, GPU-accelerated rendering, ~no idle CPU. No WebView, no Electron, no .NET. |
| 🚀 **Instant launcher** | A standalone `Win` press opens a pre-loaded app search. Every `Win+…` combo still reaches Windows untouched. |
| 🧲 **Taskbar swap with a safety net** | A `Drop` guard, a panic hook and a console control handler guarantee `Shell_TrayWnd` comes back — normal exit, Ctrl+C or crash. |
| 🪟 **Live window dock** | Every visible top-level window appears in the dock (UWP cloaked hosts and tool windows are filtered out). Click to focus or restore; the active window gets a glowing indicator. |
| 📊 **Status pills** | Clock, date, CPU and RAM refreshed every second. |
| 🔋 **Power menu** | Sleep, Restart, Shutdown and Quit — right in the launcher. |
| 🎨 **Catppuccin Mocha** | Soft, pastel dark theme with rounded pill corners and hover transitions. |

---

## 📸 Preview

```
        ╭────────────────────────────────────────────────────────────────╮
        │  ✦  [FE] [Ed] [St] [Te]   "README.md — gulldock"   14:32  7/41 │
        ╰────────────────────────────────────────────────────────────────╯
                floating pill · bottom center · Catppuccin Mocha
```

> Screenshots will be added soon — grab a build and see it live.

---

## 🎨 Design — Catppuccin Mocha

| Chip | Name | Used for |
| --- | --- | --- |
| ![#1e1e2e](https://img.shields.io/badge/-1e1e2e-1e1e2e?style=flat-square) | **Base** `#1e1e2e` | Dock & launcher background |
| ![#181825](https://img.shields.io/badge/-181825-181825?style=flat-square) | **Mantle** `#181825` | Status pills |
| ![#313244](https://img.shields.io/badge/-313244-313244?style=flat-square) | **Surface** `#313244` | Buttons at rest |
| ![#45475a](https://img.shields.io/badge/-45475a-45475a?style=flat-square) | **Surface 1** `#45475a` | Hover state & borders |
| ![#cdd6f4](https://img.shields.io/badge/-cdd6f4-cdd6f4?style=flat-square) | **Text** `#cdd6f4` | Primary text |
| ![#a6adc8](https://img.shields.io/badge/-a6adc8-a6adc8?style=flat-square) | **Subtext** `#a6adc8` | Secondary text, hints |
| ![#cba6f7](https://img.shields.io/badge/-cba6f7-cba6f7?style=flat-square) | **Mauve** `#cba6f7` | Accent, active-window glow, launcher trigger |
| ![#89b4fa](https://img.shields.io/badge/-89b4fa-89b4fa?style=flat-square) | **Blue** `#89b4fa` | CPU stat |
| ![#f38ba8](https://img.shields.io/badge/-f38ba8-f38ba8?style=flat-square) | **Red** `#f38ba8` | Shutdown action |
| ![#a6e3a1](https://img.shields.io/badge/-a6e3a1-a6e3a1?style=flat-square) | **Green** `#a6e3a1` | Reserved for success states |

---

## 📥 Installation

### From Releases (recommended)

1. Go to the [latest release](https://github.com/neverjoskiy/gulldock/releases/latest).
2. Download `gulldock.exe` (or the `.zip` bundle).
3. Verify integrity if you want — `SHA256SUMS.txt` ships with every release.
4. Run it. The native taskbar hides and the GullDock pill appears at the bottom of the screen.

Every push to `main` automatically re-publishes the release for the current version from `Cargo.toml`, so the *latest* release is always up to date. Pushing a tag like `v0.2.0` creates a pinned release for it.

### From CI (bleeding edge)

Every build on `main` uploads a `gulldock` artifact — open the [workflow runs](https://github.com/neverjoskiy/gulldock/actions/workflows/build.yml), pick the newest green run, download the artifact.

---

## ⌨️ Usage

### Keybindings

| Key | Action |
| --- | --- |
| <kbd>Win</kbd> (pressed alone) | Toggle the launcher |
| <kbd>Win</kbd> + anything | Normal Windows shortcut (`Win+R`, `Win+E`, `Win+D`, `Win+Shift+S`, …) |
| <kbd>↑</kbd> / <kbd>↓</kbd> | Move launcher selection |
| <kbd>Enter</kbd> | Launch the selected app |
| <kbd>Esc</kbd> | Close the launcher |

### Command-line flags

| Flag | Effect |
| --- | --- |
| `--restore` | Show the native taskbar again and exit |
| `--no-hide-taskbar` | Run GullDock next to the native taskbar |

### Start with Windows

Press <kbd>Win+R</kbd>, type `shell:startup`, press <kbd>Enter</kbd> and drop a shortcut to `gulldock.exe` into the folder that opens.

### How the Win-key hook works

A low-level keyboard hook (`WH_KEYBOARD_LL`) runs on its own thread and watches `VK_LWIN` / `VK_RWIN`. If `Win` goes down and up with **no other key in between**, the key-up event is swallowed (the Start menu never opens) and the launcher toggles instead. If any other key was pressed while `Win` was held, every event of that combination is passed to Windows unchanged — system shortcuts keep working.

---

## 🛟 Recovery

GullDock restores the taskbar on normal exit, Ctrl+C, and panics. If the process was force-killed (`taskkill /f`) and the taskbar stayed hidden:

```
gulldock.exe --restore
```

or simply start GullDock again and quit it normally.

---

## 🏗️ Architecture

```
gulldock/
├── ui/main.slint        # DockWindow + LauncherWindow, Catppuccin Mocha palette
├── build.rs             # Slint compiler entry point
└── src/
    ├── main.rs          # window wiring, callbacks, 1 s refresh timer, screen placement
    ├── taskbar.rs       # Shell_TrayWnd hide/restore + TaskbarGuard (Drop) + panic/console hooks
    ├── hook.rs          # WH_KEYBOARD_LL hook thread + standalone-Win detection
    ├── apps.rs          # Start Menu .lnk scan, ShellExecuteW launch, EnumWindows window list
    └── wide.rs          # UTF-16 string helper for WinAPI calls
```

| Crate | Role |
| --- | --- |
| [`slint`](https://crates.io/crates/slint) | Declarative UI, GPU-accelerated (winit + femtovg) |
| [`windows`](https://crates.io/crates/windows) | WinAPI bindings: taskbar, keyboard hook, window enumeration, shell |
| [`sysinfo`](https://crates.io/crates/sysinfo) | CPU & RAM usage |
| [`walkdir`](https://crates.io/crates/walkdir) | Recursive Start Menu shortcut scan |
| [`slint-build`](https://crates.io/crates/slint-build) | Compiles the UI at build time |

**Safety design:** the taskbar handles are stored in a `static` `Mutex<Vec<isize>>`; three independent paths (`Drop` on the guard, the global panic hook, the console control handler) call the same idempotent, panic-free `restore()`.

---

## 🔨 Building from source

```
git clone https://github.com/neverjoskiy/gulldock
cd gulldock
cargo build --release
```

Requirements: Windows 10/11 and the latest stable Rust toolchain. Release profile uses `lto`, `strip` and `codegen-units = 1` — `panic = "unwind"` must stay (the `Drop` guard depends on unwinding).

---

## 🗺️ Roadmap

- [ ] Extracted app icons in the dock and launcher
- [ ] Config file (`toml`): pinned apps, hotkey, position, theme
- [ ] System tray icon with quick actions
- [ ] Multi-monitor dock support
- [ ] Acrylic / Mica backdrop via `window-vibrancy`

---

## 🤝 Contributing

Issues and PRs are welcome. If you change WinAPI or Slint code, remember: this repo compiles **only on CI** — push and let the workflow validate it.

---

## 🙏 Acknowledgements

- [Slint](https://slint.dev) — the UI framework
- [Catppuccin](https://github.com/catppuccin/catppuccin) — the pastel theme family
- [windows-rs](https://github.com/microsoft/windows-rs) — safe(-ish) WinAPI bindings
- Inspired by macOS docks, [Waybar](https://github.com/Alexays/Waybar) and Hyprland ricing setups

## 📄 License

[MIT](LICENSE) © neverjoskiy

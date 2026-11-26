# GullDock

A sleek, ultra-light floating dockbar and application launcher for Windows 11, written in pure Rust with the [Slint](https://slint.dev) UI framework. Styled in **Catppuccin Mocha**.

> GullDock hides the native Windows taskbar while it runs and restores it on exit.

## Features

- **Taskbar replacement** - hides `Shell_TrayWnd` and every `Shell_SecondaryTrayWnd`. A `Drop` guard, a panic hook and a console control handler restore them on exit or crash.
- **Win key launcher** - a low-level keyboard hook detects a standalone `Win` press and toggles the launcher. `Win+R`, `Win+E`, `Win+D` and other combos are passed through untouched.
- **Floating dock** - frameless, always-on-top pill at the bottom center of the primary monitor: launcher button, pinned apps, running windows, clock and CPU/RAM usage.
- **Launcher** - search over every `.lnk` in the system and user Start Menu, keyboard navigation (`Up`/`Down`/`Enter`/`Esc`), and power actions (Sleep, Restart, Shutdown, Quit).

## Keybindings

| Key | Action |
| --- | --- |
| `Win` (alone) | Toggle launcher |
| `Up` / `Down` | Move selection |
| `Enter` | Launch selected app |
| `Esc` | Close launcher |
| `Win` + anything | Normal Windows shortcut |

## Download a build

Every push to `main` runs the [Build](.github/workflows/build.yml) workflow. Open the workflow run on GitHub and download the `gulldock` artifact, or trigger a build manually with **Run workflow**.

## Options

| Flag | Effect |
| --- | --- |
| `--restore` | Show the native taskbar again and exit |
| `--no-hide-taskbar` | Run GullDock next to the native taskbar |

## Notes

- Sleep uses `powrprof.dll,SetSuspendState`, which hibernates instead when hibernation is enabled.
- The launcher shows the eight best matches.

## Building from source

```
cargo build --release
```

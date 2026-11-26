//! Native taskbar hiding with guaranteed restore.
//!
//! SAFETY RULES (read before editing):
//! - `restore()` must never panic and must be idempotent: it is called from `Drop`,
//!   from the panic hook and from the console control handler.
//! - Window handles are stored as `isize` so the state can live in a `static`
//!   (raw pointers are not `Sync`).
//! - Never add `panic = "abort"` to the release profile, or `TaskbarGuard::drop`
//!   will not run.

use std::sync::Mutex;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{BOOL, HWND};
use windows::Win32::System::Console::{
    AttachConsole, SetConsoleCtrlHandler, ATTACH_PARENT_PROCESS, CTRL_BREAK_EVENT, CTRL_C_EVENT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, FindWindowW, IsWindow, ShowWindow, SW_HIDE, SW_SHOW,
};

use crate::wide::Wide;

/// Taskbar windows we hid, as raw handle values.
static HIDDEN: Mutex<Vec<isize>> = Mutex::new(Vec::new());

const TRAY_CLASS: &str = "Shell_TrayWnd";
const SECONDARY_TRAY_CLASS: &str = "Shell_SecondaryTrayWnd";
const MAX_SECONDARY_BARS: usize = 16;

fn as_hwnd(raw: isize) -> HWND {
    HWND(raw as *mut _)
}

/// Find the main taskbar and every secondary-monitor taskbar.
fn find_taskbars() -> Vec<isize> {
    let mut found: Vec<isize> = Vec::new();

    let tray = Wide::new(TRAY_CLASS);
    // FindWindowW returns Err when no such window exists.
    if let Ok(main) = unsafe { FindWindowW(tray.pcwstr(), PCWSTR::null()) } {
        found.push(main.0 as isize);
    }

    let secondary = Wide::new(SECONDARY_TRAY_CLASS);
    let mut previous = HWND(std::ptr::null_mut());
    for _ in 0..MAX_SECONDARY_BARS {
        let bar = unsafe {
            FindWindowExW(HWND(std::ptr::null_mut()), previous, secondary.pcwstr(), PCWSTR::null())
        };
        match bar {
            Ok(bar) => {
                found.push(bar.0 as isize);
                previous = bar;
            }
            Err(_) => break,
        }
    }

    found
}

/// Hide the native taskbars.
pub fn hide() {
    let found = find_taskbars();

    for raw in &found {
        unsafe {
            let _ = ShowWindow(as_hwnd(*raw), SW_HIDE);
        }
    }

    if let Ok(mut hidden) = HIDDEN.lock() {
        for raw in found {
            if !hidden.contains(&raw) {
                hidden.push(raw);
            }
        }
    }
}

/// Restore every taskbar window that was hidden. Idempotent and panic-free.
pub fn restore() {
    let hidden: Vec<isize> = match HIDDEN.lock() {
        Ok(mut guard) => std::mem::take(&mut *guard),
        Err(poisoned) => std::mem::take(&mut *poisoned.into_inner()),
    };

    for raw in &hidden {
        unsafe {
            let hwnd = as_hwnd(*raw);
            if IsWindow(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_SHOW);
            }
        }
    }
}

/// Find the taskbars by class name and show them, whatever hid them.
pub fn restore_by_class() {
    for raw in find_taskbars() {
        unsafe {
            let _ = ShowWindow(as_hwnd(raw), SW_SHOW);
        }
    }
    restore();
}

/// Owns the hidden taskbar. It is restored automatically when this value is dropped.
pub struct TaskbarGuard;

impl TaskbarGuard {
    /// Hide the taskbars and return the guard that owns them.
    pub fn install() -> Self {
        hide();
        TaskbarGuard
    }
}

impl Drop for TaskbarGuard {
    fn drop(&mut self) {
        restore();
    }
}

/// Restore the taskbar from inside a panic, then chain to the previous hook.
pub fn install_panic_hook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        restore();
        previous(info);
    }));
}

unsafe extern "system" fn control_handler(event: u32) -> BOOL {
    restore();
    BOOL::from(event == CTRL_C_EVENT || event == CTRL_BREAK_EVENT)
}

/// Receive Ctrl+C / Ctrl+Break when GullDock was started from a terminal.
///
/// A GUI-subsystem process has no console of its own, so we attach to the parent's
/// console if there is one. Started from Explorer this simply does nothing.
pub fn install_console_handler() {
    unsafe {
        if AttachConsole(ATTACH_PARENT_PROCESS).is_ok() {
            let _ = SetConsoleCtrlHandler(Some(control_handler), BOOL::from(true));
        }
    }
}

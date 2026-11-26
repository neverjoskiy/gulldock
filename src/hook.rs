//! Low-level keyboard hook: a standalone press of the `Win` key toggles the launcher.
//!
//! Win + any other key is a normal Windows shortcut: every event of such a
//! combination is passed through with `CallNextHookEx` and the launcher ignores it.
//!
//! Note for windows-rs 0.58: the hook functions live in `Win32::UI::WindowsAndMessaging`,
//! while `VK_LWIN` / `VK_RWIN` stay in `Win32::UI::Input::KeyboardAndMouse`.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

use windows::Win32::Foundation::{HINSTANCE, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_LWIN, VK_RWIN};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetMessageW, SetWindowsHookExW, TranslateMessage,
    UnhookWindowsHookEx, HC_ACTION, KBDLLHOOKSTRUCT, LLKHF_INJECTED, MSG, WH_KEYBOARD_LL,
    WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP,
};

/// A physical `Win` key is currently held.
static WIN_DOWN: AtomicBool = AtomicBool::new(false);
/// Another key was pressed while `Win` was held (so this is a shortcut, not a standalone press).
static COMBO: AtomicBool = AtomicBool::new(false);
static ON_STANDALONE_PRESS: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();

/// Start the keyboard hook on a dedicated thread. `on_standalone_press` is called
/// (from the hook thread) whenever `Win` is pressed and released alone.
pub fn spawn<F>(on_standalone_press: F)
where
    F: Fn() + Send + Sync + 'static,
{
    let _ = ON_STANDALONE_PRESS.set(Box::new(on_standalone_press));
    std::thread::Builder::new()
        .name("keyboard-hook".into())
        .spawn(hook_thread)
        .expect("failed to spawn keyboard hook thread");
}

fn hook_thread() {
    unsafe {
        // A low-level hook needs the module handle of the code that contains the procedure.
        let module = match GetModuleHandleW(None) {
            Ok(module) => module,
            Err(_) => return,
        };

        let hook =
            match SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_proc), HINSTANCE(module.0), 0) {
                Ok(hook) => hook,
                Err(_) => return,
            };

        let mut message = MSG::default();
        // GetMessageW returns 0 on WM_QUIT and -1 on error.
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }

        let _ = UnhookWindowsHookEx(hook);
    }
}

unsafe extern "system" fn keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let info = &*(lparam.0 as *const KBDLLHOOKSTRUCT);

        // Only react to real keyboard input, never to software-generated events.
        if (info.flags & LLKHF_INJECTED).0 == 0 {
            let is_win = info.vkCode == VK_LWIN.0 as u32 || info.vkCode == VK_RWIN.0 as u32;

            match wparam.0 as u32 {
                WM_KEYDOWN | WM_SYSKEYDOWN => {
                    if is_win {
                        WIN_DOWN.store(true, Ordering::SeqCst);
                        COMBO.store(false, Ordering::SeqCst);
                    } else if WIN_DOWN.load(Ordering::SeqCst) {
                        COMBO.store(true, Ordering::SeqCst);
                    }
                }

                WM_KEYUP | WM_SYSKEYUP => {
                    if is_win {
                        let was_down = WIN_DOWN.swap(false, Ordering::SeqCst);
                        let was_combo = COMBO.swap(false, Ordering::SeqCst);
                        if was_down && !was_combo {
                            // Standalone press: swallow the event so the Start menu does not open.
                            if let Some(callback) = ON_STANDALONE_PRESS.get() {
                                callback();
                            }
                            return LRESULT(1);
                        }
                    }
                }

                _ => {}
            }
        }
    }

    CallNextHookEx(None, code, wparam, lparam)
}

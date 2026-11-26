//! Start Menu scanning, launching, and enumeration of running top-level windows.

use std::path::{Path, PathBuf};

use walkdir::WalkDir;
use windows::Win32::Foundation::{BOOL, HWND, LPARAM};
use windows::core::PCWSTR;
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindow, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW,
    GetWindowThreadProcessId, IsIconic, IsWindowVisible, SetForegroundWindow, ShowWindow,
    GWL_EXSTYLE, GW_OWNER, SW_RESTORE, SW_SHOWNORMAL, WS_EX_TOOLWINDOW,
};

use crate::wide::{to_string, Wide};

/// One launchable Start Menu entry.
#[derive(Clone, Debug)]
pub struct AppInfo {
    pub name: String,
    /// Full path of the `.lnk` file.
    pub path: PathBuf,
}

/// One open top-level application window.
#[derive(Clone, Debug)]
pub struct RunningWindow {
    /// Raw `HWND` value.
    pub handle: isize,
    pub title: String,
}

/// Apps shown in the dock when they exist in the Start Menu.
pub const PINNED_APPS: &[&str] = &[
    "File Explorer",
    "Microsoft Edge",
    "Settings",
    "Terminal",
    "Microsoft Store",
];

/// Recursively collect every `.lnk` file below `root`.
fn collect_shortcuts(root: &Path, out: &mut Vec<PathBuf>) {
    if !root.is_dir() {
        return;
    }
    for entry in WalkDir::new(root).max_depth(4).follow_links(false).into_iter().flatten() {
        let path = entry.path();
        if path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("lnk")) && path.is_file() {
            out.push(path.to_path_buf());
        }
    }
}

/// Scan the system and user Start Menu folders. De-duplicated by name (case-insensitive).
pub fn scan_start_menu() -> Vec<AppInfo> {
    let mut files = Vec::new();

    if let Some(program_data) = std::env::var_os("ProgramData") {
        collect_shortcuts(
            &PathBuf::from(program_data).join(r"Microsoft\Windows\Start Menu\Programs"),
            &mut files,
        );
    }
    if let Some(app_data) = std::env::var_os("APPDATA") {
        collect_shortcuts(
            &PathBuf::from(app_data).join(r"Microsoft\Windows\Start Menu\Programs"),
            &mut files,
        );
    }

    let mut apps: Vec<AppInfo> = Vec::new();
    for path in files {
        let name = match path.file_stem().and_then(|s| s.to_str()) {
            Some(name) if !name.is_empty() => name.to_string(),
            _ => continue,
        };
        if apps.iter().any(|app| app.name.eq_ignore_ascii_case(&name)) {
            continue;
        }
        apps.push(AppInfo { name, path });
    }
    apps.sort_by_key(|app| app.name.to_lowercase());
    apps
}

/// Open a file, shortcut or URI with its default handler.
pub fn launch(target: &str) {
    let target = Wide::new(target);
    let verb = Wide::new("open");
    unsafe {
        let _ = ShellExecuteW(
            HWND(std::ptr::null_mut()),
            verb.pcwstr(),
            target.pcwstr(),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
    }
}

/// Bring a window to the front, restoring it first if it is minimized.
pub fn focus_window(handle: isize) {
    let hwnd = HWND(handle as *mut _);
    unsafe {
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }
        let _ = SetForegroundWindow(hwnd);
    }
}

/// Return how well `query` matches `name`; higher is better, `None` means no match.
/// 0 = empty query, 3 = name starts with query, 2 = name contains query, 1 = subsequence.
pub fn match_score(query: &str, name: &str) -> Option<u8> {
    let query: Vec<char> = query.chars().filter(|c| !c.is_whitespace()).collect();
    if query.is_empty() {
        return Some(0);
    }
    let haystack: Vec<char> = name.to_lowercase().chars().collect();
    let needle: Vec<char> = query.iter().map(|c| c.to_lowercase().next().unwrap_or(*c)).collect();
    if needle.len() > haystack.len() {
        return None;
    }

    if let Some(pos) = haystack.windows(needle.len()).position(|window| window == needle.as_slice()) {
        return Some(if pos == 0 { 3 } else { 2 });
    }

    // Subsequence match: every query character appears in order.
    let mut cursor = 0usize;
    for &c in &needle {
        match haystack[cursor..].iter().position(|&h| h == c) {
            Some(offset) => cursor += offset + 1,
            None => return None,
        }
    }
    Some(1)
}

unsafe extern "system" fn collect_window(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let out = &mut *(lparam.0 as *mut Vec<RunningWindow>);

    if !IsWindowVisible(hwnd).as_bool() {
        return BOOL::from(true);
    }

    // Skip owned (dialog / popup) windows. GetWindow returns Err when there is
    // no window of the requested relation (NULL handle).
    if GetWindow(hwnd, GW_OWNER).is_ok() {
        return BOOL::from(true);
    }

    // Skip tool windows (including GullDock's own dock and launcher).
    if GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 != 0 {
        return BOOL::from(true);
    }

    // Skip cloaked UWP host windows: they are technically "visible" but not on screen.
    let mut cloaked: u32 = 0;
    let _ = DwmGetWindowAttribute(
        hwnd,
        DWMWA_CLOAKED,
        &mut cloaked as *mut u32 as *mut _,
        std::mem::size_of::<u32>() as u32,
    );
    if cloaked != 0 {
        return BOOL::from(true);
    }

    let mut process_id: u32 = 0;
    GetWindowThreadProcessId(hwnd, Some(&mut process_id));
    if process_id == std::process::id() {
        return BOOL::from(true);
    }

    let length = GetWindowTextLengthW(hwnd) as usize;
    if length == 0 {
        return BOOL::from(true);
    }
    let mut buffer = vec![0u16; length + 1];
    let copied = GetWindowTextW(hwnd, &mut buffer) as usize;
    if copied == 0 {
        return BOOL::from(true);
    }
    buffer.truncate(copied);

    out.push(RunningWindow {
        handle: hwnd.0 as isize,
        title: to_string(&buffer),
    });

    BOOL::from(true)
}

/// List the visible top-level application windows on the desktop.
pub fn running_windows() -> Vec<RunningWindow> {
    let mut windows: Vec<RunningWindow> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(collect_window), LPARAM(&mut windows as *mut _ as isize));
    }
    windows
}

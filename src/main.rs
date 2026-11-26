#![windows_subsystem = "windows"]
//! GullDock: floating dockbar and launcher for Windows 11.

slint::include_modules!();

mod apps;
mod hook;
mod taskbar;
mod wide;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::Duration;

use slint::{ComponentHandle, PhysicalPosition, SharedString, Timer, TimerMode};
use sysinfo::System;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN,
};

use apps::{AppInfo, RunningWindow};

/// Logical size of the dock, in Slint pixels (same values as in ui/main.slint).
const DOCK_WIDTH: f32 = 860.0;
const DOCK_HEIGHT: f32 = 64.0;
const DOCK_BOTTOM_MARGIN: f32 = 14.0;
/// Logical size of the launcher card, in Slint pixels.
const LAUNCHER_WIDTH: f32 = 640.0;
const LAUNCHER_HEIGHT: f32 = 440.0;
/// Gap between the top of the dock and the bottom of the launcher.
const LAUNCHER_GAP: f32 = 12.0;
/// Window ids are offset by this value so they never collide with pinned-app ids.
const WINDOW_ID_BASE: i32 = 100_000;
const MAX_RESULTS: usize = 8;

const WEEKDAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

static LAUNCHER_VISIBLE: AtomicBool = AtomicBool::new(false);

/// What the dock shows for a click on item `id`.
struct DockTargets {
    pinned: Vec<AppInfo>,
    windows: Vec<isize>,
}

struct LauncherState {
    apps: Arc<Vec<AppInfo>>,
    results: Vec<AppInfo>,
}

impl LauncherState {
    fn search(&mut self, query: &str) {
        let mut scored: Vec<(u8, AppInfo)> = self
            .apps
            .iter()
            .filter_map(|app| apps::match_score(query, &app.name).map(|score| (score, app.clone())))
            .collect();
        // A stable sort keeps alphabetical order among equally good matches.
        scored.sort_by(|a, b| b.0.cmp(&a.0));
        self.results = scored.into_iter().take(MAX_RESULTS).map(|(_, app)| app).collect();
    }
}

/// Two-letter label used for pinned apps, so the dock stays compact.
fn monogram(title: &str) -> String {
    let mut label = String::new();
    for (index, c) in title.chars().filter(|c| c.is_alphanumeric()).take(2).enumerate() {
        if index == 0 {
            label.extend(c.to_uppercase());
        } else {
            label.push(c);
        }
    }
    if label.is_empty() {
        "?".to_string()
    } else {
        label
    }
}

/// Truncate long window titles for the dock.
fn shorten(title: &str, max: usize) -> String {
    if title.chars().count() <= max {
        return title.to_string();
    }
    let cut: String = title.chars().take(max.saturating_sub(1)).collect();
    format!("{cut}\u{2026}")
}

fn local_time() -> (String, String) {
    let now = unsafe { GetLocalTime() };
    let clock = format!("{:02}:{:02}", now.wHour, now.wMinute);
    let weekday = WEEKDAYS[(now.wDayOfWeek % 7) as usize];
    let month = MONTHS[(now.wMonth.saturating_sub(1) % 12) as usize];
    (clock, format!("{weekday} {:02} {month}", now.wDay))
}

/// Center a Slint window horizontally on the primary monitor, `bottom_gap` above its bottom edge.
fn place(window: &slint::Window, logical_width: f32, logical_height: f32, bottom_gap: f32) {
    let scale = window.scale_factor();
    let (screen_w, screen_h) =
        unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
    let width = (logical_width * scale).round() as i32;
    let height = (logical_height * scale).round() as i32;
    let gap = (bottom_gap * scale).round() as i32;
    let x = (screen_w - width) / 2;
    let y = screen_h - height - gap;
    window.set_position(PhysicalPosition::new(x, y));
}

fn to_launcher_items(results: &[AppInfo]) -> Vec<LauncherItem> {
    results
        .iter()
        .enumerate()
        .map(|(index, app)| LauncherItem {
            id: index as i32,
            title: SharedString::from(app.name.as_str()),
            path: SharedString::from(app.path.to_string_lossy().to_string()),
        })
        .collect()
}

fn to_dock_items(pinned: &[AppInfo], windows: &[RunningWindow], foreground: isize) -> Vec<DockItem> {
    let mut items = Vec::with_capacity(pinned.len() + windows.len());
    for (index, app) in pinned.iter().enumerate() {
        items.push(DockItem {
            id: index as i32,
            title: SharedString::from(app.name.as_str()),
            label: SharedString::from(monogram(&app.name)),
            running: false,
            active: false,
        });
    }
    for (index, window) in windows.iter().enumerate() {
        items.push(DockItem {
            id: WINDOW_ID_BASE + index as i32,
            title: SharedString::from(window.title.as_str()),
            label: SharedString::from(shorten(&window.title, 22)),
            running: true,
            active: window.handle == foreground,
        });
    }
    items
}

fn pin_apps(apps: &[AppInfo]) -> Vec<AppInfo> {
    apps::PINNED_APPS
        .iter()
        .filter_map(|name| apps.iter().find(|app| app.name.eq_ignore_ascii_case(name)).cloned())
        .collect()
}

fn run_power_command(program: &str, args: &[&str]) {
    use std::os::windows::process::CommandExt;
    // CREATE_NO_WINDOW: never flash a console window.
    let _ = std::process::Command::new(program)
        .args(args)
        .creation_flags(0x0800_0000)
        .spawn();
}

fn hide_launcher(launcher: &LauncherWindow) {
    LAUNCHER_VISIBLE.store(false, Ordering::SeqCst);
    let _ = launcher.hide();
}

fn show_launcher(launcher: &LauncherWindow) {
    launcher.set_query(SharedString::from(""));
    launcher.set_selected(0);
    let _ = launcher.show();
    place(
        &launcher.window(),
        LAUNCHER_WIDTH,
        LAUNCHER_HEIGHT,
        DOCK_BOTTOM_MARGIN + DOCK_HEIGHT + LAUNCHER_GAP,
    );
    LAUNCHER_VISIBLE.store(true, Ordering::SeqCst);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();

    // Recovery switch: show the native taskbar again and exit.
    if args.iter().any(|arg| arg == "--restore") {
        taskbar::restore_by_class();
        return;
    }
    let hide_taskbar = !args.iter().any(|arg| arg == "--no-hide-taskbar");

    // Safety net first: from here on the taskbar must come back no matter how we exit.
    taskbar::install_panic_hook();
    taskbar::install_console_handler();
    let _guard = if hide_taskbar {
        Some(taskbar::TaskbarGuard::install())
    } else {
        None
    };

    let dock = DockWindow::new().expect("failed to create the dock window");
    let launcher = LauncherWindow::new().expect("failed to create the launcher window");
    let launcher_weak = launcher.as_weak();
    let dock_weak = dock.as_weak();

    // The Start Menu scan runs off the UI thread so the dock shows immediately.
    let (app_tx, app_rx) = mpsc::channel::<Vec<AppInfo>>();
    std::thread::spawn(move || {
        let _ = app_tx.send(apps::scan_start_menu());
    });

    let launcher_state = Rc::new(RefCell::new(LauncherState {
        apps: Arc::new(Vec::new()),
        results: Vec::new(),
    }));
    let dock_targets = Rc::new(RefCell::new(DockTargets {
        pinned: Vec::new(),
        windows: Vec::new(),
    }));

    let dock_items = Rc::new(slint::VecModel::from(Vec::<DockItem>::new()));
    let launcher_items = Rc::new(slint::VecModel::from(Vec::<LauncherItem>::new()));
    dock.set_items(dock_items.clone().into());
    launcher.set_items(launcher_items.clone().into());

    // --------------------------------------------------------------- launcher
    {
        let state = launcher_state.clone();
        let items = launcher_items.clone();
        let weak = launcher_weak.clone();
        launcher.on_query_changed(Box::new(move |query: SharedString| {
            state.borrow_mut().search(query.as_str());
            items.set_vec(to_launcher_items(&state.borrow().results));
            if let Some(ui) = weak.upgrade() {
                ui.set_selected(0);
            }
        }));
    }
    {
        let state = launcher_state.clone();
        let weak = launcher_weak.clone();
        launcher.on_move_selection(Box::new(move |delta: i32| {
            let count = state.borrow().results.len();
            if count > 0 {
                if let Some(ui) = weak.upgrade() {
                    let selected = ui.get_selected();
                    ui.set_selected((selected + delta).rem_euclid(count as i32));
                }
            }
        }));
    }
    {
        let state = launcher_state.clone();
        let weak = launcher_weak.clone();
        launcher.on_launch(Box::new(move |id: i32| {
            let app = state.borrow().results.get(id as usize).cloned();
            if let Some(app) = app {
                apps::launch(&app.path.to_string_lossy());
                if let Some(ui) = weak.upgrade() {
                    hide_launcher(&ui);
                }
            }
        }));
    }
    {
        let weak = launcher_weak.clone();
        launcher.on_dismiss(Box::new(move || {
            if let Some(ui) = weak.upgrade() {
                hide_launcher(&ui);
            }
        }));
    }
    launcher.on_power(Box::new(|action: i32| match action {
        0 => run_power_command("rundll32.exe", &["powrprof.dll,SetSuspendState", "0,1,0"]),
        1 => run_power_command("shutdown.exe", &["/r", "/t", "0"]),
        2 => run_power_command("shutdown.exe", &["/s", "/t", "0"]),
        // Dropping the guard restores the taskbar before the process ends.
        _ => std::process::exit(0),
    }));

    // ------------------------------------------------------------------- dock
    {
        let weak = launcher_weak.clone();
        dock.on_launcher_clicked(Box::new(move || {
            if let Some(ui) = weak.upgrade() {
                show_launcher(&ui);
            }
        }));
    }
    {
        let targets = dock_targets.clone();
        let weak = launcher_weak.clone();
        dock.on_item_clicked(Box::new(move |id: i32| {
            let targets = targets.borrow();
            if id >= WINDOW_ID_BASE {
                if let Some(handle) = targets.windows.get((id - WINDOW_ID_BASE) as usize) {
                    apps::focus_window(*handle);
                    if let Some(ui) = weak.upgrade() {
                        hide_launcher(&ui);
                    }
                }
            } else if let Some(app) = targets.pinned.get(id as usize) {
                apps::launch(&app.path.to_string_lossy());
                if let Some(ui) = weak.upgrade() {
                    hide_launcher(&ui);
                }
            }
        }));
    }

    // ------------------------------------------------------------------- hook
    {
        let weak = launcher_weak.clone();
        hook::spawn(move || {
            let weak = weak.clone();
            let show = !LAUNCHER_VISIBLE.load(Ordering::SeqCst);
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(ui) = weak.upgrade() {
                    if show {
                        show_launcher(&ui);
                    } else {
                        hide_launcher(&ui);
                    }
                }
            });
        });
    }

    // ----------------------------------------------------------------- timer
    let mut system = System::new();
    let mut apps_loaded: Arc<Vec<AppInfo>> = Arc::new(Vec::new());
    let mut pinned: Vec<AppInfo> = Vec::new();
    let refresh = Timer::default();
    {
        let state = launcher_state.clone();
        let targets = dock_targets.clone();
        let items = launcher_items.clone();
        let dock_items = dock_items.clone();
        refresh.start(TimerMode::Repeated, Duration::from_secs(1), move || {
            let Some(dock) = dock_weak.upgrade() else { return };

            // Pick up the Start Menu scan as soon as it finishes.
            if apps_loaded.is_empty() {
                if let Ok(scanned) = app_rx.try_recv() {
                    apps_loaded = Arc::new(scanned);
                    pinned = pin_apps(&apps_loaded);
                    state.borrow_mut().apps = apps_loaded.clone();
                    state.borrow_mut().search("");
                    items.set_vec(to_launcher_items(&state.borrow().results));
                }
            }

            let (clock, date) = local_time();
            dock.set_clock(SharedString::from(clock.as_str()));
            dock.set_date(SharedString::from(date.as_str()));

            system.refresh_cpu_usage();
            system.refresh_memory();
            dock.set_cpu(system.global_cpu_usage().round() as i32);
            let total = system.total_memory();
            dock.set_ram(if total > 0 {
                (system.used_memory() as f32 / total as f32 * 100.0).round() as i32
            } else {
                0
            });

            let windows = apps::running_windows();
            let foreground = unsafe { GetForegroundWindow().0 as isize };
            {
                let mut targets = targets.borrow_mut();
                targets.pinned = pinned.clone();
                targets.windows = windows.iter().map(|window| window.handle).collect();
            }
            dock_items.set_vec(to_dock_items(&pinned, &windows, foreground));
        });
    }

    // ---------------------------------------------------------------- startup
    dock.show().expect("failed to show the dock");
    place(&dock.window(), DOCK_WIDTH, DOCK_HEIGHT, DOCK_BOTTOM_MARGIN);
    dock.run().expect("event loop failed");
}

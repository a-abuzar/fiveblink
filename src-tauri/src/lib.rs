mod settings;
mod state;
mod tray;
mod win32;

use settings::{config_dir, config_file_path, load_settings, save_settings, Settings};
use state::{AppState, AppStatePayload, BlinkCuePayload, CueKind, PauseReason};
use std::process::Command;
use std::time::{Duration, Instant};
use tauri::{
    AppHandle, Emitter, Manager, Monitor, PhysicalPosition, PhysicalSize, WebviewUrl,
    WebviewWindow, WebviewWindowBuilder, WindowEvent,
};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};
use tray::{refresh_tray, setup_tray, TrayHandles};

const BREAK_INTERVAL: Duration = Duration::from_secs(20 * 60);
const POLL_INTERVAL: Duration = Duration::from_secs(1);
const TOPMOST_REASSERT_INTERVAL: Duration = Duration::from_secs(5);

pub(crate) fn current_settings(app: &AppHandle) -> Settings {
    let state = app.state::<AppState>();
    let guard = state.inner.lock().expect("state mutex poisoned");
    guard.settings.clone()
}

pub(crate) fn apply_settings_update(
    app: &AppHandle,
    incoming: Settings,
    sync_autostart: bool,
) -> Result<AppStatePayload, String> {
    let mut next = incoming.sanitize();

    if sync_autostart {
        let autostart = app.autolaunch();
        let res = if next.launch_at_startup {
            autostart.enable()
        } else {
            autostart.disable()
        };
        if let Err(err) = res {
            eprintln!("Failed to update Windows startup entry: {err}");
            // Keep UI honest with actual OS state.
            next.launch_at_startup = autostart.is_enabled().unwrap_or(false);
        }
    }

    let saved_path = save_settings(app, &next)?;
    let monitor_count = sync_overlay_windows(app, next.all_monitors);

    let payload = {
        let state = app.state::<AppState>();
        let mut guard = state.inner.lock().expect("state mutex poisoned");
        let was_break_enabled = guard.settings.mode_20_20_20;
        guard.settings = next.clone();
        guard.config_path = saved_path.display().to_string();
        guard.monitor_count = monitor_count;
        guard.pause_reason = if !next.enabled {
            PauseReason::Manual
        } else {
            evaluate_auto_pause(&next)
        };
        if !next.mode_20_20_20 {
            guard.next_break_seconds = None;
        } else if !was_break_enabled && guard.next_break_seconds.is_none() {
            guard.next_break_seconds = Some(BREAK_INTERVAL.as_secs() as u32);
        }
        guard.scheduler_dirty = true;
        state.wake.notify_all();
        AppStatePayload {
            settings: guard.settings.clone(),
            status: state::RuntimeStatus {
                effective_active: guard.pause_reason == PauseReason::None,
                pause_reason: guard.pause_reason,
                next_break_seconds: guard.next_break_seconds,
                monitor_count: guard.monitor_count,
                config_path: guard.config_path.clone(),
            },
        }
    };

    if let Some(handles) = app.try_state::<TrayHandles>() {
        refresh_tray(app, &handles, &payload.settings, payload.status.pause_reason);
    }
    let _ = app.emit("state-changed", &payload);
    Ok(payload)
}

pub(crate) fn trigger_cue_on_overlays(app: &AppHandle, kind: CueKind) {
    let settings = current_settings(app);
    let payload = BlinkCuePayload { kind, settings };
    for (label, window) in app.webview_windows() {
        if label == "overlay" || label.starts_with("overlay-") {
            let _ = window.emit("blink-cue", &payload);
        }
    }
}

pub(crate) fn show_settings_window(app: &AppHandle) {
    // Refresh OS autostart state when opening Settings so Task Manager changes are reflected.
    let actual_autostart = app.autolaunch().is_enabled().unwrap_or(false);
    {
        let state = app.state::<AppState>();
        let mut guard = state.inner.lock().expect("state mutex poisoned");
        if guard.settings.launch_at_startup != actual_autostart {
            guard.settings.launch_at_startup = actual_autostart;
            let payload = state_payload_locked(&guard);
            drop(guard);
            if let Some(handles) = app.try_state::<TrayHandles>() {
                refresh_tray(app, &handles, &payload.settings, payload.status.pause_reason);
            }
            let _ = app.emit("state-changed", &payload);
        }
    }

    if let Some(win) = app.get_webview_window("settings") {
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
    }
}

pub(crate) fn quit_application(app: &AppHandle) {
    if let Some(state) = app.try_state::<AppState>() {
        state.request_shutdown();
    }
    app.exit(0);
}

fn state_payload_locked(guard: &state::InnerState) -> AppStatePayload {
    AppStatePayload {
        settings: guard.settings.clone(),
        status: state::RuntimeStatus {
            effective_active: guard.pause_reason == PauseReason::None,
            pause_reason: guard.pause_reason,
            next_break_seconds: guard.next_break_seconds,
            monitor_count: guard.monitor_count,
            config_path: guard.config_path.clone(),
        },
    }
}

fn evaluate_auto_pause(settings: &Settings) -> PauseReason {
    if !settings.enabled {
        return PauseReason::Manual;
    }
    if settings.pause_on_fullscreen && win32::is_fullscreen_busy() {
        return PauseReason::Fullscreen;
    }
    if settings.pause_on_idle {
        let threshold_ms = (settings.idle_timeout_seconds as u64) * 1000;
        if win32::idle_duration_ms() >= threshold_ms {
            return PauseReason::Idle;
        }
    }
    PauseReason::None
}

fn configure_overlay_window(window: &WebviewWindow, monitor: &Monitor) {
    let pos: &PhysicalPosition<i32> = monitor.position();
    let size: &PhysicalSize<u32> = monitor.size();

    let _ = window.set_decorations(false);
    let _ = window.set_skip_taskbar(true);
    let _ = window.set_always_on_top(true);
    let _ = window.set_position(*pos);
    let _ = window.set_size(*size);
    let _ = window.set_ignore_cursor_events(true);

    // Enforce Win32 extended styles before showing the window so no frame can steal input.
    if let Ok(hwnd) = window.hwnd() {
        win32::apply_overlay_styles(hwnd.0 as isize);
    }
    let _ = window.show();
}

fn reassert_overlays_topmost(app: &AppHandle) {
    for (label, window) in app.webview_windows() {
        if label == "overlay" || label.starts_with("overlay-") {
            if let Ok(hwnd) = window.hwnd() {
                win32::keep_overlay_topmost(hwnd.0 as isize);
            }
        }
    }
}

fn sync_overlay_windows(app: &AppHandle, all_monitors: bool) -> usize {
    let monitors = app.available_monitors().unwrap_or_default();
    let primary = app.primary_monitor().ok().flatten();
    let monitor_count = monitors.len().max(if primary.is_some() { 1 } else { 0 });

    if let Some(overlay) = app.get_webview_window("overlay") {
        if let Some(ref p) = primary {
            configure_overlay_window(&overlay, p);
        } else if let Some(first) = monitors.first() {
            configure_overlay_window(&overlay, first);
        }
    }

    // Close any stale secondary overlay windows first when disabled or topology changes.
    let existing_secondary: Vec<String> = app
        .webview_windows()
        .keys()
        .filter(|label| label.starts_with("overlay-"))
        .cloned()
        .collect();

    if !all_monitors {
        for label in existing_secondary {
            if let Some(win) = app.get_webview_window(&label) {
                let _ = win.destroy();
            }
        }
        return monitor_count;
    }

    let primary_pos = primary.as_ref().map(|m| *m.position());
    let mut desired_labels = Vec::new();
    let mut extra_idx = 1usize;

    for mon in &monitors {
        if primary_pos == Some(*mon.position()) {
            continue;
        }
        let label = format!("overlay-{extra_idx}");
        desired_labels.push(label.clone());
        if let Some(win) = app.get_webview_window(&label) {
            configure_overlay_window(&win, mon);
        } else if let Ok(win) =
            WebviewWindowBuilder::new(app, &label, WebviewUrl::App("index.html".into()))
                .title("fiveblink overlay")
                .transparent(true)
                .decorations(false)
                .always_on_top(true)
                .skip_taskbar(true)
                .resizable(false)
                .maximizable(false)
                .minimizable(false)
                .closable(false)
                .focused(false)
                .shadow(false)
                .visible(false)
                .build()
        {
            configure_overlay_window(&win, mon);
        }
        extra_idx += 1;
    }

    for label in existing_secondary {
        if !desired_labels.contains(&label) {
            if let Some(win) = app.get_webview_window(&label) {
                let _ = win.destroy();
            }
        }
    }

    monitor_count
}

fn spawn_scheduler(app: AppHandle) {
    std::thread::Builder::new()
        .name("fiveblink-scheduler".to_string())
        .spawn(move || {
            let mut last_tick = Instant::now();
            let mut elapsed_since_cue = Duration::ZERO;
            let mut elapsed_active_for_break = Duration::ZERO;
            let mut last_topmost = Instant::now();
            let mut prev_mode_20_20_20 = false;

            loop {
                let (settings, shutdown, dirty) = {
                    let state = app.state::<AppState>();
                    let mut guard = state.inner.lock().expect("state mutex poisoned");
                    let d = guard.scheduler_dirty;
                    guard.scheduler_dirty = false;
                    (guard.settings.clone(), guard.shutdown, d)
                };

                if shutdown {
                    break;
                }

                let now = Instant::now();
                let dt = now.saturating_duration_since(last_tick);
                last_tick = now;

                if dirty {
                    // Reset cadence interval whenever user adjusts settings so cues feel predictable.
                    elapsed_since_cue = Duration::ZERO;
                    if settings.mode_20_20_20 != prev_mode_20_20_20 {
                        elapsed_active_for_break = Duration::ZERO;
                        prev_mode_20_20_20 = settings.mode_20_20_20;
                    }
                }

                // When manually paused, park on the Condvar with zero polling CPU usage.
                if !settings.enabled {
                    let state = app.state::<AppState>();
                    let mut guard = state.inner.lock().expect("state mutex poisoned");
                    if guard.pause_reason != PauseReason::Manual {
                        guard.pause_reason = PauseReason::Manual;
                        let payload = state_payload_locked(&guard);
                        drop(guard);
                        if let Some(handles) = app.try_state::<TrayHandles>() {
                            refresh_tray(&app, &handles, &payload.settings, payload.status.pause_reason);
                        }
                        let _ = app.emit("state-changed", &payload);
                        guard = state.inner.lock().expect("state mutex poisoned");
                    }
                    if !guard.shutdown && !guard.scheduler_dirty {
                        let _ = state.wake.wait(guard);
                    }
                    last_tick = Instant::now();
                    continue;
                }

                let reason = evaluate_auto_pause(&settings);
                let mut cue_to_fire: Option<CueKind> = None;

                if reason == PauseReason::None {
                    elapsed_since_cue += dt;
                    if settings.mode_20_20_20 {
                        elapsed_active_for_break += dt;
                        if elapsed_active_for_break >= BREAK_INTERVAL {
                            elapsed_active_for_break = Duration::ZERO;
                            elapsed_since_cue = Duration::ZERO;
                            cue_to_fire = Some(CueKind::Break202020);
                        }
                    }
                    if cue_to_fire.is_none()
                        && elapsed_since_cue >= Duration::from_secs(settings.cadence_seconds as u64)
                    {
                        elapsed_since_cue = Duration::ZERO;
                        cue_to_fire = Some(CueKind::Regular);
                    }

                    if last_topmost.elapsed() >= TOPMOST_REASSERT_INTERVAL {
                        last_topmost = Instant::now();
                        reassert_overlays_topmost(&app);
                    }
                } else {
                    elapsed_since_cue = Duration::ZERO;
                }

                let next_break_secs = if settings.mode_20_20_20 {
                    Some(
                        BREAK_INTERVAL
                            .saturating_sub(elapsed_active_for_break)
                            .as_secs() as u32,
                    )
                } else {
                    None
                };

                let emit_payload = {
                    let state = app.state::<AppState>();
                    let mut guard = state.inner.lock().expect("state mutex poisoned");
                    let changed = guard.pause_reason != reason
                        || guard.next_break_seconds != next_break_secs;
                    if changed {
                        let reason_changed = guard.pause_reason != reason;
                        guard.pause_reason = reason;
                        guard.next_break_seconds = next_break_secs;
                        Some((reason_changed, state_payload_locked(&guard)))
                    } else {
                        None
                    }
                };

                if let Some((reason_changed, payload)) = emit_payload {
                    if reason_changed {
                        if let Some(handles) = app.try_state::<TrayHandles>() {
                            refresh_tray(
                                &app,
                                &handles,
                                &payload.settings,
                                payload.status.pause_reason,
                            );
                        }
                    }
                    let _ = app.emit("state-changed", &payload);
                }

                if let Some(kind) = cue_to_fire {
                    trigger_cue_on_overlays(&app, kind);
                }

                // Wait up to POLL_INTERVAL, waking early if settings change or app shuts down.
                let state = app.state::<AppState>();
                let guard = state.inner.lock().expect("state mutex poisoned");
                if !guard.shutdown && !guard.scheduler_dirty {
                    let _ = state.wake.wait_timeout(guard, POLL_INTERVAL);
                }
            }
        })
        .expect("failed to spawn fiveblink scheduler thread");
}

#[tauri::command]
fn get_app_state(state: tauri::State<'_, AppState>) -> AppStatePayload {
    state.snapshot()
}

#[tauri::command]
fn update_settings(app: AppHandle, settings: Settings) -> Result<AppStatePayload, String> {
    apply_settings_update(&app, settings, true)
}

#[tauri::command]
fn trigger_test_cue(app: AppHandle, kind: CueKind) {
    trigger_cue_on_overlays(&app, kind);
}

#[tauri::command]
fn open_config_dir(app: AppHandle) -> Result<(), String> {
    let dir = config_dir(&app)?;
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("Failed to create config directory: {e}"))?;
    #[cfg(windows)]
    {
        Command::new("explorer.exe")
            .arg(&dir)
            .spawn()
            .map_err(|e| format!("Failed to open config folder: {e}"))?;
    }
    Ok(())
}

#[tauri::command]
fn quit_app(app: AppHandle) {
    quit_application(&app);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_settings_window(app);
        }))
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec!["--silent"]),
        ))
        .on_window_event(|window, event| {
            // Closing the Settings popover hides it so the tray app stays running silently.
            if window.label() == "settings" {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .setup(|app| {
            let handle = app.handle().clone();
            let mut initial_settings = load_settings(&handle);

            // Reconcile autostart flag with real OS state on startup.
            initial_settings.launch_at_startup =
                handle.autolaunch().is_enabled().unwrap_or(initial_settings.launch_at_startup);

            let cfg_path = config_file_path(&handle)
                .map(|p| p.display().to_string())
                .unwrap_or_default();

            let monitor_count = sync_overlay_windows(&handle, initial_settings.all_monitors);

            let state = AppState::new(initial_settings.clone(), cfg_path, monitor_count);
            let initial_reason = if initial_settings.enabled {
                PauseReason::None
            } else {
                PauseReason::Manual
            };
            app.manage(state);

            let tray_handles = setup_tray(&handle, &initial_settings, initial_reason)?;
            app.manage(tray_handles);

            spawn_scheduler(handle);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_app_state,
            update_settings,
            trigger_test_cue,
            open_config_dir,
            quit_app
        ])
        .run(tauri::generate_context!())
        .expect("error while running fiveblink");
}

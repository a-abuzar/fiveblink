use crate::settings::{CueMode, Settings};
use crate::state::PauseReason;
use crate::{apply_settings_update, quit_application, show_settings_window, trigger_cue_on_overlays};
use crate::state::CueKind;
use tauri::image::Image;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Wry};

pub const TRAY_ID: &str = "fiveblink-tray";

static ICON_ACTIVE_BYTES: &[u8] = include_bytes!("../icons/tray-active.png");
static ICON_PAUSED_BYTES: &[u8] = include_bytes!("../icons/tray-paused.png");
static ICON_AUTO_PAUSED_BYTES: &[u8] = include_bytes!("../icons/tray-auto-paused.png");

pub struct TrayHandles {
    pub toggle_active: MenuItem<Wry>,
    pub mode_border: CheckMenuItem<Wry>,
    pub mode_vignette: CheckMenuItem<Wry>,
    pub mode_both: CheckMenuItem<Wry>,
    pub cad_5: CheckMenuItem<Wry>,
    pub cad_10: CheckMenuItem<Wry>,
    pub cad_15: CheckMenuItem<Wry>,
    pub cad_20: CheckMenuItem<Wry>,
    pub cad_30: CheckMenuItem<Wry>,
    pub pause_idle: CheckMenuItem<Wry>,
    pub pause_fullscreen: CheckMenuItem<Wry>,
    pub mode_20_20_20: CheckMenuItem<Wry>,
    pub launch_startup: CheckMenuItem<Wry>,
}

fn load_icon(bytes: &[u8]) -> tauri::Result<Image<'static>> {
    Image::from_bytes(bytes).map(|img| img.to_owned())
}

fn icon_for_reason(reason: PauseReason) -> tauri::Result<Image<'static>> {
    match reason {
        PauseReason::None => load_icon(ICON_ACTIVE_BYTES),
        PauseReason::Manual => load_icon(ICON_PAUSED_BYTES),
        PauseReason::Idle | PauseReason::Fullscreen => load_icon(ICON_AUTO_PAUSED_BYTES),
    }
}

fn tooltip_for_state(settings: &Settings, reason: PauseReason) -> String {
    match reason {
        PauseReason::None => format!("fiveblink — Active (every {}s)", settings.cadence_seconds),
        PauseReason::Manual => "fiveblink — Paused".to_string(),
        PauseReason::Idle => "fiveblink — Auto-paused (idle)".to_string(),
        PauseReason::Fullscreen => "fiveblink — Auto-paused (fullscreen)".to_string(),
    }
}

pub fn setup_tray(app: &AppHandle, settings: &Settings, reason: PauseReason) -> tauri::Result<TrayHandles> {
    let toggle_label = if settings.enabled {
        "Pause Reminders"
    } else {
        "Resume Reminders"
    };
    let toggle_active = MenuItem::with_id(app, "toggle_active", toggle_label, true, None::<&str>)?;

    let mode_border = CheckMenuItem::with_id(
        app,
        "mode_border",
        "Subtle Border Pulse",
        true,
        settings.cue_mode == CueMode::Border,
        None::<&str>,
    )?;
    let mode_vignette = CheckMenuItem::with_id(
        app,
        "mode_vignette",
        "Vignette Dim Blink",
        true,
        settings.cue_mode == CueMode::Vignette,
        None::<&str>,
    )?;
    let mode_both = CheckMenuItem::with_id(
        app,
        "mode_both",
        "Both",
        true,
        settings.cue_mode == CueMode::Both,
        None::<&str>,
    )?;
    let mode_submenu = Submenu::with_items(
        app,
        "Cue Mode",
        true,
        &[&mode_border, &mode_vignette, &mode_both],
    )?;

    let cad_5 = CheckMenuItem::with_id(app, "cad_5", "Every 5s", true, settings.cadence_seconds == 5, None::<&str>)?;
    let cad_10 = CheckMenuItem::with_id(app, "cad_10", "Every 10s", true, settings.cadence_seconds == 10, None::<&str>)?;
    let cad_15 = CheckMenuItem::with_id(app, "cad_15", "Every 15s (default)", true, settings.cadence_seconds == 15, None::<&str>)?;
    let cad_20 = CheckMenuItem::with_id(app, "cad_20", "Every 20s", true, settings.cadence_seconds == 20, None::<&str>)?;
    let cad_30 = CheckMenuItem::with_id(app, "cad_30", "Every 30s", true, settings.cadence_seconds == 30, None::<&str>)?;
    let cadence_submenu = Submenu::with_items(
        app,
        "Cadence",
        true,
        &[&cad_5, &cad_10, &cad_15, &cad_20, &cad_30],
    )?;

    let pause_idle = CheckMenuItem::with_id(
        app,
        "pause_idle",
        "Pause on Idle (30s)",
        true,
        settings.pause_on_idle,
        None::<&str>,
    )?;
    let pause_fullscreen = CheckMenuItem::with_id(
        app,
        "pause_fullscreen",
        "Pause on Fullscreen",
        true,
        settings.pause_on_fullscreen,
        None::<&str>,
    )?;
    let mode_20_20_20 = CheckMenuItem::with_id(
        app,
        "mode_20_20_20",
        "20-20-20 Break Pulse",
        true,
        settings.mode_20_20_20,
        None::<&str>,
    )?;
    let launch_startup = CheckMenuItem::with_id(
        app,
        "launch_startup",
        "Launch at Windows Startup",
        true,
        settings.launch_at_startup,
        None::<&str>,
    )?;

    let test_pulse = MenuItem::with_id(app, "test_pulse", "Preview Blink Cue", true, None::<&str>)?;
    let open_settings = MenuItem::with_id(app, "open_settings", "Open Settings…", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;

    let sep1 = PredefinedMenuItem::separator(app)?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    let sep3 = PredefinedMenuItem::separator(app)?;

    let menu = Menu::with_items(
        app,
        &[
            &toggle_active,
            &test_pulse,
            &sep1,
            &mode_submenu,
            &cadence_submenu,
            &sep2,
            &pause_idle,
            &pause_fullscreen,
            &mode_20_20_20,
            &launch_startup,
            &sep3,
            &open_settings,
            &quit,
        ],
    )?;

    let icon = icon_for_reason(reason)?;
    let tooltip = tooltip_for_state(settings, reason);

    TrayIconBuilder::with_id(TRAY_ID)
        .icon(icon)
        .tooltip(tooltip)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| {
            handle_menu_event(app, event.id().as_ref());
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_settings_window(tray.app_handle());
            }
        })
        .build(app)?;

    Ok(TrayHandles {
        toggle_active,
        mode_border,
        mode_vignette,
        mode_both,
        cad_5,
        cad_10,
        cad_15,
        cad_20,
        cad_30,
        pause_idle,
        pause_fullscreen,
        mode_20_20_20,
        launch_startup,
    })
}

pub fn refresh_tray(
    app: &AppHandle,
    handles: &TrayHandles,
    settings: &Settings,
    reason: PauseReason,
) {
    let toggle_label = if settings.enabled {
        "Pause Reminders"
    } else {
        "Resume Reminders"
    };
    let _ = handles.toggle_active.set_text(toggle_label);
    let _ = handles.mode_border.set_checked(settings.cue_mode == CueMode::Border);
    let _ = handles.mode_vignette.set_checked(settings.cue_mode == CueMode::Vignette);
    let _ = handles.mode_both.set_checked(settings.cue_mode == CueMode::Both);
    let _ = handles.cad_5.set_checked(settings.cadence_seconds == 5);
    let _ = handles.cad_10.set_checked(settings.cadence_seconds == 10);
    let _ = handles.cad_15.set_checked(settings.cadence_seconds == 15);
    let _ = handles.cad_20.set_checked(settings.cadence_seconds == 20);
    let _ = handles.cad_30.set_checked(settings.cadence_seconds == 30);
    let _ = handles.pause_idle.set_checked(settings.pause_on_idle);
    let _ = handles.pause_fullscreen.set_checked(settings.pause_on_fullscreen);
    let _ = handles.mode_20_20_20.set_checked(settings.mode_20_20_20);
    let _ = handles.launch_startup.set_checked(settings.launch_at_startup);

    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        if let Ok(icon) = icon_for_reason(reason) {
            let _ = tray.set_icon(Some(icon));
        }
        let _ = tray.set_tooltip(Some(tooltip_for_state(settings, reason)));
    }
}

fn handle_menu_event(app: &AppHandle, id: &str) {
    let mutate = |f: fn(&mut Settings)| {
        let mut next = crate::current_settings(app);
        f(&mut next);
        let _ = apply_settings_update(app, next, true);
    };

    match id {
        "toggle_active" => mutate(|s| s.enabled = !s.enabled),
        "test_pulse" => trigger_cue_on_overlays(app, CueKind::Regular),
        "mode_border" => mutate(|s| s.cue_mode = CueMode::Border),
        "mode_vignette" => mutate(|s| s.cue_mode = CueMode::Vignette),
        "mode_both" => mutate(|s| s.cue_mode = CueMode::Both),
        "cad_5" => mutate(|s| s.cadence_seconds = 5),
        "cad_10" => mutate(|s| s.cadence_seconds = 10),
        "cad_15" => mutate(|s| s.cadence_seconds = 15),
        "cad_20" => mutate(|s| s.cadence_seconds = 20),
        "cad_30" => mutate(|s| s.cadence_seconds = 30),
        "pause_idle" => mutate(|s| s.pause_on_idle = !s.pause_on_idle),
        "pause_fullscreen" => mutate(|s| s.pause_on_fullscreen = !s.pause_on_fullscreen),
        "mode_20_20_20" => mutate(|s| s.mode_20_20_20 = !s.mode_20_20_20),
        "launch_startup" => mutate(|s| s.launch_at_startup = !s.launch_at_startup),
        "open_settings" => show_settings_window(app),
        "quit" => quit_application(app),
        _ => {}
    }
}

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};

pub const ALLOWED_CADENCES: &[u32] = &[5, 10, 15, 20, 30];
pub const DEFAULT_CADENCE_SECONDS: u32 = 15;
pub const DEFAULT_IDLE_TIMEOUT_SECONDS: u32 = 30;
pub const MIN_INTENSITY: f64 = 0.02;
pub const MAX_INTENSITY: f64 = 0.15;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CueMode {
    Border,
    Vignette,
    Both,
}

impl Default for CueMode {
    fn default() -> Self {
        Self::Both
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub enabled: bool,
    pub cue_mode: CueMode,
    pub cadence_seconds: u32,
    pub intensity: f64,
    pub tint_color: String,
    pub border_width_px: u8,
    pub pause_on_idle: bool,
    pub idle_timeout_seconds: u32,
    pub pause_on_fullscreen: bool,
    pub launch_at_startup: bool,
    pub mode_20_20_20: bool,
    pub all_monitors: bool,
    pub respect_reduced_motion: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: true,
            cue_mode: CueMode::Both,
            cadence_seconds: DEFAULT_CADENCE_SECONDS,
            intensity: 0.08,
            tint_color: "#7dd3fc".to_string(),
            border_width_px: 2,
            pause_on_idle: true,
            idle_timeout_seconds: DEFAULT_IDLE_TIMEOUT_SECONDS,
            pause_on_fullscreen: true,
            launch_at_startup: false,
            mode_20_20_20: false,
            all_monitors: false,
            respect_reduced_motion: true,
        }
    }
}

impl Settings {
    pub fn sanitize(mut self) -> Self {
        if !ALLOWED_CADENCES.contains(&self.cadence_seconds) {
            self.cadence_seconds = DEFAULT_CADENCE_SECONDS;
        }
        if self.intensity.is_nan() {
            self.intensity = 0.08;
        }
        self.intensity = self.intensity.clamp(MIN_INTENSITY, MAX_INTENSITY);

        if !is_valid_hex_color(&self.tint_color) {
            self.tint_color = "#7dd3fc".to_string();
        } else {
            self.tint_color = self.tint_color.trim().to_ascii_lowercase();
        }

        self.border_width_px = self.border_width_px.clamp(1, 2);

        if self.idle_timeout_seconds < 5 || self.idle_timeout_seconds > 3600 {
            self.idle_timeout_seconds = DEFAULT_IDLE_TIMEOUT_SECONDS;
        }
        self
    }
}

fn is_valid_hex_color(value: &str) -> bool {
    let trimmed = value.trim();
    if let Some(hex) = trimmed.strip_prefix('#') {
        hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit())
    } else {
        false
    }
}

pub fn config_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_config_dir()
        .map_err(|e| format!("Failed to resolve app config directory: {e}"))
}

pub fn config_file_path(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(config_dir(app)?.join("settings.json"))
}

pub fn load_settings(app: &AppHandle) -> Settings {
    let Ok(path) = config_file_path(app) else {
        return Settings::default();
    };
    load_settings_from_path(&path)
}

fn load_settings_from_path(path: &Path) -> Settings {
    match fs::read_to_string(path) {
        Ok(raw) => serde_json::from_str::<Settings>(&raw)
            .map(Settings::sanitize)
            .unwrap_or_default(),
        Err(_) => Settings::default(),
    }
}

pub fn save_settings(app: &AppHandle, settings: &Settings) -> Result<PathBuf, String> {
    let path = config_file_path(app)?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create config directory: {e}"))?;
    }

    let serialized = serde_json::to_string_pretty(settings)
        .map_err(|e| format!("Failed to serialize settings: {e}"))?;

    // Atomic write via sibling temp file so a crash never corrupts settings.json.
    let tmp_path = path.with_extension("json.tmp");
    fs::write(&tmp_path, serialized)
        .map_err(|e| format!("Failed to write temp settings file: {e}"))?;
    if path.exists() {
        let _ = fs::remove_file(&path);
    }
    fs::rename(&tmp_path, &path).map_err(|e| format!("Failed to commit settings file: {e}"))?;
    Ok(path)
}

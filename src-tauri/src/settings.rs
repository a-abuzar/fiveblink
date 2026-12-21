use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};

pub const ALLOWED_CADENCES: &[u32] = &[5, 10, 15, 20, 30];
pub const DEFAULT_CADENCE_SECONDS: u32 = 15;
pub const DEFAULT_IDLE_TIMEOUT_SECONDS: u32 = 30;
pub const DEFAULT_INTENSITY: f64 = 0.45;
pub const MIN_INTENSITY: f64 = 0.05;
pub const MAX_INTENSITY: f64 = 1.0;
pub const DEFAULT_BORDER_WIDTH_PX: u8 = 3;
pub const CURRENT_SCHEMA_VERSION: u32 = 2;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CueMode {
    Border,
    Vignette,
    #[default]
    Both,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    // Field-level default ensures legacy v0.1.0 files missing schemaVersion deserialize as 0.
    #[serde(default)]
    pub schema_version: u32,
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
            schema_version: CURRENT_SCHEMA_VERSION,
            enabled: true,
            cue_mode: CueMode::Both,
            cadence_seconds: DEFAULT_CADENCE_SECONDS,
            intensity: DEFAULT_INTENSITY,
            tint_color: "#7dd3fc".to_string(),
            border_width_px: DEFAULT_BORDER_WIDTH_PX,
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
        // Migrate pre-v0.2.0 configs that capped intensity at 0.15 and felt invisible.
        if self.schema_version < CURRENT_SCHEMA_VERSION {
            if self.intensity <= 0.16 {
                self.intensity = DEFAULT_INTENSITY;
            }
            if self.border_width_px < 2 {
                self.border_width_px = DEFAULT_BORDER_WIDTH_PX;
            }
            self.schema_version = CURRENT_SCHEMA_VERSION;
        }

        if !ALLOWED_CADENCES.contains(&self.cadence_seconds) {
            self.cadence_seconds = DEFAULT_CADENCE_SECONDS;
        }
        if self.intensity.is_nan() {
            self.intensity = DEFAULT_INTENSITY;
        }
        self.intensity = self.intensity.clamp(MIN_INTENSITY, MAX_INTENSITY);

        if !is_valid_hex_color(&self.tint_color) {
            self.tint_color = "#7dd3fc".to_string();
        } else {
            self.tint_color = self.tint_color.trim().to_ascii_lowercase();
        }

        self.border_width_px = self.border_width_px.clamp(1, 6);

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
    let (settings, migrated) = load_settings_from_path(&path);
    if migrated {
        let _ = save_settings(app, &settings);
    }
    settings
}

fn load_settings_from_path(path: &Path) -> (Settings, bool) {
    match fs::read_to_string(path) {
        Ok(raw) => {
            let had_old_schema = serde_json::from_str::<serde_json::Value>(&raw)
                .ok()
                .and_then(|v| v.get("schemaVersion").and_then(|s| s.as_u64()))
                .unwrap_or(0)
                < (CURRENT_SCHEMA_VERSION as u64);
            let settings = serde_json::from_str::<Settings>(&raw)
                .map(Settings::sanitize)
                .unwrap_or_default();
            (settings, had_old_schema)
        }
        Err(_) => (Settings::default(), false),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrates_legacy_v1_dim_intensity() {
        let legacy = r##"{
            "enabled": true,
            "cueMode": "vignette",
            "cadenceSeconds": 5,
            "intensity": 0.15,
            "tintColor": "#e6eef5",
            "borderWidthPx": 2,
            "pauseOnIdle": false,
            "pauseOnFullscreen": false,
            "allMonitors": true
        }"##;
        let parsed = serde_json::from_str::<Settings>(legacy)
            .unwrap()
            .sanitize();
        assert_eq!(parsed.schema_version, CURRENT_SCHEMA_VERSION);
        assert!((parsed.intensity - DEFAULT_INTENSITY).abs() < f64::EPSILON);
        assert_eq!(parsed.cue_mode, CueMode::Vignette);
        assert_eq!(parsed.cadence_seconds, 5);
        assert_eq!(parsed.border_width_px, 2);
        assert!(parsed.all_monitors);
    }

    #[test]
    fn preserves_explicit_v2_low_intensity() {
        let v2 = r#"{
            "schemaVersion": 2,
            "intensity": 0.10,
            "borderWidthPx": 5
        }"#;
        let parsed = serde_json::from_str::<Settings>(v2).unwrap().sanitize();
        assert_eq!(parsed.schema_version, CURRENT_SCHEMA_VERSION);
        assert!((parsed.intensity - 0.10).abs() < f64::EPSILON);
        assert_eq!(parsed.border_width_px, 5);
    }
}

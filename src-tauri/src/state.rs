use crate::settings::Settings;
use serde::{Deserialize, Serialize};
use std::sync::{Condvar, Mutex};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PauseReason {
    None,
    Manual,
    Idle,
    Fullscreen,
}

impl Default for PauseReason {
    fn default() -> Self {
        Self::None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CueKind {
    Regular,
    #[serde(rename = "break_20_20_20")]
    Break202020,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeStatus {
    pub effective_active: bool,
    pub pause_reason: PauseReason,
    pub next_break_seconds: Option<u32>,
    pub monitor_count: usize,
    pub config_path: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppStatePayload {
    pub settings: Settings,
    pub status: RuntimeStatus,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BlinkCuePayload {
    pub kind: CueKind,
    pub settings: Settings,
}

#[derive(Debug)]
pub struct InnerState {
    pub settings: Settings,
    pub pause_reason: PauseReason,
    pub next_break_seconds: Option<u32>,
    pub monitor_count: usize,
    pub config_path: String,
    pub shutdown: bool,
    pub scheduler_dirty: bool,
}

pub struct AppState {
    pub inner: Mutex<InnerState>,
    pub wake: Condvar,
}

impl AppState {
    pub fn new(settings: Settings, config_path: String, monitor_count: usize) -> Self {
        let pause_reason = if settings.enabled {
            PauseReason::None
        } else {
            PauseReason::Manual
        };
        Self {
            inner: Mutex::new(InnerState {
                settings,
                pause_reason,
                next_break_seconds: None,
                monitor_count,
                config_path,
                shutdown: false,
                scheduler_dirty: true,
            }),
            wake: Condvar::new(),
        }
    }

    pub fn snapshot(&self) -> AppStatePayload {
        let guard = self.inner.lock().expect("state mutex poisoned");
        AppStatePayload {
            settings: guard.settings.clone(),
            status: RuntimeStatus {
                effective_active: guard.pause_reason == PauseReason::None,
                pause_reason: guard.pause_reason,
                next_break_seconds: guard.next_break_seconds,
                monitor_count: guard.monitor_count,
                config_path: guard.config_path.clone(),
            },
        }
    }

    pub fn notify_scheduler(&self) {
        let mut guard = self.inner.lock().expect("state mutex poisoned");
        guard.scheduler_dirty = true;
        self.wake.notify_all();
    }

    pub fn request_shutdown(&self) {
        let mut guard = self.inner.lock().expect("state mutex poisoned");
        guard.shutdown = true;
        self.wake.notify_all();
    }
}

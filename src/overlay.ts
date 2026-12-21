import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { applyCueStyles, playCue } from './cues';
import type { AppStatePayload, BlinkCuePayload, Settings } from './types';

const borderEl = document.getElementById('cue-border');
const vignetteEl = document.getElementById('cue-vignette');

let currentSettings: Settings = {
  schemaVersion: 2,
  enabled: true,
  cueMode: 'both',
  cadenceSeconds: 15,
  intensity: 0.45,
  tintColor: '#7dd3fc',
  borderWidthPx: 3,
  pauseOnIdle: true,
  idleTimeoutSeconds: 30,
  pauseOnFullscreen: true,
  launchAtStartup: false,
  mode202020: false,
  allMonitors: false,
  respectReducedMotion: true,
};

async function initOverlay(): Promise<void> {
  if (!borderEl || !vignetteEl) return;

  try {
    const state = await invoke<AppStatePayload>('get_app_state');
    currentSettings = state.settings;
    applyCueStyles(borderEl, vignetteEl, currentSettings);
  } catch {
    applyCueStyles(borderEl, vignetteEl, currentSettings);
  }

  await listen<AppStatePayload>('state-changed', (event) => {
    currentSettings = event.payload.settings;
    applyCueStyles(borderEl, vignetteEl, currentSettings);
  });

  await listen<BlinkCuePayload>('blink-cue', (event) => {
    currentSettings = event.payload.settings;
    playCue(borderEl, vignetteEl, currentSettings, event.payload.kind);
  });
}

void initOverlay();

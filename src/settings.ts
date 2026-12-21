import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { applyCueStyles, isOsReducedMotion, playCue } from './cues';
import type { AppStatePayload, CueKind, CueMode, RuntimeStatus, Settings } from './types';

const $ = <T extends HTMLElement>(id: string): T => {
  const el = document.getElementById(id);
  if (!el) throw new Error(`Missing element #${id}`);
  return el as T;
};

const toggleEnabled = $<HTMLInputElement>('toggle-enabled');
const toggleIdle = $<HTMLInputElement>('toggle-idle');
const toggleFullscreen = $<HTMLInputElement>('toggle-fullscreen');
const toggle202020 = $<HTMLInputElement>('toggle-202020');
const toggleMonitors = $<HTMLInputElement>('toggle-monitors');
const toggleReducedMotion = $<HTMLInputElement>('toggle-reduced-motion');
const toggleAutostart = $<HTMLInputElement>('toggle-autostart');
const sliderIntensity = $<HTMLInputElement>('slider-intensity');
const inputTintCustom = $<HTMLInputElement>('input-tint-custom');

const statusSubtitle = $<HTMLElement>('status-subtitle');
const previewMeta = $<HTMLElement>('preview-meta');
const cadenceReadout = $<HTMLElement>('cadence-readout');
const intensityReadout = $<HTMLElement>('intensity-readout');
const breakCountdown = $<HTMLElement>('break-countdown');
const monitorBadge = $<HTMLElement>('monitor-badge');
const reducedMotionBadge = $<HTMLElement>('reduced-motion-badge');
const borderWidthControl = $<HTMLElement>('border-width-control');
const previewBorder = $<HTMLElement>('preview-border');
const previewVignette = $<HTMLElement>('preview-vignette');

const btnTestRegular = $<HTMLButtonElement>('btn-test-regular');
const btnTestBreak = $<HTMLButtonElement>('btn-test-break');
const btnOpenConfig = $<HTMLButtonElement>('btn-open-config');
const btnQuit = $<HTMLButtonElement>('btn-quit');

const cueModeButtons = Array.from(document.querySelectorAll<HTMLButtonElement>('[data-mode]'));
const cadenceButtons = Array.from(document.querySelectorAll<HTMLButtonElement>('[data-cadence]'));
const swatchButtons = Array.from(document.querySelectorAll<HTMLButtonElement>('[data-color]'));
const widthButtons = Array.from(document.querySelectorAll<HTMLButtonElement>('[data-width]'));

let currentState: AppStatePayload | null = null;
let intensityRaf: number | null = null;

function formatModeLabel(mode: CueMode): string {
  switch (mode) {
    case 'border':
      return 'Border';
    case 'vignette':
      return 'Vignette';
    case 'both':
      return 'Both';
  }
}

function formatCountdown(seconds: number): string {
  const m = Math.floor(seconds / 60);
  const s = seconds % 60;
  return `${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`;
}

function formatStatusSubtitle(status: RuntimeStatus): string {
  switch (status.pauseReason) {
    case 'none':
      return 'Active · subtle peripheral cues running';
    case 'manual':
      return 'Paused · reminders suspended';
    case 'idle':
      return 'Auto-paused · idle for 30s+';
    case 'fullscreen':
      return 'Auto-paused · fullscreen app detected';
  }
}

function render(state: AppStatePayload): void {
  currentState = state;
  const { settings, status } = state;

  document.body.dataset.status = status.pauseReason;
  statusSubtitle.textContent = formatStatusSubtitle(status);

  toggleEnabled.checked = settings.enabled;
  toggleIdle.checked = settings.pauseOnIdle;
  toggleFullscreen.checked = settings.pauseOnFullscreen;
  toggle202020.checked = settings.mode202020;
  toggleMonitors.checked = settings.allMonitors;
  toggleReducedMotion.checked = settings.respectReducedMotion;
  toggleAutostart.checked = settings.launchAtStartup;

  const pct = Math.round(settings.intensity * 100);
  sliderIntensity.value = String(pct);
  intensityReadout.textContent = `${pct}%`;
  cadenceReadout.textContent = `${settings.cadenceSeconds}s`;
  previewMeta.textContent = `${formatModeLabel(settings.cueMode)} · ${settings.cadenceSeconds}s · ${pct}%`;

  monitorBadge.textContent = String(status.monitorCount);
  reducedMotionBadge.classList.toggle('hidden', !isOsReducedMotion());

  if (settings.mode202020 && status.nextBreakSeconds !== null) {
    breakCountdown.textContent = formatCountdown(status.nextBreakSeconds);
    breakCountdown.classList.remove('hidden');
  } else {
    breakCountdown.classList.add('hidden');
  }

  cueModeButtons.forEach((btn) => {
    const active = btn.dataset.mode === settings.cueMode;
    btn.classList.toggle('active', active);
    btn.setAttribute('aria-checked', String(active));
  });

  cadenceButtons.forEach((btn) => {
    const active = Number(btn.dataset.cadence) === settings.cadenceSeconds;
    btn.classList.toggle('active', active);
    btn.setAttribute('aria-checked', String(active));
  });

  const normalizedTint = settings.tintColor.toLowerCase();
  inputTintCustom.value = normalizedTint;
  swatchButtons.forEach((btn) => {
    btn.classList.toggle('active', btn.dataset.color?.toLowerCase() === normalizedTint);
  });

  widthButtons.forEach((btn) => {
    const active = Number(btn.dataset.width) === settings.borderWidthPx;
    btn.classList.toggle('active', active);
    btn.setAttribute('aria-checked', String(active));
  });
  borderWidthControl.classList.toggle('disabled', settings.cueMode === 'vignette');

  applyCueStyles(previewBorder, previewVignette, settings);
}

async function patchSettings(patch: Partial<Settings>): Promise<void> {
  if (!currentState) return;
  const next: Settings = { ...currentState.settings, ...patch };
  try {
    const updated = await invoke<AppStatePayload>('update_settings', { settings: next });
    render(updated);
  } catch (err) {
    console.error('Failed to update settings', err);
    render(currentState);
  }
}

async function triggerPreview(kind: CueKind): Promise<void> {
  if (!currentState) return;
  playCue(previewBorder, previewVignette, currentState.settings, kind);
  try {
    await invoke('trigger_test_cue', { kind });
  } catch (err) {
    console.error('Failed to trigger test cue', err);
  }
}

async function init(): Promise<void> {
  const initial = await invoke<AppStatePayload>('get_app_state');
  render(initial);

  await listen<AppStatePayload>('state-changed', (event) => {
    render(event.payload);
  });

  const mql = window.matchMedia('(prefers-reduced-motion: reduce)');
  mql.addEventListener('change', () => {
    if (currentState) render(currentState);
  });

  toggleEnabled.addEventListener('change', () => void patchSettings({ enabled: toggleEnabled.checked }));
  toggleIdle.addEventListener('change', () => void patchSettings({ pauseOnIdle: toggleIdle.checked }));
  toggleFullscreen.addEventListener('change', () =>
    void patchSettings({ pauseOnFullscreen: toggleFullscreen.checked })
  );
  toggle202020.addEventListener('change', () => void patchSettings({ mode202020: toggle202020.checked }));
  toggleMonitors.addEventListener('change', () => void patchSettings({ allMonitors: toggleMonitors.checked }));
  toggleReducedMotion.addEventListener('change', () =>
    void patchSettings({ respectReducedMotion: toggleReducedMotion.checked })
  );
  toggleAutostart.addEventListener('change', () =>
    void patchSettings({ launchAtStartup: toggleAutostart.checked })
  );

  cueModeButtons.forEach((btn) => {
    btn.addEventListener('click', () => {
      const mode = btn.dataset.mode as CueMode;
      void patchSettings({ cueMode: mode });
    });
  });

  cadenceButtons.forEach((btn) => {
    btn.addEventListener('click', () => {
      const cadenceSeconds = Number(btn.dataset.cadence);
      void patchSettings({ cadenceSeconds });
    });
  });

  widthButtons.forEach((btn) => {
    btn.addEventListener('click', () => {
      const borderWidthPx = Number(btn.dataset.width);
      void patchSettings({ borderWidthPx });
    });
  });

  swatchButtons.forEach((btn) => {
    btn.addEventListener('click', () => {
      const tintColor = btn.dataset.color ?? '#7dd3fc';
      void patchSettings({ tintColor });
    });
  });

  inputTintCustom.addEventListener('change', () => {
    void patchSettings({ tintColor: inputTintCustom.value });
  });

  sliderIntensity.addEventListener('input', () => {
    const pct = Number(sliderIntensity.value);
    intensityReadout.textContent = `${pct}%`;
    if (currentState) {
      previewMeta.textContent = `${formatModeLabel(currentState.settings.cueMode)} · ${currentState.settings.cadenceSeconds}s · ${pct}%`;
      if (intensityRaf !== null) cancelAnimationFrame(intensityRaf);
      intensityRaf = requestAnimationFrame(() => {
        if (currentState) {
          applyCueStyles(previewBorder, previewVignette, {
            ...currentState.settings,
            intensity: pct / 100,
          });
        }
      });
    }
  });

  sliderIntensity.addEventListener('change', () => {
    void patchSettings({ intensity: Number(sliderIntensity.value) / 100 });
  });

  btnTestRegular.addEventListener('click', () => void triggerPreview('regular'));
  btnTestBreak.addEventListener('click', () => void triggerPreview('break_20_20_20'));
  btnOpenConfig.addEventListener('click', () => void invoke('open_config_dir'));
  btnQuit.addEventListener('click', () => void invoke('quit_app'));
}

void init();

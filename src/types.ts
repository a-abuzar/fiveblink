export type CueMode = 'border' | 'vignette' | 'both';
export type CueKind = 'regular' | 'break_20_20_20';

export interface Settings {
  schemaVersion?: number;
  enabled: boolean;
  cueMode: CueMode;
  cadenceSeconds: number;
  intensity: number;
  tintColor: string;
  borderWidthPx: number;
  pauseOnIdle: boolean;
  idleTimeoutSeconds: number;
  pauseOnFullscreen: boolean;
  launchAtStartup: boolean;
  mode202020: boolean;
  allMonitors: boolean;
  respectReducedMotion: boolean;
}

export type PauseReason = 'none' | 'manual' | 'idle' | 'fullscreen';

export interface RuntimeStatus {
  effectiveActive: boolean;
  pauseReason: PauseReason;
  nextBreakSeconds: number | null;
  monitorCount: number;
  configPath: string;
}

export interface AppStatePayload {
  settings: Settings;
  status: RuntimeStatus;
}

export interface BlinkCuePayload {
  kind: CueKind;
  settings: Settings;
}

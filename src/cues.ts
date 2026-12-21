import type { CueKind, CueMode } from './types';

export interface CueVisualConfig {
  cueMode: CueMode;
  intensity: number;
  tintColor: string;
  borderWidthPx: number;
  respectReducedMotion: boolean;
}

function clamp(value: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, value));
}

export function hexToRgb(hex: string): [number, number, number] {
  const clean = hex.trim().replace('#', '');
  const full =
    clean.length === 3
      ? clean
          .split('')
          .map((ch) => ch + ch)
          .join('')
      : clean;
  if (!/^[0-9a-fA-F]{6}$/.test(full)) {
    return [125, 211, 252]; // fallback cool cyan
  }
  const n = Number.parseInt(full, 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

export function isOsReducedMotion(): boolean {
  return (
    typeof window !== 'undefined' &&
    window.matchMedia('(prefers-reduced-motion: reduce)').matches
  );
}

export function applyCueStyles(
  borderEl: HTMLElement,
  vignetteEl: HTMLElement,
  config: CueVisualConfig,
  scaleGlow = 1
): void {
  const [r, g, b] = hexToRgb(config.tintColor);
  const width = clamp(Math.round(config.borderWidthPx), 1, 2);
  borderEl.style.setProperty('--cue-border-width', `${width}px`);
  borderEl.style.setProperty('--cue-color', `rgb(${r}, ${g}, ${b})`);
  borderEl.style.setProperty(
    '--cue-glow',
    `rgba(${r}, ${g}, ${b}, ${(0.42 * scaleGlow).toFixed(3)})`
  );
  vignetteEl.style.setProperty('--vignette-peak', '1');
}

export function playCue(
  borderEl: HTMLElement,
  vignetteEl: HTMLElement,
  config: CueVisualConfig,
  kind: CueKind
): void {
  // Cancel any in-flight animations so overlapping triggers stay silky smooth.
  for (const anim of borderEl.getAnimations()) anim.cancel();
  for (const anim of vignetteEl.getAnimations()) anim.cancel();

  const reduced = config.respectReducedMotion && isOsReducedMotion();
  const baseIntensity = clamp(config.intensity, 0.02, 0.15);
  const intensity = reduced ? Math.min(baseIntensity, 0.1) : baseIntensity;
  const showBorder = config.cueMode === 'border' || config.cueMode === 'both';
  const showVignette = config.cueMode === 'vignette' || config.cueMode === 'both';

  // Slightly warmer tint for the 20-20-20 break cue helps distinguish it peripherally.
  const cueConfig: CueVisualConfig =
    kind === 'break_20_20_20'
      ? { ...config, borderWidthPx: Math.min(2, config.borderWidthPx) }
      : config;
  applyCueStyles(borderEl, vignetteEl, cueConfig, kind === 'break_20_20_20' ? 1.35 : 1);

  if (kind === 'break_20_20_20') {
    const breakIntensity = Math.min(0.18, intensity * 1.25);
    const keyframes: Keyframe[] = reduced
      ? [
          { opacity: 0, offset: 0 },
          { opacity: intensity, offset: 0.35 },
          { opacity: intensity, offset: 0.65 },
          { opacity: 0, offset: 1 },
        ]
      : [
          { opacity: 0, offset: 0 },
          { opacity: breakIntensity, offset: 0.2 },
          { opacity: 0, offset: 0.42 },
          { opacity: 0, offset: 0.56 },
          { opacity: breakIntensity, offset: 0.76 },
          { opacity: 0, offset: 1 },
        ];
    const timing: KeyframeAnimationOptions = {
      duration: 2000,
      easing: 'cubic-bezier(0.4, 0, 0.2, 1)',
      fill: 'none',
    };
    if (showBorder) borderEl.animate(keyframes, timing);
    if (showVignette) vignetteEl.animate(keyframes, timing);
    return;
  }

  // Regular peripheral blink cue.
  if (showBorder) {
    const borderDuration = reduced ? 520 : 360;
    borderEl.animate(
      [
        { opacity: 0, offset: 0 },
        { opacity: intensity, offset: 0.46 },
        { opacity: 0, offset: 1 },
      ],
      {
        duration: borderDuration,
        easing: 'cubic-bezier(0.4, 0, 0.2, 1)',
        fill: 'none',
      }
    );
  }

  if (showVignette) {
    // Down ~200ms (0.43 * 460ms), then smoothly restore to 0% over ~260ms.
    const vigDuration = reduced ? 560 : 460;
    const vigPeak = Math.min(0.18, intensity * 1.0);
    vignetteEl.animate(
      [
        { opacity: 0, offset: 0, easing: 'cubic-bezier(0.25, 0.1, 0.25, 1)' },
        { opacity: vigPeak, offset: 0.435, easing: 'cubic-bezier(0.4, 0, 0.2, 1)' },
        { opacity: 0, offset: 1 },
      ],
      {
        duration: vigDuration,
        fill: 'none',
      }
    );
  }
}

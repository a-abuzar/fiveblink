import type { CueKind, CueMode } from './types';

export interface CueVisualConfig {
  cueMode: CueMode;
  intensity: number;
  tintColor: string;
  borderWidthPx: number;
  respectReducedMotion: boolean;
}

export const MIN_INTENSITY = 0.05;
export const MAX_INTENSITY = 1.0;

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
    return [125, 211, 252];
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
  const width = clamp(Math.round(config.borderWidthPx), 1, 6);
  const glowAlpha = Math.min(1, 0.58 * scaleGlow);
  const tightAlpha = Math.min(1, 0.85 * scaleGlow);
  borderEl.style.setProperty('--cue-border-width', `${width}px`);
  borderEl.style.setProperty('--cue-color', `rgb(${r}, ${g}, ${b})`);
  borderEl.style.setProperty('--cue-glow', `rgba(${r}, ${g}, ${b}, ${glowAlpha.toFixed(3)})`);
  borderEl.style.setProperty(
    '--cue-glow-tight',
    `rgba(${r}, ${g}, ${b}, ${tightAlpha.toFixed(3)})`
  );
  // Give the vignette a very faint tint edge wash so it stays readable on dark IDE themes too.
  vignetteEl.style.setProperty('--cue-tint-soft', `rgba(${r}, ${g}, ${b}, 0.16)`);
}

export function playCue(
  borderEl: HTMLElement,
  vignetteEl: HTMLElement,
  config: CueVisualConfig,
  kind: CueKind
): void {
  // Cancel any in-flight animations so rapid re-triggers stay smooth.
  for (const anim of borderEl.getAnimations()) anim.cancel();
  for (const anim of vignetteEl.getAnimations()) anim.cancel();

  const reduced = config.respectReducedMotion && isOsReducedMotion();
  const intensity = clamp(config.intensity, MIN_INTENSITY, MAX_INTENSITY);
  const showBorder = config.cueMode === 'border' || config.cueMode === 'both';
  const showVignette = config.cueMode === 'vignette' || config.cueMode === 'both';

  // Boost peak slightly for the 20-20-20 break cue while keeping reduced-motion calm.
  applyCueStyles(borderEl, vignetteEl, config, kind === 'break_20_20_20' ? 1.25 : 1);

  if (kind === 'break_20_20_20') {
    const breakBorderPeak = Math.min(1, intensity * 1.2);
    const breakVigPeak = Math.min(0.95, intensity * 1.15);

    const makeBreakFrames = (peak: number): Keyframe[] =>
      reduced
        ? [
            { opacity: 0, offset: 0 },
            { opacity: peak, offset: 0.3 },
            { opacity: peak, offset: 0.68 },
            { opacity: 0, offset: 1 },
          ]
        : [
            { opacity: 0, offset: 0 },
            { opacity: peak, offset: 0.18 },
            { opacity: peak, offset: 0.28 },
            { opacity: 0, offset: 0.44 },
            { opacity: 0, offset: 0.54 },
            { opacity: peak, offset: 0.72 },
            { opacity: peak, offset: 0.82 },
            { opacity: 0, offset: 1 },
          ];

    const timing: KeyframeAnimationOptions = {
      duration: 2200,
      easing: 'cubic-bezier(0.4, 0, 0.2, 1)',
      fill: 'none',
    };
    if (showBorder) borderEl.animate(makeBreakFrames(breakBorderPeak), timing);
    if (showVignette) vignetteEl.animate(makeBreakFrames(breakVigPeak), timing);
    return;
  }

  // Regular peripheral blink cue with a brief hold at peak so the eye reliably registers it.
  if (showBorder) {
    const borderDuration = reduced ? 650 : 480;
    borderEl.animate(
      [
        { opacity: 0, offset: 0, easing: 'cubic-bezier(0.25, 0.1, 0.25, 1)' },
        { opacity: intensity, offset: 0.32 },
        { opacity: intensity, offset: 0.56, easing: 'cubic-bezier(0.4, 0, 0.2, 1)' },
        { opacity: 0, offset: 1 },
      ],
      {
        duration: borderDuration,
        fill: 'none',
      }
    );
  }

  if (showVignette) {
    // Smooth ~200ms eyelid close, brief ~75ms hold, smooth ~245ms reopen.
    const vigDuration = reduced ? 680 : 520;
    const vigPeak = Math.min(0.92, intensity * 0.95);
    vignetteEl.animate(
      [
        { opacity: 0, offset: 0, easing: 'cubic-bezier(0.25, 0.1, 0.25, 1)' },
        { opacity: vigPeak, offset: 0.38 },
        { opacity: vigPeak, offset: 0.52, easing: 'cubic-bezier(0.4, 0, 0.2, 1)' },
        { opacity: 0, offset: 1 },
      ],
      {
        duration: vigDuration,
        fill: 'none',
      }
    );
  }
}

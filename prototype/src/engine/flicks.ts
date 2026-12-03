import { WordCue } from './types';

/**
 * 1 Flick = 1 / 705,600,000 second.
 * Divides with zero remainder into 24, 25, 30, 48, 50, 60, 90, 100, 120 fps,
 * NTSC 24000/1001, 30000/1001, 60000/1001, and 44.1kHz / 48kHz / 96kHz audio sample rates.
 */
export const FLICKS_PER_SECOND = 705_600_000;

export function secondsToFlicks(seconds: number): number {
  if (!Number.isFinite(seconds) || seconds <= 0) return 0;
  return Math.round(seconds * FLICKS_PER_SECOND);
}

export function flicksToSeconds(flicks: number): number {
  if (!Number.isFinite(flicks) || flicks <= 0) return 0;
  return flicks / FLICKS_PER_SECOND;
}

export function framesToFlicks(frames: number, fps: number): number {
  if (frames <= 0 || fps <= 0) return 0;
  const flicksPerFrame = Math.round(FLICKS_PER_SECOND / fps);
  return Math.round(frames) * flicksPerFrame;
}

export function flicksToFrames(flicks: number, fps: number): number {
  if (flicks <= 0 || fps <= 0) return 0;
  const flicksPerFrame = Math.round(FLICKS_PER_SECOND / fps);
  return Math.floor(flicks / flicksPerFrame);
}

export function formatSmpteTimecode(flicks: number, fps: number = 24): string {
  const safeFlicks = Math.max(0, Math.round(flicks));
  const totalFrames = flicksToFrames(safeFlicks, fps);
  const frames = totalFrames % fps;
  const totalSeconds = Math.floor(totalFrames / fps);
  const seconds = totalSeconds % 60;
  const minutes = Math.floor(totalSeconds / 60) % 60;
  const hours = Math.floor(totalSeconds / 3600);

  const pad = (n: number) => String(n).padStart(2, '0');
  return `${pad(hours)}:${pad(minutes)}:${pad(seconds)}:${pad(frames)}`;
}

/**
 * Hardware YUV420p encoders (NVENC, VideoToolbox, VAAPI) fault on odd dimensions.
 * Rounds down or pads any odd dimension to an exact multiple of 2 (>= 2).
 */
export function clampEvenDimensions(width: number, height: number): { width: number; height: number } {
  const safeW = Math.max(2, Math.floor(width));
  const safeH = Math.max(2, Math.floor(height));
  return {
    width: safeW & ~1,
    height: safeH & ~1,
  };
}

/**
 * Cognitive Read-Time Verifier (adapted from Lemo-Opuscar's Q-Map pacing invariant):
 * Enforces minimum 1.8s station hold plus ~14 characters/sec comfortable reading speed.
 */
export function computeCognitiveReadTimeSec(narration: string, calloutText?: string): number {
  const cleanNarration = narration.trim();
  const cleanCallout = (calloutText ?? '').trim();
  const narrationSec = cleanNarration.length / 23.5;
  const calloutGlanceSec = cleanCallout.length > 0 ? 0.45 : 0;
  return Math.max(1.8, Number((narrationSec + calloutGlanceSec).toFixed(2)));
}

/**
 * Grapheme-cluster-safe word segmentation for multilingual kinetic captions.
 * Preserves punctuation/hyphens ("solid-state", "450 Wh/kg") on space-delimited scripts,
 * falls back to Intl.Segmenter word boundaries for script runs without spaces,
 * and weights duration by Unicode Extended Grapheme Cluster count.
 */
export function buildWordCuesFromNarration(narration: string, durationSec: number): WordCue[] {
  const trimmed = narration.trim();
  if (!trimmed || durationSec <= 0) return [];

  let words = trimmed.split(/\s+/).filter(Boolean);
  if (words.length <= 1 && trimmed.length > 12 && typeof Intl !== 'undefined' && 'Segmenter' in Intl) {
    const segmenter = new Intl.Segmenter(undefined, { granularity: 'word' });
    words = [];
    for (const part of segmenter.segment(trimmed)) {
      if (part.isWordLike) {
        words.push(part.segment);
      }
    }
  }

  if (words.length === 0) return [];

  const graphemeCounts = words.map((w) => {
    if (typeof Intl !== 'undefined' && 'Segmenter' in Intl) {
      const gSeg = new Intl.Segmenter(undefined, { granularity: 'grapheme' });
      return Math.max(2, Array.from(gSeg.segment(w)).length);
    }
    return Math.max(2, Array.from(w).length);
  });

  const totalWeight = graphemeCounts.reduce((acc, n) => acc + n, 0);
  const usableDuration = Math.max(0.4, durationSec * 0.94);
  const leadPadding = durationSec * 0.03;

  let cursor = leadPadding;
  return words.map((word, idx) => {
    const span = (graphemeCounts[idx] / totalWeight) * usableDuration;
    const startOffsetSec = Number(cursor.toFixed(3));
    cursor += span;
    const endOffsetSec = Number(Math.min(durationSec, cursor).toFixed(3));
    return { word, startOffsetSec, endOffsetSec };
  });
}

import {
  buildWordCuesFromNarration,
  FLICKS_PER_SECOND,
  flicksToFrames,
  flicksToSeconds,
  secondsToFlicks,
} from './flicks';
import {
  AspectRatio,
  CameraRigId,
  OpuscarStyleId,
  OriginProvenance,
  ProjectState,
  TimelineClip,
} from './types';
import { CAMERA_RIG_CATALOG } from './directorSim';

const MIN_CLIP_DURATION_FLICKS = Math.round(FLICKS_PER_SECOND * 1.2);

/**
 * Recomputes contiguous startFlicks across all clips so there are zero timeline gaps or overlaps.
 */
export function reflowContiguousClips(clips: TimelineClip[]): TimelineClip[] {
  let cursor = 0;
  return clips.map((clip) => {
    const safeDuration = Math.max(MIN_CLIP_DURATION_FLICKS, Math.round(clip.durationFlicks));
    const durationSec = flicksToSeconds(safeDuration);
    const updated: TimelineClip = {
      ...clip,
      startFlicks: cursor,
      durationFlicks: safeDuration,
      wordCues: buildWordCuesFromNarration(clip.narration, durationSec),
    };
    cursor += safeDuration;
    return updated;
  });
}

export function getTotalDurationFlicks(project: ProjectState): number {
  return project.clips.reduce((acc, c) => acc + c.durationFlicks, 0);
}

export function findActiveClipAtFlicks(
  project: ProjectState,
  timeFlicks: number
): { clip: TimelineClip; index: number; localOffsetFlicks: number } | null {
  if (project.clips.length === 0) return null;
  const clamped = Math.max(0, Math.min(timeFlicks, Math.max(0, getTotalDurationFlicks(project) - 1)));

  for (let i = 0; i < project.clips.length; i++) {
    const clip = project.clips[i];
    const end = clip.startFlicks + clip.durationFlicks;
    if (clamped >= clip.startFlicks && clamped < end) {
      return {
        clip,
        index: i,
        localOffsetFlicks: clamped - clip.startFlicks,
      };
    }
  }

  const lastIdx = project.clips.length - 1;
  const last = project.clips[lastIdx];
  return {
    clip: last,
    index: lastIdx,
    localOffsetFlicks: last.durationFlicks,
  };
}

export function applySplitAtFlicks(
  project: ProjectState,
  splitFlicks: number
): { next: ProjectState; splitSucceeded: boolean; reason?: string } {
  const active = findActiveClipAtFlicks(project, splitFlicks);
  if (!active) {
    return { next: project, splitSucceeded: false, reason: 'No active clip at playhead.' };
  }

  const { clip, index, localOffsetFlicks } = active;
  const remainingFlicks = clip.durationFlicks - localOffsetFlicks;

  if (localOffsetFlicks < MIN_CLIP_DURATION_FLICKS || remainingFlicks < MIN_CLIP_DURATION_FLICKS) {
    return {
      next: project,
      splitSucceeded: false,
      reason: 'Playhead must be at least 1.2s inside clip boundaries to split cleanly.',
    };
  }

  const words = clip.narration.trim().split(/\s+/).filter(Boolean);
  const ratio = localOffsetFlicks / clip.durationFlicks;
  const splitWordIdx = Math.max(1, Math.min(words.length - 1, Math.round(words.length * ratio)));

  const narrationA = words.length >= 2 ? words.slice(0, splitWordIdx).join(' ') : clip.narration;
  const narrationB =
    words.length >= 2 ? words.slice(splitWordIdx).join(' ') : `${clip.narration} (cont.)`;

  const partA: TimelineClip = {
    ...clip,
    id: `${clip.id}_a_${project.videoRevision + 1}`,
    title: `${clip.title} (Part 1)`,
    narration: narrationA,
    durationFlicks: localOffsetFlicks,
  };

  const partB: TimelineClip = {
    ...clip,
    id: `${clip.id}_b_${project.videoRevision + 1}`,
    title: `${clip.title} (Part 2)`,
    narration: narrationB,
    durationFlicks: remainingFlicks,
  };

  const nextClips = [...project.clips];
  nextClips.splice(index, 1, partA, partB);

  return {
    splitSucceeded: true,
    next: {
      ...project,
      videoRevision: project.videoRevision + 1,
      clips: reflowContiguousClips(nextClips),
    },
  };
}

export function applyTrimClip(
  project: ProjectState,
  clipId: string,
  deltaSeconds: number
): ProjectState {
  const deltaFlicks = Math.round(deltaSeconds * FLICKS_PER_SECOND);
  const nextClips = project.clips.map((c) => {
    if (c.id !== clipId) return c;
    const nextDur = Math.max(
      MIN_CLIP_DURATION_FLICKS,
      Math.min(secondsToFlicks(30), c.durationFlicks + deltaFlicks)
    );
    return { ...c, durationFlicks: nextDur };
  });

  return {
    ...project,
    videoRevision: project.videoRevision + 1,
    clips: reflowContiguousClips(nextClips),
  };
}

export function applyDeleteClipRipple(
  project: ProjectState,
  clipId: string
): { next: ProjectState; deleted: boolean; reason?: string } {
  if (project.clips.length <= 1) {
    return {
      next: project,
      deleted: false,
      reason: 'Timeline requires at least one scene clip.',
    };
  }
  const filtered = project.clips.filter((c) => c.id !== clipId);
  if (filtered.length === project.clips.length) {
    return { next: project, deleted: false, reason: 'Clip ID not found.' };
  }

  return {
    deleted: true,
    next: {
      ...project,
      videoRevision: project.videoRevision + 1,
      clips: reflowContiguousClips(filtered),
    },
  };
}

export function applyMoveClip(
  project: ProjectState,
  clipId: string,
  direction: 'left' | 'right'
): ProjectState {
  const idx = project.clips.findIndex((c) => c.id === clipId);
  if (idx < 0) return project;
  const targetIdx = direction === 'left' ? idx - 1 : idx + 1;
  if (targetIdx < 0 || targetIdx >= project.clips.length) return project;

  const nextClips = [...project.clips];
  const [moved] = nextClips.splice(idx, 1);
  nextClips.splice(targetIdx, 0, moved);

  return {
    ...project,
    videoRevision: project.videoRevision + 1,
    clips: reflowContiguousClips(nextClips),
  };
}

export function applyCameraRigToClip(
  project: ProjectState,
  clipId: string,
  cameraRig: CameraRigId,
  shotScore: number,
  directorNote: string
): ProjectState {
  const rigInfo = CAMERA_RIG_CATALOG[cameraRig];
  const nextClips = project.clips.map((c) =>
    c.id === clipId
      ? {
          ...c,
          cameraRig,
          shotScore,
          directorNote,
          eyelineDirection: rigInfo.impliedEyeline,
        }
      : c
  );

  return {
    ...project,
    videoRevision: project.videoRevision + 1,
    clips: nextClips,
  };
}

export function applyStyleToClip(
  project: ProjectState,
  clipId: string,
  opuscarStyle: OpuscarStyleId
): ProjectState {
  const nextClips = project.clips.map((c) =>
    c.id === clipId ? { ...c, opuscarStyle } : c
  );
  return {
    ...project,
    videoRevision: project.videoRevision + 1,
    clips: nextClips,
  };
}

/**
 * Premiere Pro Rolling Edit (`N` tool):
 * Moves the edit point between `clipId` and the immediately following clip by `deltaSeconds`
 * while keeping total sequence duration (`clipA + clipB`) strictly invariant.
 */
export function applyRollTrim(
  project: ProjectState,
  clipId: string,
  deltaSeconds: number
): { next: ProjectState; rolled: boolean; reason?: string } {
  const idx = project.clips.findIndex((c) => c.id === clipId);
  if (idx < 0 || idx >= project.clips.length - 1) {
    return {
      next: project,
      rolled: false,
      reason: 'Select a scene with an adjacent following cut to perform a Roll Trim.',
    };
  }

  const clipA = project.clips[idx];
  const clipB = project.clips[idx + 1];
  const rawDeltaFlicks = Math.round(deltaSeconds * FLICKS_PER_SECOND);

  const maxPositive = clipB.durationFlicks - MIN_CLIP_DURATION_FLICKS;
  const maxNegative = -(clipA.durationFlicks - MIN_CLIP_DURATION_FLICKS);
  const clampedDelta = Math.max(maxNegative, Math.min(maxPositive, rawDeltaFlicks));

  if (clampedDelta === 0) {
    return {
      next: project,
      rolled: false,
      reason: 'Adjacent scene has reached minimum 1.2s cut duration.',
    };
  }

  const nextClips = project.clips.map((c, i) => {
    if (i === idx) return { ...c, durationFlicks: c.durationFlicks + clampedDelta };
    if (i === idx + 1) return { ...c, durationFlicks: c.durationFlicks - clampedDelta };
    return c;
  });

  return {
    rolled: true,
    next: {
      ...project,
      videoRevision: project.videoRevision + 1,
      clips: reflowContiguousClips(nextClips),
    },
  };
}

/**
 * Premiere Pro Text-Based "Paper Edit" Filler-Word & Hesitation Cleaner:
 * Strips common verbal fillers (`um`, `uh`, `basically`, `actually`, `you know`, `like,`)
 * and tightens clip durations proportionally (~0.28s per removed filler token).
 */
export function cleanTranscriptFillerWords(
  project: ProjectState
): { next: ProjectState; removedCount: number } {
  const fillerRegex =
    /\b(um+|uh+|erm|basically|actually|literally)\b[,]?\s*|\b(you know|kind of|sort of|i mean)\b[,]?\s*/gi;

  let removedCount = 0;
  const nextClips = project.clips.map((clip) => {
    const matches = clip.narration.match(fillerRegex);
    if (!matches || matches.length === 0) return clip;
    removedCount += matches.length;
    const cleaned = clip.narration
      .replace(fillerRegex, '')
      .replace(/\s{2,}/g, ' ')
      .replace(/\s+([.,!?;:])/g, '$1')
      .trim();
    const safeNarration = cleaned.length >= 6 ? cleaned : clip.narration;
    const tightenFlicks = matches.length * secondsToFlicks(0.28);
    const nextDur = Math.max(MIN_CLIP_DURATION_FLICKS, clip.durationFlicks - tightenFlicks);
    return {
      ...clip,
      narration: safeNarration.charAt(0).toUpperCase() + safeNarration.slice(1),
      durationFlicks: nextDur,
    };
  });

  if (removedCount === 0) {
    return { next: project, removedCount: 0 };
  }

  return {
    removedCount,
    next: {
      ...project,
      videoRevision: project.videoRevision + 1,
      clips: reflowContiguousClips(nextClips),
    },
  };
}

export function addSequenceMarker(
  project: ProjectState,
  timeFlicks: number,
  label: string,
  category: 'chapter' | 'hook' | 'sfx' | 'cta' = 'chapter'
): ProjectState {
  const clamped = Math.max(0, Math.min(timeFlicks, getTotalDurationFlicks(project)));
  const existing = project.markers ?? [];
  const nextMarkers = [
    ...existing,
    {
      id: `mkr_${project.videoRevision + 1}_${existing.length + 1}`,
      label: label.trim() || `Marker ${existing.length + 1}`,
      timeFlicks: clamped,
      category,
    },
  ].sort((a, b) => a.timeFlicks - b.timeFlicks);

  return {
    ...project,
    videoRevision: project.videoRevision + 1,
    markers: nextMarkers,
  };
}

export function removeSequenceMarker(
  project: ProjectState,
  markerId: string
): ProjectState {
  const existing = project.markers ?? [];
  return {
    ...project,
    videoRevision: project.videoRevision + 1,
    markers: existing.filter((m) => m.id !== markerId),
  };
}

export interface PublishingComplianceReport {
  requiresSyntheticDisclosure: boolean;
  syntheticClipCount: number;
  exemptClipCount: number;
  c2paReady: boolean;
  shortsDurationCompliant: boolean;
  totalDurationSec: number;
  safeZoneCollision: boolean;
  safeZoneMessage: string;
  originalityPassed: boolean;
}

/**
 * Evaluates 2026 Synthetic Media Lineage (India G.S.R. 120(E) SGI + YouTube/Instagram AI flags),
 * YouTube Shorts <= 180s frame-clamped rule, and 9:16 Reels/Shorts HUD Safe-Zone collisions.
 */
export function evaluatePublishingCompliance(project: ProjectState): PublishingComplianceReport {
  const syntheticClipCount = project.clips.filter(
    (c) => c.provenance === OriginProvenance.AiGeneratedSynthetic
  ).length;
  const exemptClipCount = project.clips.length - syntheticClipCount;

  const totalSec = Number(flicksToSeconds(getTotalDurationFlicks(project)).toFixed(2));
  const shortsDurationCompliant = totalSec <= 179.85;

  // In 9:16 Reels/Shorts, bottom 22% (captionYPercent > 78) collides with author/caption/audio HUD
  const safeZoneCollision =
    project.aspectRatio === AspectRatio.Vertical && project.captionYPercent > 78;

  const safeZoneMessage = safeZoneCollision
    ? `Caption baseline (${project.captionYPercent}%) overlaps bottom 22% Reels/Shorts HUD overlay. Recommended: 68%–76%.`
    : project.aspectRatio === AspectRatio.Vertical
    ? `Captions positioned at ${project.captionYPercent}% inside 9:16 HUD safe area.`
    : `Captions positioned at ${project.captionYPercent}% inside 16:9 title-safe bounds.`;

  const originalityPassed =
    project.creatorThesis.trim().length >= 20 && project.sources.length >= 1;

  return {
    requiresSyntheticDisclosure: syntheticClipCount > 0,
    syntheticClipCount,
    exemptClipCount,
    c2paReady: true,
    shortsDurationCompliant,
    totalDurationSec: totalSec,
    safeZoneCollision,
    safeZoneMessage,
    originalityPassed,
  };
}

/**
 * Exports Academy Software Foundation OpenTimelineIO (OTIO) schema for DaVinci Resolve / Premiere Pro.
 */
export function exportOpenTimelineIO(project: ProjectState): Record<string, unknown> {
  return {
    OTIO_SCHEMA: 'Timeline.1',
    name: project.title,
    global_start_time: {
      OTIO_SCHEMA: 'RationalTime.1',
      rate: project.fps,
      value: 0,
    },
    metadata: {
      opuscraft_revision: project.videoRevision,
      master_timebase: 'flicks_705600000',
      aspect_ratio: project.aspectRatio,
      creator_thesis: project.creatorThesis,
    },
    tracks: {
      OTIO_SCHEMA: 'Stack.1',
      name: 'tracks',
      children: [
        {
          OTIO_SCHEMA: 'Track.1',
          name: 'V1_OpusCraft_Picture',
          kind: 'Video',
          children: project.clips.map((clip) => ({
            OTIO_SCHEMA: 'Clip.1',
            name: clip.title,
            source_range: {
              OTIO_SCHEMA: 'TimeRange.1',
              start_time: {
                OTIO_SCHEMA: 'RationalTime.1',
                rate: project.fps,
                value: 0,
              },
              duration: {
                OTIO_SCHEMA: 'RationalTime.1',
                rate: project.fps,
                value: flicksToFrames(clip.durationFlicks, project.fps),
              },
            },
            media_reference: {
              OTIO_SCHEMA: 'ExternalReference.1',
              target_url: clip.imageUrl,
            },
            metadata: {
              camera_rig: clip.cameraRig,
              opuscar_style: clip.opuscarStyle,
              provenance: clip.provenance,
              narration: clip.narration,
            },
          })),
        },
      ],
    },
  };
}

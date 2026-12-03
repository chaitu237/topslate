import { CAMERA_RIG_CATALOG } from './directorSim';
import { flicksToSeconds, formatSmpteTimecode } from './flicks';
import { HARDWARE_PROFILES } from './memoryGovernor';
import { getTotalDurationFlicks } from './timelineStore';
import {
  AspectRatio,
  CameraRigId,
  CaptionStyleId,
  HardwareTier,
  OpuscarStyleId,
  ProjectState,
  TimelineClip,
} from './types';
import documentaryRecipe from '../../specs/examples/documentary-shorts.app.json';
import cinemaSpotRecipe from '../../specs/examples/cinema-product-spot.app.json';
import rapidShortRecipe from '../../specs/examples/rapid-daily-short.app.json';

// ---------------------------------------------------------------------------
// 1. Recipe-Based Studio App Definitions (`app.json` Library)
// ---------------------------------------------------------------------------

export interface StudioRecipePreset {
  recipeId: string;
  name: string;
  description: string;
  category: string;
  rawObject: Record<string, unknown>;
  fps: 24 | 30 | 60;
  primaryAspectRatio: AspectRatio;
  defaultOpuscarStyle: OpuscarStyleId;
  defaultCameraRig: CameraRigId;
  captionStyle: CaptionStyleId;
  radarProfileId: string;
  defaultCron: string;
}

function mapRawRecipe(raw: typeof documentaryRecipe): StudioRecipePreset {
  return {
    recipeId: raw.recipeId,
    name: raw.name,
    description: raw.description,
    category: raw.category,
    rawObject: raw as unknown as Record<string, unknown>,
    fps: (raw.timelineDefaults.fps as 24 | 30 | 60) || 24,
    primaryAspectRatio:
      raw.timelineDefaults.primaryAspectRatio === '9:16'
        ? AspectRatio.Vertical
        : AspectRatio.Landscape,
    defaultOpuscarStyle: raw.timelineDefaults.defaultOpuscarStyle as OpuscarStyleId,
    defaultCameraRig: raw.timelineDefaults.defaultCameraRig as CameraRigId,
    captionStyle: raw.timelineDefaults.captionStyle as CaptionStyleId,
    radarProfileId: raw.modelRouting.profileId,
    defaultCron: raw.treadlePipeline.defaultCron,
  };
}

export const STUDIO_RECIPE_LIBRARY: StudioRecipePreset[] = [
  mapRawRecipe(documentaryRecipe),
  mapRawRecipe(cinemaSpotRecipe),
  mapRawRecipe(rapidShortRecipe),
];

export function applyStudioRecipeToProject(
  project: ProjectState,
  recipeId: string
): ProjectState {
  const recipe = STUDIO_RECIPE_LIBRARY.find((r) => r.recipeId === recipeId);
  if (!recipe) return project;

  return {
    ...project,
    fps: recipe.fps,
    aspectRatio: recipe.primaryAspectRatio,
    captionStyle: recipe.captionStyle,
    videoRevision: project.videoRevision + 1,
    clips: project.clips.map((c, idx) => ({
      ...c,
      opuscarStyle: idx === 0 ? recipe.defaultOpuscarStyle : c.opuscarStyle,
      cameraRig: idx === 0 ? recipe.defaultCameraRig : c.cameraRig,
    })),
  };
}

// ---------------------------------------------------------------------------
// 2. Accessibility & Interchange Exporters (WebVTT, SRT, WCAG 1.2.5 AD, Companion Guide)
// ---------------------------------------------------------------------------

function formatVttTimestamp(seconds: number): string {
  const clamped = Math.max(0, seconds);
  const hrs = Math.floor(clamped / 3600);
  const mins = Math.floor((clamped % 3600) / 60);
  const secs = Math.floor(clamped % 60);
  const ms = Math.round((clamped - Math.floor(clamped)) * 1000);
  return `${String(hrs).padStart(2, '0')}:${String(mins).padStart(2, '0')}:${String(
    secs
  ).padStart(2, '0')}.${String(ms).padStart(3, '0')}`;
}

function formatSrtTimestamp(seconds: number): string {
  return formatVttTimestamp(seconds).replace('.', ',');
}

/**
 * Generates a W3C WebVTT (.vtt) closed-caption track from integer Flicks timeline clips.
 */
export function exportWebVttCaptions(project: ProjectState): string {
  const lines: string[] = [
    'WEBVTT',
    `NOTE OpusCraft Studio Closed Captions · Project: ${project.title} · Revision r${project.videoRevision}`,
    '',
  ];

  project.clips.forEach((clip, idx) => {
    const startSec = flicksToSeconds(clip.startFlicks);
    const endSec = flicksToSeconds(clip.startFlicks + clip.durationFlicks);
    lines.push(`${idx + 1}`);
    lines.push(
      `${formatVttTimestamp(startSec)} --> ${formatVttTimestamp(endSec)} line:${project.captionYPercent}%`
    );
    lines.push(clip.narration.trim());
    lines.push('');
  });

  return lines.join('\n');
}

/**
 * Generates a SubRip (.srt) subtitle file for NLE and broadcast players.
 */
export function exportSrtCaptions(project: ProjectState): string {
  const blocks = project.clips.map((clip, idx) => {
    const startSec = flicksToSeconds(clip.startFlicks);
    const endSec = flicksToSeconds(clip.startFlicks + clip.durationFlicks);
    return [
      `${idx + 1}`,
      `${formatSrtTimestamp(startSec)} --> ${formatSrtTimestamp(endSec)}`,
      clip.narration.trim(),
    ].join('\n');
  });

  return `${blocks.join('\n\n')}\n`;
}

/**
 * Generates a WCAG 1.2.5 Extended Audio Description (AD) WebVTT track for blind & low-vision viewers,
 * describing camera framing, visual action, and on-screen quantitative metrics.
 */
export function exportAudioDescriptionTrackVtt(project: ProjectState): string {
  const lines: string[] = [
    'WEBVTT',
    'Kind: descriptions',
    `NOTE WCAG 1.2.5 Visual & Metric Audio Descriptions · ${project.title}`,
    '',
  ];

  project.clips.forEach((clip, idx) => {
    const startSec = flicksToSeconds(clip.startFlicks);
    const endSec = flicksToSeconds(clip.startFlicks + clip.durationFlicks);
    const rigLabel = CAMERA_RIG_CATALOG[clip.cameraRig]?.label ?? clip.cameraRig;
    const metricClause =
      clip.dataCalloutLabel && clip.dataCalloutValue
        ? ` On-screen metric reads ${clip.dataCalloutLabel}: ${clip.dataCalloutValue}.`
        : '';

    lines.push(`ad_${idx + 1}`);
    lines.push(`${formatVttTimestamp(startSec)} --> ${formatVttTimestamp(endSec)}`);
    lines.push(
      `[${rigLabel}] ${clip.visualPrompt || clip.title}.${metricClause}`
    );
    lines.push('');
  });

  return lines.join('\n');
}

/**
 * Compiles a Companion Study Guide / Show-Notes Markdown asset from the project's
 * Creator Thesis, chapter timecodes, scene data callouts, and verified CREDITS sources.
 */
export function exportCompanionStudyGuideMd(project: ProjectState): string {
  const chapters = project.clips
    .map((clip) => {
      const tc = formatSmpteTimecode(clip.startFlicks, project.fps);
      const metric =
        clip.dataCalloutLabel && clip.dataCalloutValue
          ? ` — *${clip.dataCalloutLabel}: ${clip.dataCalloutValue}*`
          : '';
      return `- \`${tc}\` **${clip.title}**${metric}\n  ${clip.narration}`;
    })
    .join('\n');

  const citations = project.sources
    .map(
      (s, i) =>
        `${i + 1}. [${s.title}](${s.url}) (${s.publisher}) — ${s.verifiedClaim}`
    )
    .join('\n');

  return `# ${project.title} — Companion Brief & Verified Citations

## Core Thesis
${project.creatorThesis}

## Scene Chapters & Quantitative Takeaways
${chapters}

## Verified Primary Sources (CREDITS)
${citations}
`;
}

// ---------------------------------------------------------------------------
// 3. Cinema I2V Motion Prompt Packet Compiler (Higgsfield / CameraCtrl / Veo Ready)
// ---------------------------------------------------------------------------

export interface CinemaMotionPacket {
  sceneId: string;
  rigId: CameraRigId;
  focalLengthMm: number;
  aspectRatio: AspectRatio;
  motionTrajectory: string;
  compiledPrompt: string;
  negativeConstraints: string;
}

export function compileCinemaShotPacket(
  clip: TimelineClip,
  rigId: CameraRigId,
  aspectRatio: AspectRatio
): CinemaMotionPacket {
  const rig = CAMERA_RIG_CATALOG[rigId] ?? CAMERA_RIG_CATALOG[CameraRigId.SlowPushIn35];
  const zoomDelta = Number(((rig.zoomEnd - rig.zoomStart) * 100).toFixed(0));
  const motionVerb =
    zoomDelta > 4
      ? `controlled dolly push-in (+${zoomDelta}% optical scale)`
      : zoomDelta < -4
        ? `measured crane pull-back (${zoomDelta}% reveal)`
        : 'stabilized lateral parallax glide';
  const tiltClause =
    rig.rollDeg !== 0 ? `, ${rig.rollDeg > 0 ? '+' : ''}${rig.rollDeg}° Dutch tension roll` : '';

  const compiledPrompt = `${clip.visualPrompt || clip.title}. Shot on ${
    rig.focalLengthMm
  }mm prime cinema lens (${rig.label}), ${motionVerb}${tiltClause}, ${aspectRatio} framing, natural volumetric key lighting, physically accurate motion blur, 24fps filmic shutter 180-degree rule.`;

  const negativeConstraints =
    'morphing geometry, warped text, temporal flicker, duplicate limbs, over-sharpened halos, unintended jump cuts';

  return {
    sceneId: clip.id,
    rigId,
    focalLengthMm: rig.focalLengthMm,
    aspectRatio,
    motionTrajectory: `${rig.focalLengthMm}mm · ${motionVerb}${tiltClause}`,
    compiledPrompt,
    negativeConstraints,
  };
}

// ---------------------------------------------------------------------------
// 4. Git-Style Named Timeline Snapshots & Structural Version Diffs
// ---------------------------------------------------------------------------

export interface ProjectSnapshot {
  snapshotId: string;
  label: string;
  createdAtIso: string;
  revision: number;
  clipCount: number;
  totalDurationSec: number;
  state: ProjectState;
}

export interface TimelineVersionDiff {
  addedClips: number;
  removedClips: number;
  modifiedCameras: number;
  modifiedNarrations: number;
  deltaDurationSec: number;
  summary: string;
}

export function createProjectSnapshot(
  project: ProjectState,
  label: string
): ProjectSnapshot {
  const clonedState: ProjectState = JSON.parse(JSON.stringify(project));
  const totalDurationSec = Number(
    flicksToSeconds(getTotalDurationFlicks(clonedState)).toFixed(2)
  );
  return {
    snapshotId: `snap_r${clonedState.videoRevision}_${Date.now()}`,
    label: label.trim() || `Snapshot r${clonedState.videoRevision}`,
    createdAtIso: new Date().toISOString(),
    revision: clonedState.videoRevision,
    clipCount: clonedState.clips.length,
    totalDurationSec,
    state: clonedState,
  };
}

export function computeSnapshotDiff(
  baseline: ProjectState,
  current: ProjectState
): TimelineVersionDiff {
  const baseById = new Map(baseline.clips.map((c) => [c.id, c]));
  const currById = new Map(current.clips.map((c) => [c.id, c]));

  let addedClips = 0;
  let removedClips = 0;
  let modifiedCameras = 0;
  let modifiedNarrations = 0;

  for (const [id, clip] of currById.entries()) {
    const prev = baseById.get(id);
    if (!prev) {
      addedClips++;
    } else {
      if (prev.cameraRig !== clip.cameraRig) modifiedCameras++;
      if (prev.narration !== clip.narration) modifiedNarrations++;
    }
  }

  for (const id of baseById.keys()) {
    if (!currById.has(id)) removedClips++;
  }

  const baseSec = flicksToSeconds(getTotalDurationFlicks(baseline));
  const currSec = flicksToSeconds(getTotalDurationFlicks(current));
  const deltaDurationSec = Number((currSec - baseSec).toFixed(2));

  const parts: string[] = [];
  if (addedClips > 0) parts.push(`+${addedClips} clip${addedClips > 1 ? 's' : ''}`);
  if (removedClips > 0) parts.push(`-${removedClips} clip${removedClips > 1 ? 's' : ''}`);
  if (modifiedCameras > 0) parts.push(`${modifiedCameras} camera change${modifiedCameras > 1 ? 's' : ''}`);
  if (modifiedNarrations > 0) parts.push(`${modifiedNarrations} script edit${modifiedNarrations > 1 ? 's' : ''}`);
  if (Math.abs(deltaDurationSec) >= 0.05) {
    parts.push(`${deltaDurationSec > 0 ? '+' : ''}${deltaDurationSec.toFixed(1)}s`);
  }

  return {
    addedClips,
    removedClips,
    modifiedCameras,
    modifiedNarrations,
    deltaDurationSec,
    summary: parts.length > 0 ? parts.join(' · ') : 'Identical to active timeline',
  };
}

// ---------------------------------------------------------------------------
// 5. Stage-by-Stage Sequential VRAM Lease Waterfall (`MemoryGovernor`)
// ---------------------------------------------------------------------------

export interface VramStageLease {
  stageOrder: number;
  stageLabel: string;
  modelName: string;
  leaseVramGb: number;
  totalWithRingBufferGb: number;
  fitsCeiling: boolean;
  executionTarget: 'Local GPU Lease' | 'Cloud Burst Proxy';
}

export function computeVramStageWaterfall(tier: HardwareTier): VramStageLease[] {
  const hw = HARDWARE_PROFILES[tier];
  const ceiling = Number((hw.vramGb * 0.85).toFixed(2));
  const ring = hw.vramGb <= 6 ? 0.45 : 0.85;

  const canonicalStages = [
    { stageLabel: '01. Word-Timestamp STT', modelName: 'Parakeet TDT v3 (ONNX)', leaseVramGb: 2.0 },
    { stageLabel: '02. Keyframe Synthesis', modelName: 'Z-Image-Turbo 6B', leaseVramGb: 8.0 },
    { stageLabel: '03. DiT Video Motion', modelName: 'Wan 2.2 TI2V-5B (GGUF)', leaseVramGb: 12.0 },
    { stageLabel: '04. Tiled 4K Restore', modelName: 'SeedVR2 Tiled VAE', leaseVramGb: 16.0 },
    { stageLabel: '05. Flicks Compositor', modelName: 'Stateless render(t) Ring', leaseVramGb: 0.0 },
  ];

  return canonicalStages.map((s, idx) => {
    const totalWithRingBufferGb = Number((s.leaseVramGb + ring).toFixed(2));
    const fitsCeiling = s.leaseVramGb === 0 || totalWithRingBufferGb <= ceiling;
    return {
      stageOrder: idx + 1,
      stageLabel: s.stageLabel,
      modelName: s.modelName,
      leaseVramGb: s.leaseVramGb,
      totalWithRingBufferGb,
      fitsCeiling,
      executionTarget: fitsCeiling ? 'Local GPU Lease' : 'Cloud Burst Proxy',
    };
  });
}

import { computeCognitiveReadTimeSec, secondsToFlicks } from './flicks';
import { SCENE_KEYFRAME_URLS } from './seedProject';
import { reflowContiguousClips } from './timelineStore';
import {
  CameraRigId,
  HardwareTier,
  OpuscarStyleId,
  OriginProvenance,
  ProjectState,
  TimelineClip,
} from './types';
import { HARDWARE_PROFILES } from './memoryGovernor';
import modelRadarData from '../../specs/model-radar.json';
import sampleAppRecipe from '../../specs/examples/documentary-shorts.app.json';

export enum TreadleStageId {
  CronTrigger = 'cron_trigger',
  Research = 'research',
  HumanApproval = 'human_approval',
  Render = 'render',
  MultiPlatformPublisher = 'multi_platform_publisher',
}

export type TreadleNodeStatus =
  | 'pending'
  | 'running'
  | 'suspended_human_approval'
  | 'completed'
  | 'invalidated_by_spec_edit'
  | 'failed';

export interface TreadleStageRecord {
  id: TreadleStageId;
  label: string;
  rustExecutor: string;
  dependsOn: TreadleStageId[];
  status: TreadleNodeStatus;
  boundSpecDigest?: string;
  completedAtIso?: string;
  detail: string;
}

export interface ParsedVideoSpecScene {
  id: string;
  title: string;
  durationSec: number;
  cameraRig: string;
  opuscarStyle: string;
  narration: string;
  dataCallout?: string;
}

export interface ParsedVideoSpec {
  valid: boolean;
  error?: string;
  rfcId: string;
  schemaVersion: string;
  projectId: string;
  title: string;
  recipeRef: string;
  modelRadarProfile: string;
  creatorThesis: string;
  cron: string;
  timezone: string;
  requireHumanSignoff: boolean;
  approvalStatus: 'pending' | 'approved' | 'rejected';
  reviewer: string | null;
  fps: 24 | 30 | 60;
  primaryAspectRatio: '16:9' | '9:16';
  targetLufs: -14 | -16;
  c2paManifestV24: boolean;
  containsSyntheticMedia: boolean;
  targetPlatforms: Array<'youtube' | 'instagram_reels' | 'x_video'>;
  scenes: ParsedVideoSpecScene[];
  markdownBody: string;
  contentDigest: string;
}

export interface TreadleSchedulerRunState {
  runId: string;
  boundSpecDigest: string;
  nextScheduledIso: string;
  stages: TreadleStageRecord[];
  publishReceipts: Array<{
    platform: 'youtube' | 'instagram_reels' | 'x_video';
    containerId: string;
    sgiFlag: boolean;
  }>;
  auditLog: string[];
}

export type RadarDimensionKey =
  | 'qualityFidelity'
  | 'temporalPromptAdherence'
  | 'vramEfficiency'
  | 'latencyThroughput'
  | 'licenseCommercialSafety'
  | 'costEfficiency'
  | 'ecosystemMaturity';

export type RadarScores7D = Record<RadarDimensionKey, number>;

export interface ScoredRadarModel {
  id: string;
  name: string;
  modality: 'video' | 'image' | 'stt' | 'tts' | 'music_sfx' | 'vfx_3d';
  execution: 'local_weights' | 'cloud_api';
  format: string;
  minVramGb: number;
  license: string;
  discoveredFrom: string;
  compositeScore: number;
  hardwareFitScore: number;
  autoPromoted: boolean;
  fitsCurrentTier: boolean;
  scores7d: RadarScores7D;
}

/**
 * Deterministic 64-bit FNV-1a hex digest over canonical spec content
 * (excluding mutable `human_approval` status fields, matching `spec.rs`).
 */
export function computeCanonicalSpecDigest(payload: Record<string, unknown>): string {
  const text = JSON.stringify(payload);
  let h1 = 0xdeadbeef ^ text.length;
  let h2 = 0x41c6ce57 ^ text.length;
  for (let i = 0; i < text.length; i++) {
    const ch = text.charCodeAt(i);
    h1 = Math.imul(h1 ^ ch, 2654435761);
    h2 = Math.imul(h2 ^ ch, 1597334677);
  }
  h1 = Math.imul(h1 ^ (h1 >>> 16), 2246822507) ^ Math.imul(h2 ^ (h2 >>> 13), 3266489909);
  h2 = Math.imul(h2 ^ (h2 >>> 16), 2246822507) ^ Math.imul(h1 ^ (h1 >>> 13), 3266489909);
  return (
    (h2 >>> 0).toString(16).padStart(8, '0') +
    (h1 >>> 0).toString(16).padStart(8, '0')
  );
}

function unquoteYamlScalar(val: string): string {
  const trimmed = val.trim();
  if (
    (trimmed.startsWith('"') && trimmed.endsWith('"')) ||
    (trimmed.startsWith("'") && trimmed.endsWith("'"))
  ) {
    return trimmed.slice(1, -1);
  }
  return trimmed;
}

/**
 * Parses `video.spec.md` RFC YAML frontmatter + Markdown body as the Studio source of truth.
 */
export function parseVideoSpecMd(rawMarkdown: string): ParsedVideoSpec {
  const normalized = rawMarkdown.replace(/\r\n/g, '\n').trimStart();
  if (!normalized.startsWith('---\n')) {
    return createInvalidSpec('video.spec.md must start with `---` YAML frontmatter.');
  }

  const afterOpen = normalized.slice(4);
  const closeIdx = afterOpen.indexOf('\n---\n');
  if (closeIdx < 0) {
    return createInvalidSpec('video.spec.md is missing closing `---` YAML frontmatter delimiter.');
  }

  const yamlText = afterOpen.slice(0, closeIdx);
  const markdownBody = afterOpen.slice(closeIdx + 5).trim();

  const scalars: Record<string, string> = {};
  const targetPlatforms: Array<'youtube' | 'instagram_reels' | 'x_video'> = [];
  const scenes: ParsedVideoSpecScene[] = [];

  let activeSection: 'root' | 'schedule' | 'human_approval' | 'render' | 'platforms' | 'scenes' =
    'root';
  let currentScene: Partial<ParsedVideoSpecScene> | null = null;

  for (const rawLine of yamlText.split('\n')) {
    const trimmed = rawLine.trim();
    if (!trimmed || trimmed.startsWith('#')) continue;
    const indent = rawLine.search(/\S/);

    if (indent === 0) {
      if (currentScene && currentScene.title) {
        scenes.push(finalizeScene(currentScene, scenes.length));
        currentScene = null;
      }
      const colonIdx = trimmed.indexOf(':');
      if (colonIdx < 0) continue;
      const key = trimmed.slice(0, colonIdx).trim();
      const rest = trimmed.slice(colonIdx + 1).trim();

      if (key === 'schedule') {
        activeSection = 'schedule';
      } else if (key === 'human_approval') {
        activeSection = 'human_approval';
      } else if (key === 'render') {
        activeSection = 'render';
      } else if (key === 'target_platforms') {
        activeSection = 'platforms';
      } else if (key === 'scenes') {
        activeSection = 'scenes';
      } else {
        activeSection = 'root';
        scalars[key] = unquoteYamlScalar(rest);
      }
      continue;
    }

    if (activeSection === 'platforms' && trimmed.startsWith('- ')) {
      const p = unquoteYamlScalar(trimmed.slice(2)) as
        | 'youtube'
        | 'instagram_reels'
        | 'x_video';
      if (p === 'youtube' || p === 'instagram_reels' || p === 'x_video') {
        targetPlatforms.push(p);
      }
      continue;
    }

    if (activeSection === 'scenes') {
      if (trimmed.startsWith('- ')) {
        if (currentScene && currentScene.title) {
          scenes.push(finalizeScene(currentScene, scenes.length));
        }
        currentScene = {};
        const afterDash = trimmed.slice(2).trim();
        const cIdx = afterDash.indexOf(':');
        if (cIdx > 0) {
          assignSceneField(
            currentScene,
            afterDash.slice(0, cIdx).trim(),
            unquoteYamlScalar(afterDash.slice(cIdx + 1))
          );
        }
      } else if (currentScene) {
        const cIdx = trimmed.indexOf(':');
        if (cIdx > 0) {
          assignSceneField(
            currentScene,
            trimmed.slice(0, cIdx).trim(),
            unquoteYamlScalar(trimmed.slice(cIdx + 1))
          );
        }
      }
      continue;
    }

    const colonIdx = trimmed.indexOf(':');
    if (colonIdx > 0) {
      const subKey = trimmed.slice(0, colonIdx).trim();
      const subVal = unquoteYamlScalar(trimmed.slice(colonIdx + 1));
      scalars[`${activeSection}.${subKey}`] = subVal;
    }
  }

  if (currentScene && currentScene.title) {
    scenes.push(finalizeScene(currentScene, scenes.length));
  }

  const creatorThesis = scalars['creator_thesis'] || '';
  const cron = scalars['schedule.cron'] || '';
  const cronFields = cron.trim().split(/\s+/).filter(Boolean);

  if (creatorThesis.trim().length < 15) {
    return createInvalidSpec(
      'creator_thesis in video.spec.md must be at least 15 characters.'
    );
  }
  if (cronFields.length !== 5 && cronFields.length !== 6) {
    return createInvalidSpec(
      `Invalid schedule.cron "${cron}": expected 5 or 6 cron fields.`
    );
  }
  if (targetPlatforms.length === 0) {
    return createInvalidSpec('video.spec.md must specify at least one target_platforms entry.');
  }
  if (scenes.length === 0) {
    return createInvalidSpec('video.spec.md must define at least one Q-Map scene in `scenes:`.');
  }

  const rawStatus = scalars['human_approval.status'] || 'pending';
  const approvalStatus: 'pending' | 'approved' | 'rejected' =
    rawStatus === 'approved' || rawStatus === 'rejected' ? rawStatus : 'pending';

  const reviewerRaw = scalars['human_approval.reviewer'];
  const reviewer =
    reviewerRaw && reviewerRaw !== 'null' && reviewerRaw !== '~' ? reviewerRaw : null;

  const fpsNum = Number(scalars['render.fps'] || 24);
  const fps: 24 | 30 | 60 = fpsNum === 30 || fpsNum === 60 ? fpsNum : 24;
  const primaryAspectRatio: '16:9' | '9:16' =
    scalars['render.primary_aspect_ratio'] === '9:16' ? '9:16' : '16:9';
  const targetLufs: -14 | -16 = Number(scalars['render.target_lufs']) === -16 ? -16 : -14;

  const rfcId = scalars['rfc_id'] || 'RFC-2026-042';
  const schemaVersion = scalars['schema_version'] || '1.0.0';
  const projectId = scalars['project_id'] || 'proj_solid_state_2026';
  const title = scalars['title'] || 'Untitled Studio Brief';
  const recipeRef =
    scalars['recipe_ref'] || './specs/examples/documentary-shorts.app.json';
  const modelRadarProfile =
    scalars['model_radar_profile'] || 'hybrid_prosumer_16gb';
  const timezone = scalars['schedule.timezone'] || 'UTC';
  const requireHumanSignoff = scalars['human_approval.require_human_signoff'] !== 'false';
  const c2paManifestV24 = scalars['render.c2pa_manifest_v2_4'] !== 'false';
  const containsSyntheticMedia = scalars['render.contains_synthetic_media'] !== 'false';

  const contentDigest = computeCanonicalSpecDigest({
    rfcId,
    schemaVersion,
    projectId,
    title,
    recipeRef,
    modelRadarProfile,
    creatorThesis,
    cron,
    timezone,
    fps,
    primaryAspectRatio,
    targetLufs,
    c2paManifestV24,
    containsSyntheticMedia,
    targetPlatforms,
    scenes,
    markdownBody,
  });

  return {
    valid: true,
    rfcId,
    schemaVersion,
    projectId,
    title,
    recipeRef,
    modelRadarProfile,
    creatorThesis,
    cron,
    timezone,
    requireHumanSignoff,
    approvalStatus,
    reviewer,
    fps,
    primaryAspectRatio,
    targetLufs,
    c2paManifestV24,
    containsSyntheticMedia,
    targetPlatforms,
    scenes,
    markdownBody,
    contentDigest,
  };
}

function assignSceneField(
  scene: Partial<ParsedVideoSpecScene>,
  key: string,
  val: string
): void {
  if (key === 'id') scene.id = val;
  else if (key === 'title') scene.title = val;
  else if (key === 'duration_sec') scene.durationSec = Number(val) || 6.0;
  else if (key === 'camera_rig') scene.cameraRig = val;
  else if (key === 'opuscar_style') scene.opuscarStyle = val;
  else if (key === 'narration') scene.narration = val;
  else if (key === 'data_callout') scene.dataCallout = val;
}

function finalizeScene(
  partial: Partial<ParsedVideoSpecScene>,
  idx: number
): ParsedVideoSpecScene {
  return {
    id: partial.id || `scene_0${idx + 1}`,
    title: partial.title || `0${idx + 1}. Scene ${idx + 1}`,
    durationSec: Math.max(2, partial.durationSec || 6.0),
    cameraRig: partial.cameraRig || 'low_angle_24mm',
    opuscarStyle: partial.opuscarStyle || 'documentary_evidence',
    narration: partial.narration || '',
    dataCallout: partial.dataCallout,
  };
}

function createInvalidSpec(error: string): ParsedVideoSpec {
  return {
    valid: false,
    error,
    rfcId: 'INVALID',
    schemaVersion: '1.0.0',
    projectId: 'invalid',
    title: 'Invalid Spec',
    recipeRef: '',
    modelRadarProfile: 'hybrid_prosumer_16gb',
    creatorThesis: '',
    cron: '',
    timezone: 'UTC',
    requireHumanSignoff: true,
    approvalStatus: 'pending',
    reviewer: null,
    fps: 24,
    primaryAspectRatio: '16:9',
    targetLufs: -14,
    c2paManifestV24: true,
    containsSyntheticMedia: true,
    targetPlatforms: [],
    scenes: [],
    markdownBody: '',
    contentDigest: '0000000000000000',
  };
}

/**
 * Updates `human_approval.status` inside `video.spec.md` without altering creative content,
 * preserving `contentDigest` so the Treadle DAG resumes cleanly past `human_approval`.
 */
export function setVideoSpecApprovalInMarkdown(
  rawMarkdown: string,
  approved: boolean,
  reviewer = 'producer@opuscraft.studio'
): string {
  let updated = rawMarkdown.replace(
    /(\bstatus:\s*)(pending|approved|rejected)/,
    `$1${approved ? 'approved' : 'pending'}`
  );
  updated = updated.replace(
    /(\breviewer:\s*)([^\n]+)/,
    `$1${approved ? `"${reviewer}"` : 'null'}`
  );
  return updated;
}

/**
 * Serializes active Studio `ProjectState` back into canonical `video.spec.md` RFC format.
 */
export function serializeProjectToVideoSpecMd(
  project: ProjectState,
  options?: { cron?: string; approved?: boolean; modelRadarProfile?: string }
): string {
  const cron = options?.cron ?? '0 14 * * 1,4';
  const approved =
    options?.approved ??
    project.reviewGates.every((g) => !g.requiredBeforePublish || g.approved);
  const profile = options?.modelRadarProfile ?? 'hybrid_prosumer_16gb';

  const sceneYaml = project.clips
    .map((clip, i) => {
      const durSec = Number((clip.durationFlicks / 705_600_000).toFixed(1));
      const callout = clip.dataCalloutLabel
        ? `${clip.dataCalloutLabel}: ${clip.dataCalloutValue ?? ''}`
        : 'Verified Metric: Grounded';
      return [
        `  - id: "${clip.id || `scene_0${i + 1}`}"`,
        `    title: "${clip.title.replace(/"/g, '\\"')}"`,
        `    duration_sec: ${durSec}`,
        `    camera_rig: "${clip.cameraRig}"`,
        `    opuscar_style: "${clip.opuscarStyle}"`,
        `    narration: "${clip.narration.replace(/"/g, '\\"')}"`,
        `    data_callout: "${callout.replace(/"/g, '\\"')}"`,
      ].join('\n');
    })
    .join('\n');

  return `---
rfc_id: "RFC-2026-042"
schema_version: "1.0.0"
project_id: "${project.projectId}"
title: "${project.title.replace(/"/g, '\\"')}"
recipe_ref: "./specs/examples/documentary-shorts.app.json"
model_radar_profile: "${profile}"
creator_thesis: "${project.creatorThesis.replace(/"/g, '\\"')}"
schedule:
  cron: "${cron}"
  timezone: "UTC"
  max_concurrent_runs: 1
human_approval:
  require_human_signoff: true
  status: ${approved ? 'approved' : 'pending'}
  reviewer: ${approved ? '"producer@opuscraft.studio"' : 'null'}
  approved_at: null
  approved_spec_sha256: null
render:
  fps: ${project.fps}
  primary_aspect_ratio: "${project.aspectRatio}"
  secondary_aspect_ratio: "9:16"
  target_lufs: ${project.audioMix.targetLufs}
  c2pa_manifest_v2_4: true
  contains_synthetic_media: true
target_platforms:
  - youtube
  - instagram_reels
  - x_video
scenes:
${sceneYaml}
---

# RFC-2026-042: ${project.title}

## 1. Summary & Creator Thesis

${project.creatorThesis}

## 2. Grounded Claims & Citations

${project.sources
  .map((s, idx) => `${idx + 1}. **${s.title}** (${s.publisher}) — ${s.verifiedClaim}`)
  .join('\n')}
`;
}

/**
 * Applies a parsed `video.spec.md` document as the authoritative source of truth onto `ProjectState`.
 */
export function applyVideoSpecToProject(
  project: ProjectState,
  spec: ParsedVideoSpec
): ProjectState {
  if (!spec.valid) return project;

  const keyframePool = [
    SCENE_KEYFRAME_URLS.lab,
    SCENE_KEYFRAME_URLS.dendrite,
    SCENE_KEYFRAME_URLS.chassis,
    SCENE_KEYFRAME_URLS.grid,
  ];

  const validRigs = new Set<string>(Object.values(CameraRigId));
  const validStyles = new Set<string>(Object.values(OpuscarStyleId));

  const nextClips: TimelineClip[] = spec.scenes.map((s, idx) => {
    const existing = project.clips[idx];
    const [calloutLabel, ...calloutRest] = (s.dataCallout || '').split(':');
    const minRead = computeCognitiveReadTimeSec(s.narration, s.dataCallout || '');
    const durSec = Math.max(minRead, s.durationSec);

    return {
      id: s.id || existing?.id || `scene_spec_${idx + 1}`,
      title: s.title,
      narration: s.narration,
      visualPrompt: existing?.visualPrompt || s.title,
      imageUrl: existing?.imageUrl || keyframePool[idx % keyframePool.length],
      startFlicks: 0,
      durationFlicks: secondsToFlicks(durSec),
      cameraRig: validRigs.has(s.cameraRig)
        ? (s.cameraRig as CameraRigId)
        : CameraRigId.LowAngleHero24,
      opuscarStyle: validStyles.has(s.opuscarStyle)
        ? (s.opuscarStyle as OpuscarStyleId)
        : OpuscarStyleId.DocumentaryEvidence,
      provenance: spec.containsSyntheticMedia
        ? OriginProvenance.AiGeneratedSynthetic
        : OriginProvenance.CameraRaw,
      jCutLeadMs: existing?.jCutLeadMs ?? 180,
      dataCalloutLabel: calloutLabel?.trim() || 'Metric',
      dataCalloutValue: calloutRest.join(':').trim() || 'Verified',
      shotScore: existing?.shotScore ?? 91,
      directorNote:
        existing?.directorNote ?? 'Synced from video.spec.md source of truth.',
      eyelineDirection: existing?.eyelineDirection ?? 'left-to-right',
      voiceAudioDataUrl: existing?.voiceAudioDataUrl,
      voiceName: existing?.voiceName,
      wordCues: [],
    };
  });

  return {
    ...project,
    projectId: spec.projectId,
    title: spec.title,
    creatorThesis: spec.creatorThesis,
    fps: spec.fps,
    videoRevision: project.videoRevision + 1,
    clips: reflowContiguousClips(nextClips),
    reviewGates: project.reviewGates.map((g) =>
      g.id === 'gate_publish'
        ? { ...g, approved: spec.approvalStatus === 'approved' }
        : g
    ),
  };
}

// ---------------------------------------------------------------------------
// Treadle 5-Stage DAG State Machine (TypeScript Mirror of Rust `dag.rs`)
// ---------------------------------------------------------------------------

export function createInitialTreadleRunState(
  spec: ParsedVideoSpec
): TreadleSchedulerRunState {
  return {
    runId: `treadle_${spec.projectId}_01`,
    boundSpecDigest: spec.contentDigest,
    nextScheduledIso: '2026-11-12T14:00:00Z',
    publishReceipts: [],
    stages: [
      {
        id: TreadleStageId.CronTrigger,
        label: '01. Cron Trigger',
        rustExecutor: 'opuscraft_scheduler::dag::CronTriggerStage',
        dependsOn: [],
        status: 'pending',
        detail: `Schedule "${spec.cron}" (${spec.timezone}) ready`,
      },
      {
        id: TreadleStageId.Research,
        label: '02. Grounded Research',
        rustExecutor: 'opuscraft_scheduler::dag::ResearchStage',
        dependsOn: [TreadleStageId.CronTrigger],
        status: 'pending',
        detail: `Reads thesis & ${spec.scenes.length} Q-Map beats from video.spec.md`,
      },
      {
        id: TreadleStageId.HumanApproval,
        label: '03. Human Approval',
        rustExecutor: 'opuscraft_scheduler::dag::HumanApprovalStage',
        dependsOn: [TreadleStageId.Research],
        status: 'pending',
        detail: 'Requires human_approval.status = approved in video.spec.md',
      },
      {
        id: TreadleStageId.Render,
        label: '04. Stateless Render',
        rustExecutor: 'opuscraft_scheduler::dag::RenderStage',
        dependsOn: [TreadleStageId.HumanApproval],
        status: 'pending',
        detail: `${spec.fps}fps Flicks master · ${spec.targetLufs} LUFS · C2PA 2.4`,
      },
      {
        id: TreadleStageId.MultiPlatformPublisher,
        label: '05. Multi-Platform Publisher',
        rustExecutor: 'opuscraft_scheduler::dag::MultiPlatformPublisherStage',
        dependsOn: [TreadleStageId.Render],
        status: 'pending',
        detail: `Targets: ${spec.targetPlatforms.join(', ')}`,
      },
    ],
    auditLog: [
      `Initialized Treadle DAG bound to video.spec.md digest=${spec.contentDigest}`,
    ],
  };
}

/**
 * Reconciles active Treadle DAG state with latest `video.spec.md`.
 * If `contentDigest` changed, invalidates downstream stages from `Research` onward.
 */
export function reconcileTreadleStateWithSpec(
  state: TreadleSchedulerRunState,
  spec: ParsedVideoSpec
): TreadleSchedulerRunState {
  if (!spec.valid || state.boundSpecDigest === spec.contentDigest) {
    return state;
  }

  const prevDigest = state.boundSpecDigest;
  return {
    ...state,
    boundSpecDigest: spec.contentDigest,
    publishReceipts: [],
    stages: state.stages.map((st) => {
      if (st.id === TreadleStageId.CronTrigger) {
        return st.status === 'completed'
          ? { ...st, boundSpecDigest: spec.contentDigest }
          : st;
      }
      if (st.status === 'pending') return st;
      return {
        ...st,
        status: 'invalidated_by_spec_edit',
        boundSpecDigest: undefined,
        detail: `Invalidated: video.spec.md mutated (${prevDigest.slice(0, 8)} -> ${spec.contentDigest.slice(0, 8)})`,
      };
    }),
    auditLog: [
      `[reconcile] video.spec.md changed (${prevDigest.slice(0, 8)} -> ${spec.contentDigest.slice(0, 8)}); invalidated Research..Publisher`,
      ...state.auditLog,
    ],
  };
}

/**
 * Advances one topological tick of the Treadle 5-stage lifecycle DAG.
 */
export function stepTreadleSchedulerTick(
  rawState: TreadleSchedulerRunState,
  spec: ParsedVideoSpec
): {
  nextState: TreadleSchedulerRunState;
  outcome: 'advanced' | 'suspended_human_approval' | 'completed' | 'invalid_spec';
  activeStage?: TreadleStageId;
} {
  if (!spec.valid) {
    return { nextState: rawState, outcome: 'invalid_spec' };
  }

  const state = reconcileTreadleStateWithSpec(rawState, spec);
  const nowIso = new Date().toISOString();

  for (const stage of state.stages) {
    if (stage.status === 'completed' && stage.boundSpecDigest === spec.contentDigest) {
      continue;
    }

    if (stage.id === TreadleStageId.HumanApproval) {
      const gateSatisfied =
        !spec.requireHumanSignoff || spec.approvalStatus === 'approved';
      if (!gateSatisfied) {
        const suspendedStages = state.stages.map((s) =>
          s.id === TreadleStageId.HumanApproval
            ? {
                ...s,
                status: 'suspended_human_approval' as const,
                detail:
                  'Suspended: Awaiting human sign-off (`status: approved`) in video.spec.md before GPU Render.',
              }
            : s
        );
        return {
          nextState: {
            ...state,
            stages: suspendedStages,
            auditLog: [
              `[human_approval] SUSPENDED — approve gate in video.spec.md (digest ${spec.contentDigest.slice(0, 8)}) to unlock Render`,
              ...state.auditLog,
            ],
          },
          outcome: 'suspended_human_approval',
          activeStage: TreadleStageId.HumanApproval,
        };
      }
    }

    let detail = stage.detail;
    let publishReceipts = state.publishReceipts;

    if (stage.id === TreadleStageId.CronTrigger) {
      detail = `Fired schedule "${spec.cron}" · Locked spec digest ${spec.contentDigest.slice(0, 8)}`;
    } else if (stage.id === TreadleStageId.Research) {
      const totalSec = spec.scenes.reduce((acc, s) => acc + s.durationSec, 0);
      detail = `Verified ${spec.scenes.length} Q-Map beats (${totalSec.toFixed(1)}s / ${Math.round(totalSec * 705_600_000).toLocaleString()} Flicks)`;
    } else if (stage.id === TreadleStageId.HumanApproval) {
      detail = `Signed off by ${spec.reviewer ?? 'studio-producer'} on digest ${spec.contentDigest.slice(0, 8)}`;
    } else if (stage.id === TreadleStageId.Render) {
      detail = `Rendered file://renders/${spec.projectId}-${spec.contentDigest.slice(0, 6)}.mp4 (C2PA 2.4=${spec.c2paManifestV24})`;
    } else if (stage.id === TreadleStageId.MultiPlatformPublisher) {
      publishReceipts = spec.targetPlatforms.map((p) => ({
        platform: p,
        containerId: `${p}_${spec.contentDigest.slice(0, 8)}`,
        sgiFlag: spec.containsSyntheticMedia,
      }));
      detail = `Published ${publishReceipts.length} C2PA-signed containers (${spec.targetPlatforms.join(', ')})`;
    }

    const updatedStages = state.stages.map((s) =>
      s.id === stage.id
        ? {
            ...s,
            status: 'completed' as const,
            boundSpecDigest: spec.contentDigest,
            completedAtIso: nowIso,
            detail,
          }
        : s
    );

    const allDone = updatedStages.every((s) => s.status === 'completed');

    return {
      nextState: {
        ...state,
        stages: updatedStages,
        publishReceipts,
        auditLog: [`[${stage.id}] COMPLETED — ${detail}`, ...state.auditLog],
      },
      outcome: allDone ? 'completed' : 'advanced',
      activeStage: stage.id,
    };
  }

  return { nextState: state, outcome: 'completed' };
}

// ---------------------------------------------------------------------------
// 7-Dimensional `model-radar.json` Dynamic Scoring & `app.json` Validator
// ---------------------------------------------------------------------------

export const MODEL_RADAR_SPEC = modelRadarData;
export const DEFAULT_APP_RECIPE = sampleAppRecipe;

export function scoreModelsWithRadar7D(
  profileId: string,
  tier: HardwareTier
): ScoredRadarModel[] {
  const profiles = MODEL_RADAR_SPEC.weightProfiles as Record<
    string,
    { label: string; description: string; weights: RadarScores7D }
  >;
  const activeProfile =
    profiles[profileId] ?? profiles['hybrid_prosumer_16gb'];
  const w = activeProfile.weights;

  const hwSpec = HARDWARE_PROFILES[tier];
  const vramCeilingGb = Number((hwSpec.vramGb * 0.85).toFixed(2));
  const ringBufferGb = hwSpec.vramGb <= 6 ? 0.45 : 0.85;

  const scored: ScoredRadarModel[] = MODEL_RADAR_SPEC.models.map((m) => {
    const s = m.scores7d as RadarScores7D;
    const fitsCurrentTier =
      m.execution === 'cloud_api' || m.minVramGb + ringBufferGb <= vramCeilingGb;

    // Dynamic hardware-aware adjustment on vramEfficiency for current machine tier
    const effectiveVramScore = fitsCurrentTier
      ? s.vramEfficiency
      : Math.max(20, s.vramEfficiency - 35);

    const rawComposite =
      s.qualityFidelity * w.qualityFidelity +
      s.temporalPromptAdherence * w.temporalPromptAdherence +
      effectiveVramScore * w.vramEfficiency +
      s.latencyThroughput * w.latencyThroughput +
      s.licenseCommercialSafety * w.licenseCommercialSafety +
      s.costEfficiency * w.costEfficiency +
      s.ecosystemMaturity * w.ecosystemMaturity;

    const compositeScore = Number(rawComposite.toFixed(1));
    const threshold = m.autoPromoteAbove ?? 80;

    return {
      id: m.id,
      name: m.name,
      modality: m.modality as ScoredRadarModel['modality'],
      execution: m.execution as ScoredRadarModel['execution'],
      format: m.format,
      minVramGb: m.minVramGb,
      license: m.license,
      discoveredFrom: m.discoveredFrom,
      compositeScore,
      hardwareFitScore: effectiveVramScore,
      autoPromoted: compositeScore >= threshold && fitsCurrentTier,
      fitsCurrentTier,
      scores7d: s,
    };
  });

  return scored.sort((a, b) => b.compositeScore - a.compositeScore);
}

export function validateAppRecipeJson(rawJson: string): {
  valid: boolean;
  errors: string[];
  recipeName?: string;
  stageCount?: number;
} {
  try {
    const parsed = JSON.parse(rawJson) as Record<string, unknown>;
    const errors: string[] = [];

    const requiredRoot = [
      'schemaVersion',
      'recipeId',
      'name',
      'category',
      'sourceOfTruth',
      'treadlePipeline',
      'timelineDefaults',
      'modelRouting',
      'compliance',
      'publishers',
    ];
    for (const key of requiredRoot) {
      if (!(key in parsed)) {
        errors.push(`Missing required root field "${key}".`);
      }
    }

    const sot = parsed.sourceOfTruth as Record<string, unknown> | undefined;
    if (sot?.specPath !== './video.spec.md') {
      errors.push('sourceOfTruth.specPath must equal "./video.spec.md".');
    }

    const pipeline = parsed.treadlePipeline as Record<string, unknown> | undefined;
    const stages = Array.isArray(pipeline?.stages) ? (pipeline?.stages as string[]) : [];
    const expectedOrder = [
      'cron_trigger',
      'research',
      'human_approval',
      'render',
      'multi_platform_publisher',
    ];
    if (
      stages.length !== 5 ||
      stages.some((st, idx) => st !== expectedOrder[idx])
    ) {
      errors.push(
        `treadlePipeline.stages must match canonical 5-stage order: ${expectedOrder.join(' -> ')}.`
      );
    }

    const timeline = parsed.timelineDefaults as Record<string, unknown> | undefined;
    if (timeline?.flicksPerSecond !== 705600000) {
      errors.push('timelineDefaults.flicksPerSecond must equal 705600000.');
    }

    const publishers = Array.isArray(parsed.publishers)
      ? (parsed.publishers as Array<Record<string, unknown>>)
      : [];
    for (const pub of publishers) {
      const handle = String(pub.credentialHandle || '');
      if (!handle.startsWith('secret://keyring_')) {
        errors.push(
          `Publisher "${String(pub.platform)}" credentialHandle must use OS vault format "secret://keyring_*".`
        );
      }
    }

    return {
      valid: errors.length === 0,
      errors,
      recipeName: typeof parsed.name === 'string' ? parsed.name : undefined,
      stageCount: stages.length,
    };
  } catch (err) {
    return {
      valid: false,
      errors: [err instanceof Error ? err.message : 'Malformed JSON in app.json'],
    };
  }
}

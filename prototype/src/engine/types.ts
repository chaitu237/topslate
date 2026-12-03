export enum WorkspaceTab {
  Story = 'story',
  Editor = 'editor',
  Director = 'director',
  AiLab = 'ai_lab',
  Models = 'models',
  Automate = 'automate',
}

export enum AspectRatio {
  Landscape = '16:9',
  Vertical = '9:16',
}

export enum OpuscarStyleId {
  DocumentaryEvidence = 'documentary_evidence',
  EditorialKinetic = 'editorial_kinetic',
  BlueprintTechnical = 'blueprint_technical',
  ArchivalDither = 'archival_dither',
  DataMotion = 'data_motion',
  MinimalArchitectural = 'minimal_architectural',
}

export enum CameraRigId {
  LowAngleHero24 = 'low_angle_24mm',
  OverTheShoulder50 = 'ots_50mm',
  IntimateCloseUp85 = 'closeup_85mm',
  SlowPushIn35 = 'push_in_35mm',
  BirdsEye18 = 'birds_eye_18mm',
  DutchTension28 = 'dutch_28mm',
}

export enum CaptionStyleId {
  EditorialClean = 'editorial_clean',
  KineticHighlight = 'kinetic_highlight',
  DocumentaryLowerThird = 'doc_lower_third',
  SubtitleMinimal = 'subtitle_minimal',
}

export enum OriginProvenance {
  CameraRaw = 'camera_raw',
  AiCleanupExempt = 'ai_cleanup_exempt',
  AiGeneratedSynthetic = 'ai_generated_synthetic',
}

export enum MotionSkillId {
  None = 'none',
  SwissKineticGrid = 'swiss_kinetic_grid',
  SpringLowerThird = 'spring_lower_third',
  AnimatedBarChart = 'animated_bar_chart',
  VoxHighlighter = 'vox_highlighter',
  RetentionProgressHud = 'retention_progress_hud',
}

export enum ColorLutId {
  Rec709Clean = 'rec709_clean',
  Kodak2383 = 'kodak_2383',
  TungstenTeal = 'tungsten_teal',
  ArchivalBleach = 'archival_bleach',
  HighContrastShorts = 'high_contrast_shorts',
}

export enum TransitionSfxId {
  None = 'none',
  CinemaWhoosh = 'cinema_whoosh',
  SubDrop = 'sub_drop',
  AnalogTick = 'analog_tick',
  WarmRiser = 'warm_riser',
}

export enum HardwareTier {
  Tier0UltraLight = 'tier_0',
  Tier1EntryGpu = 'tier_1',
  Tier2Prosumer = 'tier_2',
  Tier3CreatorRig = 'tier_3',
  Tier4Workstation = 'tier_4',
}

export interface WordCue {
  word: string;
  startOffsetSec: number;
  endOffsetSec: number;
}

export interface TimelineClip {
  id: string;
  title: string;
  narration: string;
  visualPrompt: string;
  imageUrl: string;
  startFlicks: number;
  durationFlicks: number;
  cameraRig: CameraRigId;
  opuscarStyle: OpuscarStyleId;
  provenance: OriginProvenance;
  jCutLeadMs: number;
  dataCalloutLabel?: string;
  dataCalloutValue?: string;
  shotScore: number;
  directorNote: string;
  eyelineDirection: 'left-to-right' | 'right-to-left' | 'neutral';
  voiceAudioDataUrl?: string;
  voiceName?: string;
  generatedVideoUrl?: string;
  motionSkill?: MotionSkillId;
  springStiffness?: number;
  springDamping?: number;
  colorLut?: ColorLutId;
  exposureEv?: number;
  contrastPct?: number;
  saturationPct?: number;
  speedRate?: number;
  transitionSfx?: TransitionSfxId;
  wordCues: WordCue[];
}

export interface SequenceMarker {
  id: string;
  label: string;
  timeFlicks: number;
  category: 'chapter' | 'hook' | 'sfx' | 'cta';
}

export interface MonetizationKit {
  leadMagnetTitle: string;
  leadMagnetOutline: string[];
  affiliateDescBlock: string;
  partnerPitchSubject: string;
  partnerPitchBody: string;
  xOrganicThreadHook: string;
  yppComplianceScore: number;
}

export interface ResearchSource {
  id: string;
  title: string;
  url: string;
  publisher: string;
  verifiedClaim: string;
}

export interface ReviewGateState {
  id: 'gate_research' | 'gate_direction' | 'gate_timeline' | 'gate_publish';
  title: string;
  stageLabel: string;
  requiredBeforePublish: boolean;
  approved: boolean;
  estimatedStageCostUsd: number;
}

export interface PlatformDrafts {
  youtube: {
    title: string;
    description: string;
    tags: string;
    visibility: 'public' | 'unlisted' | 'scheduled';
    scheduledIso: string;
    publishedStatus: 'draft' | 'queued' | 'published';
  };
  instagram: {
    caption: string;
    coverFrameSec: number;
    shareToFeed: boolean;
    publishedStatus: 'draft' | 'queued' | 'published';
  };
  x: {
    postText: string;
    firstReplyCta: string;
    publishedStatus: 'draft' | 'queued' | 'published';
  };
}

export interface AudioMixSettings {
  voiceGainDb: number;
  bgmGainDb: number;
  autoDuckDb: number;
  targetLufs: -14 | -16 | -23;
  bgmEnabled: boolean;
  selectedVoice: 'Kore' | 'Charon' | 'Fenrir' | 'Puck' | 'Zephyr';
  customScoreDataUrl?: string;
  customScoreTitle?: string;
}

export interface ProjectState {
  projectId: string;
  title: string;
  topicPrompt: string;
  creatorThesis: string;
  fps: 24 | 30 | 60;
  aspectRatio: AspectRatio;
  captionStyle: CaptionStyleId;
  captionYPercent: number;
  showSafeZones: boolean;
  videoRevision: number;
  clips: TimelineClip[];
  sources: ResearchSource[];
  reviewGates: ReviewGateState[];
  audioMix: AudioMixSettings;
  platforms: PlatformDrafts;
  markers?: SequenceMarker[];
  monetization?: MonetizationKit;
}

export interface ShotBenchDimension {
  dimension: string;
  score: number;
}

export interface CameraCandidateEvaluation {
  rigId: CameraRigId;
  label: string;
  focalLengthMm: number;
  overallScore: number;
  continuityOk: boolean;
  continuityWarning?: string;
  rationale: string;
  dimensions: ShotBenchDimension[];
}

export interface ModelCatalogItem {
  id: string;
  name: string;
  modality: 'video' | 'image' | 'stt' | 'tts' | 'music_sfx' | 'vfx_3d';
  execution: 'local_weights' | 'cloud_api';
  minVramGb: number;
  diskSizeGb: number;
  license: 'Apache-2.0' | 'MIT' | 'Commercial-Cap-10M' | 'Cloud-API';
  commercialSafe: boolean;
  runtimeBackend: string;
  installed: boolean;
  summary: string;
}

export interface TranspiledDagNode {
  id: string;
  originalType: string;
  nativeRustExecutor: string;
  label: string;
  scrubbedSecrets: string[];
  dependsOn: string[];
  estimatedLatencyMs: number;
}

export interface ClonedWorkflowResult {
  workflowName: string;
  sourcePlatform: 'n8n' | 'zapier';
  valid: boolean;
  error?: string;
  scrubbedCount: number;
  hasCycle: boolean;
  nodes: TranspiledDagNode[];
}

export interface McpCommandResult {
  ok: boolean;
  toolName: string;
  previousRevision: number;
  newRevision: number;
  conflictError?: string;
  summary: string;
  payload: Record<string, unknown>;
}

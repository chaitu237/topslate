import { HardwareTier, ModelCatalogItem } from './types';

export interface HardwareProfileSpec {
  tier: HardwareTier;
  label: string;
  vramGb: number;
  systemRamGb: number;
  unifiedMemory: boolean;
  gpuBackend: string;
  routingSummary: string;
}

export const HARDWARE_PROFILES: Record<HardwareTier, HardwareProfileSpec> = {
  [HardwareTier.Tier0UltraLight]: {
    tier: HardwareTier.Tier0UltraLight,
    label: 'Tier 0 · CPU / Integrated (<6 GB VRAM)',
    vramGb: 4,
    systemRamGb: 8,
    unifiedMemory: false,
    gpuBackend: 'Vulkan / DX12 Integrated',
    routingSummary: 'Local CPU Kokoro TTS & Moonshine STT; auto-bursts Image & Video I2V to Cloud APIs.',
  },
  [HardwareTier.Tier1EntryGpu]: {
    tier: HardwareTier.Tier1EntryGpu,
    label: 'Tier 1 · Entry GPU (8–12 GB VRAM / 16 GB Mac)',
    vramGb: 10,
    systemRamGb: 16,
    unifiedMemory: false,
    gpuBackend: 'Vulkan / CUDA / Metal (GGUF Q4)',
    routingSummary: 'Runs FLUX.2 [klein], Z-Image GGUF, Parakeet STT & ACE-Step locally; bursts long 1080p I2V to Cloud.',
  },
  [HardwareTier.Tier2Prosumer]: {
    tier: HardwareTier.Tier2Prosumer,
    label: 'Tier 2 · Prosumer (16 GB VRAM / 24 GB Mac)',
    vramGb: 16,
    systemRamGb: 32,
    unifiedMemory: true,
    gpuBackend: 'Metal Unified / Vulkan Compute',
    routingSummary: 'Runs Wan 2.2 TI2V-5B, LTX-2.5 GGUF, SeedVR2 tiled upscaling & 3DGS camera sim locally.',
  },
  [HardwareTier.Tier3CreatorRig]: {
    tier: HardwareTier.Tier3CreatorRig,
    label: 'Tier 3 · Creator Rig (24 GB VRAM RTX 4090)',
    vramGb: 24,
    systemRamGb: 64,
    unifiedMemory: false,
    gpuBackend: 'CUDA 12.8 / Vulkan Video Zero-Copy',
    routingSummary: 'Full offline studio: LTX-2.5 w/ native synced audio, Qwen-Image-2512, Wan 2.2 & SAM 2.1.',
  },
  [HardwareTier.Tier4Workstation]: {
    tier: HardwareTier.Tier4Workstation,
    label: 'Tier 4 · Studio Workstation (48–80 GB VRAM)',
    vramGb: 64,
    systemRamGb: 128,
    unifiedMemory: true,
    gpuBackend: 'Multi-GPU Vulkan / Metal Ultra',
    routingSummary: 'Zero-eviction BF16 multi-model residency, local WorldMirror 2.0 3DGS & LAN render daemon.',
  },
};

export const INITIAL_MODEL_CATALOG: ModelCatalogItem[] = [
  {
    id: 'ltx_2_5_gguf',
    name: 'LTX-2.5 22B DiT (Synced Audio+Video)',
    modality: 'video',
    execution: 'local_weights',
    minVramGb: 14,
    diskSizeGb: 15.2,
    license: 'Commercial-Cap-10M',
    commercialSafe: true,
    runtimeBackend: 'stable-diffusion.cpp / GGML',
    installed: true,
    summary: 'Single-pass Image-to-Video + synchronized environmental audio & first/last frame lock.',
  },
  {
    id: 'wan_2_2_ti2v_5b',
    name: 'Wan 2.2 TI2V-5B (GGUF Q5)',
    modality: 'video',
    execution: 'local_weights',
    minVramGb: 12,
    diskSizeGb: 8.4,
    license: 'Apache-2.0',
    commercialSafe: true,
    runtimeBackend: 'stable-diffusion.cpp / Vulkan',
    installed: true,
    summary: 'Commercial-free cinematic Image-to-Video motion with CameraCtrl trajectory conditioning.',
  },
  {
    id: 'z_image_turbo_6b',
    name: 'Z-Image-Turbo 6B',
    modality: 'image',
    execution: 'local_weights',
    minVramGb: 8,
    diskSizeGb: 6.1,
    license: 'Apache-2.0',
    commercialSafe: true,
    runtimeBackend: 'stable-diffusion.cpp / Metal & Vulkan',
    installed: true,
    summary: 'Fast keyframe & storyboard generation with crisp embedded typography.',
  },
  {
    id: 'qwen_image_2512',
    name: 'Qwen-Image-2512 (20B FP8)',
    modality: 'image',
    execution: 'local_weights',
    minVramGb: 20,
    diskSizeGb: 19.8,
    license: 'Apache-2.0',
    commercialSafe: true,
    runtimeBackend: 'GGML Shared-Memory Worker',
    installed: false,
    summary: 'High-precision architectural composition and multilingual graphic layout synthesis.',
  },
  {
    id: 'flux_2_klein_4b',
    name: 'FLUX.2 [klein] 4B INT8',
    modality: 'image',
    execution: 'local_weights',
    minVramGb: 8,
    diskSizeGb: 4.8,
    license: 'Apache-2.0',
    commercialSafe: true,
    runtimeBackend: 'stable-diffusion.cpp',
    installed: true,
    summary: 'Sub-second still keyframe pre-visualization for 8–12 GB laptops.',
  },
  {
    id: 'parakeet_tdt_v3',
    name: 'NVIDIA Parakeet TDT v3',
    modality: 'stt',
    execution: 'local_weights',
    minVramGb: 2,
    diskSizeGb: 1.2,
    license: 'Apache-2.0',
    commercialSafe: true,
    runtimeBackend: 'ONNX Runtime (ort)',
    installed: true,
    summary: 'Millisecond word-timestamp speech alignment without 30-second Whisper padding.',
  },
  {
    id: 'kokoro_82m_tts',
    name: 'Kokoro-82M Multi-Voice TTS',
    modality: 'tts',
    execution: 'local_weights',
    minVramGb: 0,
    diskSizeGb: 0.33,
    license: 'Apache-2.0',
    commercialSafe: true,
    runtimeBackend: 'ONNX CPU / CoreML',
    installed: true,
    summary: 'Zero-VRAM CPU-capable local narration engine (327 MB safetensors/ONNX).',
  },
  {
    id: 'bharatgen_sooktam2',
    name: 'BharatGen Sooktam2 & Shrutam2 (22 Indic Languages)',
    modality: 'tts',
    execution: 'local_weights',
    minVramGb: 4,
    diskSizeGb: 2.1,
    license: 'Apache-2.0',
    commercialSafe: true,
    runtimeBackend: 'ONNX Runtime (ort)',
    installed: false,
    summary: 'Multilingual regional dubbing & speech recognition across Hindi, Tamil, Telugu, Bengali & Marathi.',
  },
  {
    id: 'ace_step_1_5',
    name: 'ACE-Step 1.5 Instrumental BGM',
    modality: 'music_sfx',
    execution: 'local_weights',
    minVramGb: 4,
    diskSizeGb: 3.4,
    license: 'Apache-2.0',
    commercialSafe: true,
    runtimeBackend: 'ONNX / Torch-Free Worker',
    installed: true,
    summary: 'Synthesizes royalty-free documentary underscore tracks in <10s under 4 GB VRAM.',
  },
  {
    id: 'seedvr2_upscaler',
    name: 'SeedVR2 Single-Step 4K Restorer',
    modality: 'vfx_3d',
    execution: 'local_weights',
    minVramGb: 16,
    diskSizeGb: 7.2,
    license: 'Apache-2.0',
    commercialSafe: true,
    runtimeBackend: 'uv Managed VFX Pack',
    installed: false,
    summary: 'Temporal flicker-free 1-step diffusion upscaling with tiled VAE BlockSwap.',
  },
  {
    id: 'cloud_gemini_suite',
    name: 'Google Gemini 3.8 Flash + TTS + Search Grounding',
    modality: 'tts',
    execution: 'cloud_api',
    minVramGb: 0,
    diskSizeGb: 0,
    license: 'Cloud-API',
    commercialSafe: true,
    runtimeBackend: 'Server-Side @google/genai',
    installed: true,
    summary: 'Active server-side engine for live web research, ShotBench critique, WAV TTS & transcription.',
  },
  {
    id: 'gemini_nano_banana_2_1',
    name: 'Gemini Nano Banana 2.1 (1K/2K/4K Image Create & Edit)',
    modality: 'image',
    execution: 'cloud_api',
    minVramGb: 0,
    diskSizeGb: 0,
    license: 'Cloud-API',
    commercialSafe: true,
    runtimeBackend: 'Server-Side @google/genai',
    installed: true,
    summary: 'High-resolution 1K/2K/4K storyboard keyframe synthesis and prompt-guided image editing.',
  },
  {
    id: 'gemini_omni_1_2_flash',
    name: 'Gemini Omni 1.2 Flash (Interactions T2V & Photo I2V)',
    modality: 'video',
    execution: 'cloud_api',
    minVramGb: 0,
    diskSizeGb: 0,
    license: 'Cloud-API',
    commercialSafe: true,
    runtimeBackend: 'Interactions API (ai.interactions.create)',
    installed: true,
    summary: 'Generates 16:9 and 9:16 cinema video clips from text prompts or animates uploaded photos.',
  },
  {
    id: 'lyria_3_pro_preview',
    name: 'Lyria 3 Clip & Pro (30s Cue + Full Score)',
    modality: 'music_sfx',
    execution: 'cloud_api',
    minVramGb: 0,
    diskSizeGb: 0,
    license: 'Cloud-API',
    commercialSafe: true,
    runtimeBackend: 'Server-Side @google/genai Stream',
    installed: true,
    summary: 'Composes MP3 orchestral cues (30s Clip) or full-length documentary soundtracks (Pro).',
  },
  {
    id: 'gemini_3_5_transcribe',
    name: 'Gemini 3.5 Transcribe (Live Mic & File Word Alignment)',
    modality: 'stt',
    execution: 'cloud_api',
    minVramGb: 0,
    diskSizeGb: 0,
    license: 'Cloud-API',
    commercialSafe: true,
    runtimeBackend: 'Server-Side @google/genai',
    installed: true,
    summary: 'Transcribes live microphone takes and uploaded audio files directly into timeline word cues.',
  },
  {
    id: 'cloud_multi_router',
    name: 'Multi-Cloud Router (Claude · OpenAI · Grok · Veo · Kling)',
    modality: 'video',
    execution: 'cloud_api',
    minVramGb: 0,
    diskSizeGb: 0,
    license: 'Cloud-API',
    commercialSafe: true,
    runtimeBackend: 'rig-core / fal.ai Gateway',
    installed: true,
    summary: 'Automatic cloud burst fallback when local VRAM ceiling is exceeded or Tier 0/1 is active.',
  },
];

export interface MemoryGovernorBudget {
  physicalVramGb: number;
  governorCeilingGb: number;
  compositorRingBufferGb: number;
  naiveSumVramGb: number;
  sequentialPeakVramGb: number;
  savedVramGb: number;
  fitsLocallyWithoutOom: boolean;
  cloudFallbackTriggered: boolean;
}

/**
 * Computes MemoryGovernor sequential VRAM lease ceiling (85% of physical GPU VRAM).
 * Rather than keeping STT + Image + 3DGS + Video Diffusion co-resident (naive sum),
 * sequential eviction caps peak VRAM at compositorRingBuffer + max(installedCompatibleStage).
 */
export function computeMemoryGovernorBudget(
  tier: HardwareTier,
  catalog: ModelCatalogItem[]
): MemoryGovernorBudget {
  const spec = HARDWARE_PROFILES[tier];
  const governorCeilingGb = Number((spec.vramGb * 0.85).toFixed(2));
  const compositorRingBufferGb = spec.vramGb <= 6 ? 0.45 : 0.85;

  const installedLocal = catalog.filter(
    (m) => m.execution === 'local_weights' && m.installed
  );

  const naiveSumVramGb = Number(
    (
      compositorRingBufferGb +
      installedLocal.reduce((acc, m) => acc + m.minVramGb, 0)
    ).toFixed(2)
  );

  // Under 48 GB VRAM, MemoryGovernor time-slices heavy stages so only 1 model holds the lease
  const compatibleLocal = installedLocal.filter(
    (m) => m.minVramGb + compositorRingBufferGb <= governorCeilingGb
  );
  const largestCompatibleStage = compatibleLocal.reduce(
    (max, m) => Math.max(max, m.minVramGb),
    0
  );

  const sequentialPeakVramGb = Number(
    (compositorRingBufferGb + largestCompatibleStage).toFixed(2)
  );

  const cloudFallbackTriggered = installedLocal.some(
    (m) => m.minVramGb + compositorRingBufferGb > governorCeilingGb
  );

  return {
    physicalVramGb: spec.vramGb,
    governorCeilingGb,
    compositorRingBufferGb,
    naiveSumVramGb,
    sequentialPeakVramGb,
    savedVramGb: Number(Math.max(0, naiveSumVramGb - sequentialPeakVramGb).toFixed(2)),
    fitsLocallyWithoutOom: sequentialPeakVramGb <= governorCeilingGb,
    cloudFallbackTriggered,
  };
}

export function estimateFinOpsReceipt(
  clipCount: number,
  totalDurationSec: number,
  tier: HardwareTier
): {
  estimatedCloudUsd: number;
  estimatedLocalSeconds: number;
  routingMode: 'Hybrid Cloud-Burst' | '100% Local Zero-Credit';
} {
  const isFullLocal = tier === HardwareTier.Tier3CreatorRig || tier === HardwareTier.Tier4Workstation;
  if (isFullLocal) {
    return {
      estimatedCloudUsd: 0.01, // Grounded web search tokens only
      estimatedLocalSeconds: Math.round(clipCount * 14 + totalDurationSec * 0.4),
      routingMode: '100% Local Zero-Credit',
    };
  }

  const perSecondCloudVideo = tier === HardwareTier.Tier2Prosumer ? 0.015 : 0.045;
  const estimatedCloudUsd = Number((0.02 + totalDurationSec * perSecondCloudVideo).toFixed(2));
  return {
    estimatedCloudUsd,
    estimatedLocalSeconds: Math.round(clipCount * 4 + totalDurationSec * 0.2),
    routingMode: 'Hybrid Cloud-Burst',
  };
}

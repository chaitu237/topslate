import {
  flicksToFrames,
  flicksToSeconds,
  formatSmpteTimecode,
} from './flicks';
import { getTotalDurationFlicks } from './timelineStore';
import {
  AspectRatio,
  ColorLutId,
  MotionSkillId,
  ProjectState,
  TransitionSfxId,
} from './types';

export interface SpringPhysicsConfig {
  mass?: number;
  stiffness?: number;
  damping?: number;
}

/**
 * Closed-form analytical damped harmonic oscillator matching Remotion's `spring()` behavior.
 * Pure stateless function `s = f(frame, fps)` — zero frame-to-frame state drift.
 */
export function evaluateSpringPhysics(
  frame: number,
  fps: number,
  config: SpringPhysicsConfig = {}
): number {
  if (frame <= 0 || fps <= 0) return 0;
  const t = frame / fps;
  const mass = Math.max(0.1, config.mass ?? 1);
  const stiffness = Math.max(1, config.stiffness ?? 140);
  const damping = Math.max(1, config.damping ?? 16);

  const omega0 = Math.sqrt(stiffness / mass);
  const zeta = damping / (2 * Math.sqrt(stiffness * mass));

  if (zeta < 1) {
    // Underdamped (organic Remotion spring bounce)
    const omegaD = omega0 * Math.sqrt(1 - zeta * zeta);
    const envelope = Math.exp(-zeta * omega0 * t);
    const val =
      1 -
      envelope *
        (Math.cos(omegaD * t) + ((zeta * omega0) / omegaD) * Math.sin(omegaD * t));
    return Math.max(0, Math.min(1.25, val));
  }

  if (Math.abs(zeta - 1) < 1e-4) {
    // Critically damped
    const val = 1 - (1 + omega0 * t) * Math.exp(-omega0 * t);
    return Math.max(0, Math.min(1, val));
  }

  // Overdamped
  const s = Math.sqrt(zeta * zeta - 1);
  const r1 = -omega0 * (zeta - s);
  const r2 = -omega0 * (zeta + s);
  const val = 1 - (r2 * Math.exp(r1 * t) - r1 * Math.exp(r2 * t)) / (r2 - r1);
  return Math.max(0, Math.min(1, val));
}

export interface MotionSkillSpec {
  id: MotionSkillId;
  label: string;
  craftEngine: 'EffectCraft' | 'Remotion TSX';
  summary: string;
  defaultStiffness: number;
  defaultDamping: number;
}

export const MOTION_SKILL_CATALOG: Record<MotionSkillId, MotionSkillSpec> = {
  [MotionSkillId.None]: {
    id: MotionSkillId.None,
    label: 'None (Clean Picture)',
    craftEngine: 'EffectCraft',
    summary: 'No extra programmatic motion-graphics overlay beyond base Opuscar style.',
    defaultStiffness: 140,
    defaultDamping: 18,
  },
  [MotionSkillId.SwissKineticGrid]: {
    id: MotionSkillId.SwissKineticGrid,
    label: 'Swiss 12-Col Kinetic Title',
    craftEngine: 'Remotion TSX',
    summary: '12-column Swiss typographic grid with clip-path spring title reveal.',
    defaultStiffness: 170,
    defaultDamping: 16,
  },
  [MotionSkillId.SpringLowerThird]: {
    id: MotionSkillId.SpringLowerThird,
    label: 'Broadcast Spring Lower-Third',
    craftEngine: 'Remotion TSX',
    summary: '4px amber signal bar + two-line chapter & source authority plate.',
    defaultStiffness: 150,
    defaultDamping: 15,
  },
  [MotionSkillId.AnimatedBarChart]: {
    id: MotionSkillId.AnimatedBarChart,
    label: 'Animated Quantitative Bar Chart',
    craftEngine: 'Remotion TSX',
    summary: 'Interpolated comparison bars + spring counter driven by scene metric.',
    defaultStiffness: 130,
    defaultDamping: 17,
  },
  [MotionSkillId.VoxHighlighter]: {
    id: MotionSkillId.VoxHighlighter,
    label: 'Documentary Paper Highlighter',
    craftEngine: 'EffectCraft',
    summary: 'Editorial evidence callout tape sweeping across verified thesis claims.',
    defaultStiffness: 160,
    defaultDamping: 19,
  },
  [MotionSkillId.RetentionProgressHud]: {
    id: MotionSkillId.RetentionProgressHud,
    label: 'VVSA 3s Hook & Pace Ring',
    craftEngine: 'EffectCraft',
    summary: 'Top-corner radial beat timer engineered to hold viewer attention through 0–3s.',
    defaultStiffness: 180,
    defaultDamping: 18,
  },
};

export interface ColorLutSpec {
  id: ColorLutId;
  label: string;
  contrastMultiplier: number;
  saturationMultiplier: number;
  brightnessMultiplier: number;
  shadowTintRgba: string;
  highlightTintRgba: string;
  summary: string;
}

export const COLOR_LUT_CATALOG: Record<ColorLutId, ColorLutSpec> = {
  [ColorLutId.Rec709Clean]: {
    id: ColorLutId.Rec709Clean,
    label: 'Linear Rec.709 Neutral',
    contrastMultiplier: 1.0,
    saturationMultiplier: 1.0,
    brightnessMultiplier: 1.0,
    shadowTintRgba: 'rgba(0,0,0,0)',
    highlightTintRgba: 'rgba(0,0,0,0)',
    summary: 'Unaltered broadcast Rec.709 reference gamma.',
  },
  [ColorLutId.Kodak2383]: {
    id: ColorLutId.Kodak2383,
    label: 'Kodak 2383 Print Emulation',
    contrastMultiplier: 1.12,
    saturationMultiplier: 1.08,
    brightnessMultiplier: 0.99,
    shadowTintRgba: 'rgba(12, 28, 44, 0.14)',
    highlightTintRgba: 'rgba(251, 191, 36, 0.08)',
    summary: 'Dense theatrical print toe with warm tungsten highlights.',
  },
  [ColorLutId.TungstenTeal]: {
    id: ColorLutId.TungstenTeal,
    label: 'Documentary Teal & Amber',
    contrastMultiplier: 1.1,
    saturationMultiplier: 1.12,
    brightnessMultiplier: 1.01,
    shadowTintRgba: 'rgba(8, 47, 73, 0.16)',
    highlightTintRgba: 'rgba(245, 158, 11, 0.09)',
    summary: 'Cool cyan clean-room shadows paired with warm skin/metal separation.',
  },
  [ColorLutId.ArchivalBleach]: {
    id: ColorLutId.ArchivalBleach,
    label: 'Silver Retention Bleach Bypass',
    contrastMultiplier: 1.22,
    saturationMultiplier: 0.62,
    brightnessMultiplier: 0.97,
    shadowTintRgba: 'rgba(15, 23, 42, 0.18)',
    highlightTintRgba: 'rgba(226, 232, 240, 0.06)',
    summary: 'Desaturated high-microcontrast investigative documentary grade.',
  },
  [ColorLutId.HighContrastShorts]: {
    id: ColorLutId.HighContrastShorts,
    label: 'Vivid OLED Shorts Pop',
    contrastMultiplier: 1.16,
    saturationMultiplier: 1.22,
    brightnessMultiplier: 1.04,
    shadowTintRgba: 'rgba(9, 13, 22, 0.1)',
    highlightTintRgba: 'rgba(56, 189, 248, 0.06)',
    summary: 'Punchy mobile OLED luminance curve tuned for 9:16 feeds.',
  },
};

export const TRANSITION_SFX_CATALOG: Record<
  TransitionSfxId,
  { id: TransitionSfxId; label: string; freqStartHz: number; freqEndHz: number; durationMs: number }
> = {
  [TransitionSfxId.None]: {
    id: TransitionSfxId.None,
    label: 'None (Clean J-Cut)',
    freqStartHz: 0,
    freqEndHz: 0,
    durationMs: 0,
  },
  [TransitionSfxId.CinemaWhoosh]: {
    id: TransitionSfxId.CinemaWhoosh,
    label: 'Cinema Air Whoosh',
    freqStartHz: 420,
    freqEndHz: 95,
    durationMs: 260,
  },
  [TransitionSfxId.SubDrop]: {
    id: TransitionSfxId.SubDrop,
    label: '80Hz Impact Sub-Drop',
    freqStartHz: 110,
    freqEndHz: 38,
    durationMs: 380,
  },
  [TransitionSfxId.AnalogTick]: {
    id: TransitionSfxId.AnalogTick,
    label: 'Precision Mechanical Tick',
    freqStartHz: 1400,
    freqEndHz: 620,
    durationMs: 75,
  },
  [TransitionSfxId.WarmRiser]: {
    id: TransitionSfxId.WarmRiser,
    label: 'Tension Synth Riser',
    freqStartHz: 140,
    freqEndHz: 580,
    durationMs: 340,
  },
};

function escapeXml(str: string): string {
  return str
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&apos;');
}

/**
 * Exports Apple Final Cut Pro / Adobe Premiere Pro / DaVinci Resolve `FCPXML v1.10` (.fcpxml)
 * using exact frame-rational integer math (`frames/fps s`).
 */
export function exportPremiereFcpxml(project: ProjectState): string {
  const fps = project.fps;
  const width = project.aspectRatio === AspectRatio.Vertical ? 1080 : 1920;
  const height = project.aspectRatio === AspectRatio.Vertical ? 1920 : 1080;
  const totalFrames = flicksToFrames(getTotalDurationFlicks(project), fps);

  const resources = project.clips
    .map((clip, i) => {
      const durFrames = flicksToFrames(clip.durationFlicks, fps);
      return `    <asset id="r${i + 2}" name="${escapeXml(clip.title)}" src="${escapeXml(
        clip.imageUrl
      )}" start="0s" duration="${durFrames}/${fps}s" hasVideo="1" format="r1" />`;
    })
    .join('\n');

  const assetClips = project.clips
    .map((clip, i) => {
      const offsetFrames = flicksToFrames(clip.startFlicks, fps);
      const durFrames = flicksToFrames(clip.durationFlicks, fps);
      const lut = clip.colorLut ?? ColorLutId.Rec709Clean;
      const skill = clip.motionSkill ?? MotionSkillId.None;
      return `            <asset-clip ref="r${i + 2}" offset="${offsetFrames}/${fps}s" name="${escapeXml(
        clip.title
      )}" duration="${durFrames}/${fps}s" format="r1">
              <note>${escapeXml(
                `Camera: ${clip.cameraRig} | LUT: ${lut} | MotionSkill: ${skill} | Narration: ${clip.narration}`
              )}</note>
            </asset-clip>`;
    })
    .join('\n');

  return `<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE fcpxml>
<fcpxml version="1.10">
  <resources>
    <format id="r1" name="FFVideoFormat${height}p${fps}" frameDuration="1/${fps}s" width="${width}" height="${height}" colorSpace="1-1-1 (Rec. 709)" />
${resources}
  </resources>
  <library>
    <event name="OpusCraft Studio r${project.videoRevision}">
      <project name="${escapeXml(project.title)}">
        <sequence format="r1" duration="${totalFrames}/${fps}s" tcStart="0s" tcFormat="NDF" audioLayout="stereo" audioRate="48k">
          <spine>
${assetClips}
          </spine>
        </sequence>
      </project>
    </event>
  </library>
</fcpxml>
`;
}

/**
 * Exports industry-standard CMX 3600 Edit Decision List (.edl) for Premiere Pro, Avid Media Composer & Resolve.
 */
export function exportCmx3600Edl(project: ProjectState): string {
  const lines: string[] = [
    `TITLE: ${project.title.toUpperCase().slice(0, 60)}`,
    'FCM: NON-DROP FRAME',
    '',
  ];

  project.clips.forEach((clip, idx) => {
    const eventNum = String(idx + 1).padStart(3, '0');
    const srcIn = '00:00:00:00';
    const srcOut = formatSmpteTimecode(clip.durationFlicks, project.fps);
    const recIn = formatSmpteTimecode(clip.startFlicks, project.fps);
    const recOut = formatSmpteTimecode(clip.startFlicks + clip.durationFlicks, project.fps);

    lines.push(`${eventNum}  AX       V     C        ${srcIn} ${srcOut} ${recIn} ${recOut}`);
    lines.push(`* FROM CLIP NAME: ${clip.title}`);
    lines.push(
      `* OPUSCRAFT CAMERA: ${clip.cameraRig} | STYLE: ${clip.opuscarStyle} | LUT: ${
        clip.colorLut ?? ColorLutId.Rec709Clean
      }`
    );
    lines.push('');
  });

  return lines.join('\n');
}

/**
 * Exports a `beats.json` micro-pacing contract compatible with `claude-faceless-shorts-creator`
 * and programmatic Remotion pipelines.
 */
export function exportBeatsJsonContract(project: ProjectState): Record<string, unknown> {
  return {
    schemaVersion: '2026.11',
    projectId: project.projectId,
    title: project.title,
    fps: project.fps,
    aspectRatio: project.aspectRatio,
    targetLufs: project.audioMix.targetLufs,
    totalDurationSec: Number(flicksToSeconds(getTotalDurationFlicks(project)).toFixed(2)),
    beats: project.clips.map((clip, idx) => ({
      beatIndex: idx,
      id: clip.id,
      title: clip.title,
      startSec: Number(flicksToSeconds(clip.startFlicks).toFixed(3)),
      durationSec: Number(flicksToSeconds(clip.durationFlicks).toFixed(3)),
      startFrame: flicksToFrames(clip.startFlicks, project.fps),
      durationInFrames: flicksToFrames(clip.durationFlicks, project.fps),
      narration: clip.narration,
      visualPrompt: clip.visualPrompt,
      cameraRig: clip.cameraRig,
      motionSkill: clip.motionSkill ?? MotionSkillId.None,
      springConfig: {
        stiffness: clip.springStiffness ?? 150,
        damping: clip.springDamping ?? 16,
        mass: 1,
      },
      colorLut: clip.colorLut ?? ColorLutId.Rec709Clean,
      transitionSfx: clip.transitionSfx ?? TransitionSfxId.None,
      dataCallout:
        clip.dataCalloutLabel && clip.dataCalloutValue
          ? { label: clip.dataCalloutLabel, value: clip.dataCalloutValue }
          : null,
      wordCues: clip.wordCues,
    })),
  };
}

/**
 * Compiles a runnable Remotion React/TypeScript (`OpusCraftComposition.tsx`) file using
 * `Sequence`, `useCurrentFrame()`, `spring()`, and `interpolate()` from the active timeline.
 */
export function exportRemotionCompositionTsx(project: ProjectState): string {
  const width = project.aspectRatio === AspectRatio.Vertical ? 1080 : 1920;
  const height = project.aspectRatio === AspectRatio.Vertical ? 1920 : 1080;
  const totalFrames = Math.max(1, flicksToFrames(getTotalDurationFlicks(project), project.fps));

  const serializedScenes = JSON.stringify(
    project.clips.map((c) => ({
      id: c.id,
      title: c.title,
      narration: c.narration,
      imageUrl: c.imageUrl,
      fromFrame: flicksToFrames(c.startFlicks, project.fps),
      durationInFrames: Math.max(1, flicksToFrames(c.durationFlicks, project.fps)),
      motionSkill: c.motionSkill ?? MotionSkillId.SwissKineticGrid,
      stiffness: c.springStiffness ?? 150,
      damping: c.springDamping ?? 16,
      metricLabel: c.dataCalloutLabel ?? '',
      metricValue: c.dataCalloutValue ?? '',
    })),
    null,
    2
  );

  return `import React from 'react';
import { AbsoluteFill, Composition, Img, interpolate, Sequence, spring, useCurrentFrame, useVideoConfig } from 'remotion';

// Generated by OpusCraft Studio · Remotion + Claude Code Motion Skill Export
// Run with: npx remotion skills add && npx remotion render OpusCraftMaster out/${project.projectId}.mp4

const SCENES = ${serializedScenes} as const;

const SceneBeat: React.FC<{ scene: (typeof SCENES)[number] }> = ({ scene }) => {
  const frame = useCurrentFrame();
  const { fps } = useVideoConfig();

  const entrance = spring({
    frame,
    fps,
    config: { stiffness: scene.stiffness, damping: scene.damping, mass: 1 },
  });

  const zoom = interpolate(frame, [0, scene.durationInFrames], [1.02, 1.1], {
    extrapolateRight: 'clamp',
  });

  return (
    <AbsoluteFill style={{ backgroundColor: '#0B0E14', overflow: 'hidden' }}>
      <Img
        src={scene.imageUrl}
        style={{
          width: '100%',
          height: '100%',
          objectFit: 'cover',
          transform: \`scale(\${zoom})\`,
        }}
      />
      {scene.metricLabel && scene.metricValue && (
        <div
          style={{
            position: 'absolute',
            top: 56,
            left: 56,
            transform: \`translateY(\${(1 - entrance) * 28}px)\`,
            opacity: entrance,
            padding: '18px 24px',
            background: 'rgba(11, 14, 20, 0.88)',
            border: '1px solid rgba(245, 158, 11, 0.55)',
            borderRadius: 12,
            color: '#F8FAFC',
            fontFamily: 'JetBrains Mono, monospace',
          }}
        >
          <div style={{ fontSize: 16, color: '#94A3B8' }}>{scene.metricLabel}</div>
          <div style={{ fontSize: 34, fontWeight: 700 }}>{scene.metricValue}</div>
        </div>
      )}
      <div
        style={{
          position: 'absolute',
          bottom: '18%',
          left: '8%',
          right: '8%',
          textAlign: 'center',
          color: '#F8FAFC',
          fontSize: ${project.aspectRatio === AspectRatio.Vertical ? 48 : 38},
          fontWeight: 700,
          textShadow: '0 4px 18px rgba(0,0,0,0.85)',
          opacity: interpolate(frame, [0, 8], [0, 1], { extrapolateRight: 'clamp' }),
        }}
      >
        {scene.narration}
      </div>
    </AbsoluteFill>
  );
};

export const OpusCraftSequence: React.FC = () => (
  <AbsoluteFill>
    {SCENES.map((scene) => (
      <Sequence key={scene.id} from={scene.fromFrame} durationInFrames={scene.durationInFrames}>
        <SceneBeat scene={scene} />
      </Sequence>
    ))}
  </AbsoluteFill>
);

export const RemotionRoot: React.FC = () => (
  <Composition
    id="OpusCraftMaster"
    component={OpusCraftSequence}
    durationInFrames={${totalFrames}}
    fps={${project.fps}}
    width={${width}}
    height={${height}}
  />
);
`;
}

/**
 * Exports a Claude Code / Cursor / Codex `SKILL.md` file teaching coding agents how to
 * drive OpusCraft Studio's Flicks timeline, Remotion motion skills, and ArtCraft MCP tools.
 */
export function exportClaudeVideoSkillMd(project: ProjectState): string {
  return `---
name: opuscraft-video-motion-skill
description: >-
  Programmatic video editing, Remotion spring motion graphics, ArtCraft (FilmCraft /
  SoundCraft / EffectCraft) CLI+MCP control, and high-retention YouTube Shorts automation
  bound to OpusCraft Studio project ${project.projectId}.
---

# OpusCraft Studio · Claude Code Video & Motion Graphics Skill

## 1. Pacing & Retention Rules (\`beats.json\`)
- Keep visual beats between **2.0s and 4.5s** for 9:16 Shorts and **3.5s and 7.0s** for 16:9 documentary essays.
- Protect **0.0s–3.0s (VVSA Stop-Scroll Window)** with an immediate quantitative claim or visual pattern interrupt—zero channel intros.
- Close the final beat with a syntactic loop phrase that bridges seamlessly back into Scene 01's first word.
- Respect 9:16 HUD exclusion zones: keep captions between **66% and 76%** vertical Y so Reels/Shorts chrome never occludes text.

## 2. Programmatic Motion Graphics (\`spring()\` & \`interpolate()\`)
- Drive entrances with damped harmonic springs (\`stiffness: 140..180\`, \`damping: 15..19\`, \`mass: 1\`) rather than linear opacity fades.
- Pair every factual claim with a \`SwissKineticGrid\`, \`AnimatedBarChart\`, or \`VoxHighlighter\` callout.

## 3. ArtCraft & OpusCraft MCP Stdio Commands
- Inspect active revision before mutating: \`opuscraft-mcp call context.get_signal\` (current: \`r${project.videoRevision}\`).
- Pass \`base_revision: ${project.videoRevision}\` on all timeline, FilmCraft grade, and SoundCraft LUFS mutations.
`;
}

export interface ArtCraftAppBridgeSpec {
  appId: 'filmcraft' | 'soundcraft' | 'effectcraft' | 'photocraft' | 'vectorcraft' | 'wordcraft';
  name: string;
  adobeEquivalent: string;
  rustCrate: string;
  roleSummary: string;
  cliCommand: string;
  mcpServerCmd: string;
}

/**
 * Generates live CLI & MCP stdio commands across the 6 core `storytold/artcraft` Rust creative tools
 * synchronized to the active `ProjectState` (`r{videoRevision}`).
 */
export function buildArtCraftSuiteBridge(project: ProjectState): ArtCraftAppBridgeSpec[] {
  const rev = project.videoRevision;
  const totalSec = flicksToSeconds(getTotalDurationFlicks(project)).toFixed(2);
  const clip0 = project.clips[0];

  return [
    {
      appId: 'filmcraft',
      name: 'FilmCraft NLE',
      adobeEquivalent: 'Premiere Pro / Resolve',
      rustCrate: 'storytold/filmcraft',
      roleSummary: `Linear-light wgpu NLE timeline (${project.clips.length} cuts, ${totalSec}s @ ${project.fps}fps, FCPXML/OTIO sync).`,
      cliCommand: `filmcraft-cli timeline sync --project ${project.projectId}.otio.json --base-rev ${rev} --codec prores_422`,
      mcpServerCmd: `filmcraft-cli mcp --stdio --lock-revision ${rev}`,
    },
    {
      appId: 'soundcraft',
      name: 'SoundCraft DAW',
      adobeEquivalent: 'Audition / Pro Tools',
      rustCrate: 'storytold/soundcraft',
      roleSummary: `48kHz multitrack DAW with EBU R128 loudness (${project.audioMix.targetLufs} LUFS) & ${project.audioMix.autoDuckDb}dB dialogue sidechain.`,
      cliCommand: `soundcraft-cli mixdown --lufs ${project.audioMix.targetLufs} --duck-db ${project.audioMix.autoDuckDb} --voice ${project.audioMix.selectedVoice}`,
      mcpServerCmd: `soundcraft-cli mcp --stdio --sample-rate 48000`,
    },
    {
      appId: 'effectcraft',
      name: 'EffectCraft Motion',
      adobeEquivalent: 'After Effects / Remotion',
      rustCrate: 'storytold/effectcraft',
      roleSummary: `Spring-physics kinetic typography, Swiss data grids & procedural node compositing.`,
      cliCommand: `effectcraft-cli render-layer --clip "${clip0?.id ?? 'sc_01'}" --skill "${
        clip0?.motionSkill ?? MotionSkillId.SwissKineticGrid
      }" --fps ${project.fps}`,
      mcpServerCmd: `effectcraft-cli mcp --stdio --spring-solver analytical`,
    },
    {
      appId: 'photocraft',
      name: 'PhotoCraft Raster',
      adobeEquivalent: 'Photoshop / Lightroom',
      rustCrate: 'storytold/photocraft',
      roleSummary: `16-bit keyframe clean-plate retouching, thumbnail high-CTR contrast & C2PA watermarking.`,
      cliCommand: `photocraft-cli batch-grade --lut "${
        clip0?.colorLut ?? ColorLutId.Kodak2383
      }" --aspect ${project.aspectRatio} --c2pa-sign`,
      mcpServerCmd: `photocraft-cli mcp --stdio`,
    },
    {
      appId: 'vectorcraft',
      name: 'VectorCraft Plates',
      adobeEquivalent: 'Illustrator',
      rustCrate: 'storytold/vectorcraft',
      roleSummary: `Resolution-independent SVG schematics, patent callouts & Swiss lower-third vector plates.`,
      cliCommand: `vectorcraft-cli export-overlays --beats beats.json --out overlays_svg/`,
      mcpServerCmd: `vectorcraft-cli mcp --stdio`,
    },
    {
      appId: 'wordcraft',
      name: 'WordCraft Script & eBook',
      adobeEquivalent: 'InDesign / Docs',
      rustCrate: 'storytold/wordcraft',
      roleSummary: `Paper-edit transcript studio + automated Companion PDF/eBook lead-magnet compiler.`,
      cliCommand: `wordcraft-cli compile-guide --spec video.spec.md --citations ${project.sources.length} --format markdown,pdf`,
      mcpServerCmd: `wordcraft-cli mcp --stdio`,
    },
  ];
}

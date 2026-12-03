import { secondsToFlicks } from './flicks';
import { reflowContiguousClips } from './timelineStore';
import {
  AspectRatio,
  CameraRigId,
  CaptionStyleId,
  OpuscarStyleId,
  OriginProvenance,
  ProjectState,
} from './types';

export const SCENE_KEYFRAME_URLS = {
  lab: new URL('../assets/images/scene_solid_state_lab_1794401268119.jpg', import.meta.url).href,
  dendrite: new URL('../assets/images/scene_dendrite_microscopy_1794401268618.jpg', import.meta.url).href,
  chassis: new URL('../assets/images/scene_ev_chassis_assembly_1794401269859.jpg', import.meta.url).href,
  grid: new URL('../assets/images/scene_grid_storage_horizon_1794401271663.jpg', import.meta.url).href,
};

export function createInitialSeedProject(): ProjectState {
  const rawClips = [
    {
      id: 'scene_1',
      title: '01. The Ceramic Wafer Paradox',
      narration:
        'In a dry-room lab, solid-state cells promise double the range, yet scaling one fragile ceramic layer delayed mass EVs for a decade.',
      visualPrompt:
        'Clean-room battery engineer inspecting translucent ceramic solid electrolyte wafer under tungsten microscope lamp.',
      imageUrl: SCENE_KEYFRAME_URLS.lab,
      startFlicks: 0,
      durationFlicks: secondsToFlicks(6.5),
      cameraRig: CameraRigId.OverTheShoulder50,
      opuscarStyle: OpuscarStyleId.DocumentaryEvidence,
      provenance: OriginProvenance.AiGeneratedSynthetic,
      jCutLeadMs: 180,
      dataCalloutLabel: 'Energy Density Target',
      dataCalloutValue: '450 Wh/kg',
      shotScore: 93,
      directorNote:
        '50mm Over-the-Shoulder grounds human clean-room scale while keeping the ceramic wafer in the upper-right power third.',
      eyelineDirection: 'left-to-right' as const,
      wordCues: [],
    },
    {
      id: 'scene_2',
      title: '02. Microscopic Dendrite Fractures',
      narration:
        'During fast charging, needle-sharp lithium dendrites wedge into microscopic grain boundaries and short the cell from within.',
      visualPrompt:
        'Forensic macro cross-section of metallic lithium dendrites pressing against crystalline ceramic electrolyte separator.',
      imageUrl: SCENE_KEYFRAME_URLS.dendrite,
      startFlicks: 0,
      durationFlicks: secondsToFlicks(6.0),
      cameraRig: CameraRigId.IntimateCloseUp85,
      opuscarStyle: OpuscarStyleId.BlueprintTechnical,
      provenance: OriginProvenance.AiGeneratedSynthetic,
      jCutLeadMs: 220,
      dataCalloutLabel: 'Critical Current',
      dataCalloutValue: '3.8 mA/cm²',
      shotScore: 95,
      directorNote:
        '85mm Macro Close-Up isolates dendrite fracture propagation without crossing the 180° screen axis.',
      eyelineDirection: 'neutral' as const,
      wordCues: [],
    },
    {
      id: 'scene_3',
      title: '03. Stack Pressure on the Factory Line',
      narration:
        'Roll-to-roll pilot lines solved interface contact by applying uniform isostatic stack pressure across structural EV packs.',
      visualPrompt:
        'Wide architectural shot of automated robotic EV chassis assembly line installing solid-state structural pack.',
      imageUrl: SCENE_KEYFRAME_URLS.chassis,
      startFlicks: 0,
      durationFlicks: secondsToFlicks(6.0),
      cameraRig: CameraRigId.LowAngleHero24,
      opuscarStyle: OpuscarStyleId.DataMotion,
      provenance: OriginProvenance.AiGeneratedSynthetic,
      jCutLeadMs: 160,
      dataCalloutLabel: 'Pilot Yield Rate',
      dataCalloutValue: '91.4%',
      shotScore: 91,
      directorNote:
        '24mm Hero Low-Angle conveys industrial manufacturing momentum and transitions cleanly from 85mm macro.',
      eyelineDirection: 'left-to-right' as const,
      wordCues: [],
    },
    {
      id: 'scene_4',
      title: '04. Fleet & Grid Deployment Horizon',
      narration:
        'First commercial packs enter halo vehicles first, proving cycle durability before high-volume commuter and grid storage scale.',
      visualPrompt:
        'Golden hour wide shot of modular solid-state grid energy enclosures beside desert wind turbines.',
      imageUrl: SCENE_KEYFRAME_URLS.grid,
      startFlicks: 0,
      durationFlicks: secondsToFlicks(6.0),
      cameraRig: CameraRigId.BirdsEye18,
      opuscarStyle: OpuscarStyleId.EditorialKinetic,
      provenance: OriginProvenance.AiCleanupExempt,
      jCutLeadMs: 140,
      dataCalloutLabel: '10–80% Charge Window',
      dataCalloutValue: '9.5 min',
      shotScore: 92,
      directorNote:
        '18mm Wide Horizon provides narrative resolution and breathing room for closing takeaway typography.',
      eyelineDirection: 'neutral' as const,
      wordCues: [],
    },
  ];

  return {
    projectId: 'proj_solid_state_01',
    title: 'Why Solid-State Batteries Took 15 Years to Reach Factory Scale',
    topicPrompt:
      'Explain the real manufacturing physics behind why solid-state EV batteries took 15 years to move from lab prototypes to pilot production.',
    creatorThesis:
      'Solid-state batteries were never stalled by chemistry alone—they were bottlenecked by mechanical stack pressure and roll-to-roll ceramic defect tolerances.',
    fps: 24,
    aspectRatio: AspectRatio.Landscape,
    captionStyle: CaptionStyleId.KineticHighlight,
    captionYPercent: 74,
    showSafeZones: false,
    videoRevision: 1,
    clips: reflowContiguousClips(rawClips),
    sources: [
      {
        id: 'src_1',
        title: 'Nature Energy — Electro-chemo-mechanical failure in solid electrolytes',
        url: 'https://www.nature.com/nenergy',
        publisher: 'Nature Portfolio',
        verifiedClaim: 'Lithium filament propagation accelerates at ceramic surface micro-voids above critical current thresholds.',
      },
      {
        id: 'src_2',
        title: 'U.S. DOE Vehicle Technologies Office — Solid-State Manufacturing Roadmap',
        url: 'https://www.energy.gov/eere/vehicles',
        publisher: 'Department of Energy',
        verifiedClaim: 'Dry-room ceramic separator calendering yield and stack clamping mass dominate pack-level $/kWh.',
      },
      {
        id: 'src_3',
        title: 'IEA Global EV Outlook — Next-Generation Cell Pilot Lines',
        url: 'https://www.iea.org/reports/global-ev-outlook',
        publisher: 'International Energy Agency',
        verifiedClaim: 'Initial automotive solid-state deployments target low-volume premium platforms before mass-market cost parity.',
      },
    ],
    reviewGates: [
      {
        id: 'gate_research',
        title: 'Gate 1 · Research & Originality Thesis',
        stageLabel: 'Script & Provenance',
        requiredBeforePublish: true,
        approved: true,
        estimatedStageCostUsd: 0.01,
      },
      {
        id: 'gate_direction',
        title: 'Gate 2 · 6-Camera Blocking & Keyframes',
        stageLabel: 'ShotBench Pre-Vis',
        requiredBeforePublish: true,
        approved: true,
        estimatedStageCostUsd: 0.12,
      },
      {
        id: 'gate_timeline',
        title: 'Gate 3 · Flicks Q-Map & Audio LUFS QA',
        stageLabel: 'NLE & Safe-Zones',
        requiredBeforePublish: true,
        approved: true,
        estimatedStageCostUsd: 0.04,
      },
      {
        id: 'gate_publish',
        title: 'Gate 4 · SGI Disclosure & Platform Cards',
        stageLabel: 'YouTube · Reels · X',
        requiredBeforePublish: true,
        approved: false,
        estimatedStageCostUsd: 0.0,
      },
    ],
    audioMix: {
      voiceGainDb: 0,
      bgmGainDb: -14,
      autoDuckDb: -12,
      targetLufs: -14,
      bgmEnabled: true,
      selectedVoice: 'Kore',
    },
    platforms: {
      youtube: {
        title: 'Why Solid-State Batteries Took 15 Years (It Was Never Just Chemistry)',
        description:
          'Lab cells hit 450 Wh/kg years ago—so why did mass production take over a decade? We break down lithium dendrite mechanics, isostatic stack pressure, and how pilot lines finally cracked roll-to-roll ceramic tolerances.\n\n00:00 The Ceramic Wafer Paradox\n00:05 Microscopic Dendrite Fractures\n00:10 Factory Stack Pressure\n00:16 Fleet & Grid Horizon',
        tags: 'solid state battery, EV engineering, battery manufacturing, materials science',
        visibility: 'scheduled',
        scheduledIso: '2026-11-14T16:00',
        publishedStatus: 'draft',
      },
      instagram: {
        caption:
          'Solid-state batteries weren’t held back by chemistry—they were stalled by microscopic ceramic fractures and stack pressure physics. Here is how pilot factories solved it. #engineering #evtech #materialsscience #cleanenergy',
        coverFrameSec: 2.4,
        shareToFeed: true,
        publishedStatus: 'draft',
      },
      x: {
        postText:
          'Everyone asks why solid-state batteries stayed "5 years away" for 15 years.\n\nThe bottleneck wasn’t cell chemistry. It was roll-to-roll ceramic defect tolerances + stack clamping physics.\n\n21-second visual breakdown of what changed on pilot lines:',
        firstReplyCta:
          'Sources & full technical provenance ledger: Nature Energy electro-chemo-mechanical review + DOE VTO manufacturing roadmap.',
        publishedStatus: 'draft',
      },
    },
  };
}

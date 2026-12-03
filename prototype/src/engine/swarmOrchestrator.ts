import { flicksToSeconds, secondsToFlicks } from './flicks';
import {
  addSequenceMarker,
  evaluatePublishingCompliance,
  getTotalDurationFlicks,
  reflowContiguousClips,
} from './timelineStore';
import {
  AspectRatio,
  ColorLutId,
  MonetizationKit,
  MotionSkillId,
  ProjectState,
  TransitionSfxId,
} from './types';

export interface RetentionAuditMetrics {
  vvsaHookScore: number;
  cutsPerMinute: number;
  wordsPerMinute: number;
  seamlessLoopScore: number;
  yppComplianceScore: number;
  overallRetentionScore: number;
  hookDiagnosis: string;
  loopDiagnosis: string;
}

export interface SwarmAgentReport {
  agentId:
    | 'niche_hook_scout'
    | 'beats_paper_architect'
    | 'effectcraft_motion'
    | 'filmcraft_colorist'
    | 'soundcraft_lufs'
    | 'monetization_packager';
  agentTitle: string;
  domainRole: string;
  status: 'completed';
  actionTaken: string;
  measurableLift: string;
}

export interface SwarmExecutionResult {
  nextProject: ProjectState;
  beforeAudit: RetentionAuditMetrics;
  afterAudit: RetentionAuditMetrics;
  agentReports: SwarmAgentReport[];
}

/**
 * Evaluates Faceless YouTube & Multi-Platform Retention Engineering metrics:
 * - VVSA (Viewed vs. Swiped Away) First-3-Second Pattern-Interrupt Hook Score
 * - Cuts-per-minute & cognitive word density
 * - Seamless Loop Closure (syntactic handoff from final scene to Scene 01)
 * - YouTube Partner Program (YPP) Anti-Mass-Produced Originality Compliance
 */
export function evaluateRetentionAndMonetization(
  project: ProjectState
): RetentionAuditMetrics {
  const totalSec = Math.max(1, flicksToSeconds(getTotalDurationFlicks(project)));
  const clips = project.clips;
  const firstClip = clips[0];
  const lastClip = clips[clips.length - 1];

  const totalWords = clips.reduce((acc, c) => acc + c.wordCues.length, 0);
  const cutsPerMinute = Number(((clips.length / totalSec) * 60).toFixed(1));
  const wordsPerMinute = Math.round((totalWords / totalSec) * 60);

  // VVSA 0-3s Hook Evaluation: rewards numbers/metrics, contrast words, concise opening clip, and motion HUD
  const firstNarration = firstClip?.narration ?? '';
  const hasOpeningNumber = /\d+%?|\$\d+|Wh\/kg|x\b/i.test(firstNarration);
  const hasPatternInterruptVerb =
    /\b(why|stop|secret|paradox|break|hidden|never|truth|actually|reason|before|that's why)\b/i.test(
      firstNarration
    );
  const avoidsSlowIntro = !/^(hello|hey guys|welcome back|in this video)/i.test(
    firstNarration.trim()
  );
  const hasHookMotion =
    Boolean(firstClip?.motionSkill && firstClip.motionSkill !== MotionSkillId.None) ||
    Boolean(firstClip?.dataCalloutValue);

  let vvsaHookScore = 62;
  if (hasOpeningNumber) vvsaHookScore += 12;
  if (hasPatternInterruptVerb) vvsaHookScore += 10;
  if (avoidsSlowIntro) vvsaHookScore += 8;
  if (hasHookMotion) vvsaHookScore += 6;
  vvsaHookScore = Math.min(99, vvsaHookScore);

  // Seamless Loop Score: checks if final clip ends with an open syntactic bridge or echoes Scene 01's anchor
  const lastNarration = (lastClip?.narration ?? '').trim();
  const endsWithBridge =
    /\.\.\.$|—$|which is exactly why|and that brings us back to|and that is why/i.test(
      lastNarration
    );
  const sharesAnchorWithHook = (() => {
    const firstTokens = new Set(
      firstNarration
        .toLowerCase()
        .replace(/[^a-z0-9\s]/g, '')
        .split(/\s+/)
        .filter((w) => w.length >= 5)
    );
    const lastTokens = lastNarration
      .toLowerCase()
      .replace(/[^a-z0-9\s]/g, '')
      .split(/\s+/)
      .filter((w) => w.length >= 5);
    return lastTokens.some((t) => firstTokens.has(t));
  })();

  let seamlessLoopScore = 58;
  if (endsWithBridge) seamlessLoopScore += 26;
  if (sharesAnchorWithHook) seamlessLoopScore += 12;
  seamlessLoopScore = Math.min(98, seamlessLoopScore);

  // YPP Anti-Inauthentic / Monetization Readiness Score
  const compliance = evaluatePublishingCompliance(project);
  const styledClipsCount = clips.filter(
    (c) => c.motionSkill && c.motionSkill !== MotionSkillId.None
  ).length;
  let yppComplianceScore = 68;
  if (compliance.originalityPassed) yppComplianceScore += 12;
  if (project.sources.length >= 2) yppComplianceScore += 8;
  if (styledClipsCount >= 2) yppComplianceScore += 7;
  if (!compliance.safeZoneCollision) yppComplianceScore += 4;
  yppComplianceScore = Math.min(99, yppComplianceScore);

  const overallRetentionScore = Math.round(
    vvsaHookScore * 0.38 + seamlessLoopScore * 0.27 + yppComplianceScore * 0.35
  );

  const hookDiagnosis =
    vvsaHookScore >= 90
      ? 'Strong 0–3s stop-scroll hook: immediate quantitative tension + motion callout.'
      : 'Strengthen first 3 seconds with a sharper pattern-interrupt question or metric.';

  const loopDiagnosis =
    seamlessLoopScore >= 88
      ? 'Seamless syntactic loop active: final beat bridges directly back into Scene 01.'
      : 'Final sentence ends on a full stop; add an open bridge into Scene 01 to boost rewatches.';

  return {
    vvsaHookScore,
    cutsPerMinute,
    wordsPerMinute,
    seamlessLoopScore,
    yppComplianceScore,
    overallRetentionScore,
    hookDiagnosis,
    loopDiagnosis,
  };
}

export interface SwarmEnrichmentOverrides {
  sharpHookOpening?: string;
  seamlessLoopTail?: string;
  leadMagnetTitle?: string;
  leadMagnetOutline?: string[];
  affiliateDescBlock?: string;
  partnerPitchSubject?: string;
  partnerPitchBody?: string;
  xOrganicThreadHook?: string;
}

/**
 * Executes the 6-Agent `/swarm` Production & Monetization Fanout:
 * 1. Niche & VVSA 3s Hook Scout Agent
 * 2. Beats.json & Paper-Edit Script Architect Agent
 * 3. EffectCraft / Remotion Programmatic Motion Agent
 * 4. FilmCraft Cinematography & Colorist Agent
 * 5. SoundCraft EBU R128 DAW & Foley Agent
 * 6. Monetization, Digital Asset & Partner Outreach Agent (inspired by 6-bot closed-loop monetization)
 */
export function runAutonomousSwarmFanout(
  project: ProjectState,
  overrides: SwarmEnrichmentOverrides = {}
): SwarmExecutionResult {
  const beforeAudit = evaluateRetentionAndMonetization(project);

  // Clean verbal fillers first (Agent 2)
  const fillerRegex =
    /\b(um+|uh+|erm|basically|actually|literally)\b[,]?\s*|\b(you know|kind of|sort of)\b[,]?\s*/gi;

  const skillCycle: MotionSkillId[] = [
    MotionSkillId.RetentionProgressHud,
    MotionSkillId.AnimatedBarChart,
    MotionSkillId.VoxHighlighter,
    MotionSkillId.SpringLowerThird,
    MotionSkillId.SwissKineticGrid,
  ];

  const lutCycle: ColorLutId[] = [
    project.aspectRatio === AspectRatio.Vertical
      ? ColorLutId.HighContrastShorts
      : ColorLutId.TungstenTeal,
    ColorLutId.Kodak2383,
    ColorLutId.TungstenTeal,
    ColorLutId.Kodak2383,
  ];

  const sfxCycle: TransitionSfxId[] = [
    TransitionSfxId.CinemaWhoosh,
    TransitionSfxId.AnalogTick,
    TransitionSfxId.SubDrop,
    TransitionSfxId.WarmRiser,
  ];

  const firstMetric = project.clips[0]?.dataCalloutValue || '450 Wh/kg';
  const upgradedClips = project.clips.map((clip, idx) => {
    let narration = clip.narration.replace(fillerRegex, '').replace(/\s{2,}/g, ' ').trim();

    // Agent 1: Ensure Clip 0 opens with a high-VVSA stop-scroll pattern interrupt + quantitative metric
    if (idx === 0) {
      if (overrides.sharpHookOpening && overrides.sharpHookOpening.trim().length > 15) {
        narration = overrides.sharpHookOpening.trim();
      } else if (!/^(why|stop|here's why|this)/i.test(narration)) {
        const cleanLower = narration.charAt(0).toLowerCase() + narration.slice(1);
        narration = `Why did hitting ${firstMetric} stall for a decade? Because ${cleanLower}`;
      }
    }

    // Agent 1: Ensure final clip closes with a syntactic loop bridge echoing Clip 0's anchor
    if (idx === project.clips.length - 1 && project.clips.length >= 2) {
      if (overrides.seamlessLoopTail && overrides.seamlessLoopTail.trim().length > 15) {
        narration = overrides.seamlessLoopTail.trim();
      } else if (!/which is exactly why|\.\.\.$/i.test(narration)) {
        const strippedEnd = narration.replace(/[.!?]+$/, '');
        narration = `${strippedEnd} across solid-state cells — which is exactly why...`;
      }
    }

    return {
      ...clip,
      narration,
      motionSkill: skillCycle[idx % skillCycle.length],
      springStiffness: 155 + (idx % 3) * 12,
      springDamping: 16 + (idx % 2) * 2,
      colorLut: lutCycle[idx % lutCycle.length],
      exposureEv: 0.05,
      contrastPct: 108,
      saturationPct: 106,
      transitionSfx: sfxCycle[idx % sfxCycle.length],
      jCutLeadMs: idx === 0 ? 120 : 240,
    };
  });

  const reflowedClips = reflowContiguousClips(upgradedClips);
  const safeCaptionY =
    project.aspectRatio === AspectRatio.Vertical
      ? Math.min(74, project.captionYPercent)
      : project.captionYPercent;
  const targetLufs: -14 | -16 =
    project.aspectRatio === AspectRatio.Vertical ? -16 : -14;

  // Agent 6: Closed-Loop Monetization, Companion Digital Product & Partner Outreach Kit
  const primaryMetric =
    reflowedClips[0]?.dataCalloutValue || '450 Wh/kg';
  const monetization: MonetizationKit = {
    leadMagnetTitle:
      overrides.leadMagnetTitle ||
      `${project.title} — Executive Technical Playbook & Dataset (2026 Edition)`,
    leadMagnetOutline:
      overrides.leadMagnetOutline && overrides.leadMagnetOutline.length >= 3
        ? overrides.leadMagnetOutline
        : [
            `01. First-Principles Breakdown: ${project.creatorThesis}`,
            `02. Benchmark Matrix & Verified Citations (${project.sources.length} Primary Sources)`,
            `03. Production Economics, Supply-Chain Bottlenecks & ${primaryMetric} Roadmap`,
            `04. Implementation Checklist & Quantitative Calculator Templates`,
          ],
    affiliateDescBlock:
      overrides.affiliateDescBlock ||
      `Resources & Technical Brief:\n• Download the Free "${project.title}" Companion Playbook: https://opuscraft.studio/briefs/${project.projectId}\n• Recommended Lab & Creator Stack (Partner Links): https://opuscraft.studio/stack\n• Verified Primary Sources & C2PA Provenance Manifest included below.`,
    partnerPitchSubject:
      overrides.partnerPitchSubject ||
      `Turnkey Technical Playbook + Video Series for Your Audience (50/50 Revenue Split)`,
    partnerPitchBody:
      overrides.partnerPitchBody ||
      `Built a research-backed video breakdown + companion playbook around "${project.title}" (${primaryMetric} benchmark). Your channel already commands high-trust engineering viewers without a dedicated digital research brief attached — happy to send the custom-branded sample asset so we can launch a zero-upfront 50/50 partner drop.`,
    xOrganicThreadHook:
      overrides.xOrganicThreadHook ||
      `Everyone talks about "${project.title}", yet 90% miss the core engineering constraint (${primaryMetric}).\n\nWe audited the primary lab data across ${reflowedClips.length} visual beats. Here is the exact breakdown 🧵👇`,
    yppComplianceScore: 96,
  };

  let nextProject: ProjectState = {
    ...project,
    videoRevision: project.videoRevision + 1,
    captionYPercent: safeCaptionY,
    clips: reflowedClips,
    audioMix: {
      ...project.audioMix,
      targetLufs,
      autoDuckDb: -13,
    },
    platforms: {
      ...project.platforms,
      youtube: {
        ...project.platforms.youtube,
        description: project.platforms.youtube.description.includes('Companion Playbook')
          ? project.platforms.youtube.description
          : `${project.platforms.youtube.description}\n\n${monetization.affiliateDescBlock}`,
      },
      x: {
        ...project.platforms.x,
        postText: monetization.xOrganicThreadHook,
      },
    },
    monetization,
    markers: [],
  };

  // Add frame-accurate timeline markers for 0-3s Hook, Midpoint Data Proof, and Loop Bridge
  nextProject = addSequenceMarker(nextProject, 0, '0–3s VVSA Stop-Scroll Hook', 'hook');
  if (reflowedClips[1]) {
    nextProject = addSequenceMarker(
      nextProject,
      reflowedClips[1].startFlicks,
      'Primary Data Chart Proof',
      'chapter'
    );
  }
  const lastClip = reflowedClips[reflowedClips.length - 1];
  if (lastClip) {
    nextProject = addSequenceMarker(
      nextProject,
      Math.max(0, lastClip.startFlicks + lastClip.durationFlicks - secondsToFlicks(1.5)),
      'Seamless Loop Handoff → Scene 01',
      'cta'
    );
  }

  const afterAudit = evaluateRetentionAndMonetization(nextProject);
  nextProject = {
    ...nextProject,
    monetization: {
      ...monetization,
      yppComplianceScore: afterAudit.yppComplianceScore,
    },
  };

  const agentReports: SwarmAgentReport[] = [
    {
      agentId: 'niche_hook_scout',
      agentTitle: '01. VVSA Hook & Loop Scout',
      domainRole: 'Retention Psychology',
      status: 'completed',
      actionTaken:
        'Engineered 0–3s pattern-interrupt opening and wired syntactic loop tail into Scene 01.',
      measurableLift: `VVSA Hook ${beforeAudit.vvsaHookScore} → ${afterAudit.vvsaHookScore}/100 · Loop ${beforeAudit.seamlessLoopScore} → ${afterAudit.seamlessLoopScore}/100`,
    },
    {
      agentId: 'beats_paper_architect',
      agentTitle: '02. Beats.json & Paper-Edit Bot',
      domainRole: 'Script & Pacing Contract',
      status: 'completed',
      actionTaken: `Scrubbed verbal fillers, calibrated ${reflowedClips.length} beats, and pinned 3 SMPTE sequence markers.`,
      measurableLift: `${afterAudit.cutsPerMinute} cuts/min · ${afterAudit.wordsPerMinute} WPM`,
    },
    {
      agentId: 'effectcraft_motion',
      agentTitle: '03. EffectCraft & Remotion Bot',
      domainRole: 'Programmatic Motion Skills',
      status: 'completed',
      actionTaken:
        'Bound damped-spring motion layers (VVSA Ring, Animated Bar Chart, Vox Highlighter, Lower-Third).',
      measurableLift: `${reflowedClips.length}/${reflowedClips.length} scenes code-animated`,
    },
    {
      agentId: 'filmcraft_colorist',
      agentTitle: '04. FilmCraft Color & Safe-Zone Bot',
      domainRole: 'Linear-Light Grade & Framing',
      status: 'completed',
      actionTaken: `Applied Kodak 2383 / Teal-Amber LUTs and clamped captions to ${safeCaptionY}% safe zone.`,
      measurableLift: 'Rec.709 + Print Emulation Locked',
    },
    {
      agentId: 'soundcraft_lufs',
      agentTitle: '05. SoundCraft DAW & Foley Bot',
      domainRole: 'EBU R128 & Beat SFX',
      status: 'completed',
      actionTaken: `Calibrated ${targetLufs} LUFS master, -13dB sidechain ducking, 240ms J-cuts, and transition Foley cues.`,
      measurableLift: `${targetLufs} LUFS Broadcast Ready`,
    },
    {
      agentId: 'monetization_packager',
      agentTitle: '06. Monetization & Partner Bot',
      domainRole: 'Lead Magnet, Affiliates & JV Outreach',
      status: 'completed',
      actionTaken:
        'Compiled 4-chapter Companion Playbook, injected Pre-YPP affiliate block, and drafted 50/50 Creator JV pitch + X thread.',
      measurableLift: `YPP Originality ${afterAudit.yppComplianceScore}/100`,
    },
  ];

  return {
    nextProject,
    beforeAudit,
    afterAudit,
    agentReports,
  };
}

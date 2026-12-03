import {
  CameraCandidateEvaluation,
  CameraRigId,
  TimelineClip,
} from './types';

export interface CameraRigTransform {
  id: CameraRigId;
  label: string;
  focalLengthMm: number;
  zoomStart: number;
  zoomEnd: number;
  panXStart: number;
  panXEnd: number;
  panYStart: number;
  panYEnd: number;
  rollDeg: number;
  vignetteStrength: number;
  psychologyTag: string;
  impliedEyeline: 'left-to-right' | 'right-to-left' | 'neutral';
}

export const CAMERA_RIG_CATALOG: Record<CameraRigId, CameraRigTransform> = {
  [CameraRigId.LowAngleHero24]: {
    id: CameraRigId.LowAngleHero24,
    label: '24mm Hero Low-Angle',
    focalLengthMm: 24,
    zoomStart: 1.14,
    zoomEnd: 1.24,
    panXStart: -0.05,
    panXEnd: 0.02,
    panYStart: 0.11,
    panYEnd: 0.06,
    rollDeg: -2.0,
    vignetteStrength: 0.36,
    psychologyTag: 'Scale, authority & engineering monumentality',
    impliedEyeline: 'left-to-right',
  },
  [CameraRigId.OverTheShoulder50]: {
    id: CameraRigId.OverTheShoulder50,
    label: '50mm Dirty Over-the-Shoulder',
    focalLengthMm: 50,
    zoomStart: 1.26,
    zoomEnd: 1.34,
    panXStart: 0.11,
    panXEnd: 0.06,
    panYStart: 0.02,
    panYEnd: -0.02,
    rollDeg: 0,
    vignetteStrength: 0.42,
    psychologyTag: 'Observational lab intimacy & foreground depth',
    impliedEyeline: 'left-to-right',
  },
  [CameraRigId.IntimateCloseUp85]: {
    id: CameraRigId.IntimateCloseUp85,
    label: '85mm Macro / Choker Close-Up',
    focalLengthMm: 85,
    zoomStart: 1.62,
    zoomEnd: 1.8,
    panXStart: -0.07,
    panXEnd: -0.1,
    panYStart: -0.04,
    panYEnd: -0.06,
    rollDeg: 0,
    vignetteStrength: 0.5,
    psychologyTag: 'Micro-detail focus & compressed shallow depth',
    impliedEyeline: 'neutral',
  },
  [CameraRigId.SlowPushIn35]: {
    id: CameraRigId.SlowPushIn35,
    label: '35mm Documentary Push-In',
    focalLengthMm: 35,
    zoomStart: 1.02,
    zoomEnd: 1.26,
    panXStart: 0.0,
    panXEnd: -0.03,
    panYStart: 0.0,
    panYEnd: -0.02,
    rollDeg: 0,
    vignetteStrength: 0.24,
    psychologyTag: 'Progressive narrative revelation & investigative clarity',
    impliedEyeline: 'left-to-right',
  },
  [CameraRigId.BirdsEye18]: {
    id: CameraRigId.BirdsEye18,
    label: '18mm Architectural Wide / Overhead',
    focalLengthMm: 18,
    zoomStart: 1.0,
    zoomEnd: 1.03,
    panXStart: 0.0,
    panXEnd: 0.02,
    panYStart: -0.03,
    panYEnd: 0.0,
    rollDeg: 0,
    vignetteStrength: 0.14,
    psychologyTag: 'Systemic context, spatial geography & scale',
    impliedEyeline: 'neutral',
  },
  [CameraRigId.DutchTension28]: {
    id: CameraRigId.DutchTension28,
    label: '28mm 10° Dutch Tilt',
    focalLengthMm: 28,
    zoomStart: 1.24,
    zoomEnd: 1.36,
    panXStart: -0.05,
    panXEnd: 0.04,
    panYStart: -0.02,
    panYEnd: 0.02,
    rollDeg: 10.5,
    vignetteStrength: 0.45,
    psychologyTag: 'Instability, physical bottleneck & failure tension',
    impliedEyeline: 'right-to-left',
  },
};

/**
 * Checks 180-degree screen-direction continuity between adjacent shots (N-1, candidate Rig on N, N+1).
 */
export function check180DegreeContinuity(
  prevClip: TimelineClip | undefined,
  candidateRig: CameraRigId,
  nextClip: TimelineClip | undefined
): { ok: boolean; warning?: string } {
  const candidateEye = CAMERA_RIG_CATALOG[candidateRig].impliedEyeline;
  if (candidateEye === 'neutral') {
    return { ok: true };
  }

  if (
    prevClip &&
    prevClip.eyelineDirection !== 'neutral' &&
    prevClip.eyelineDirection !== candidateEye
  ) {
    return {
      ok: false,
      warning: `Crosses 180° axis from previous clip "${prevClip.title}" (${prevClip.eyelineDirection} → ${candidateEye}).`,
    };
  }

  if (
    nextClip &&
    nextClip.eyelineDirection !== 'neutral' &&
    nextClip.eyelineDirection !== candidateEye
  ) {
    return {
      ok: false,
      warning: `Reverses eyeline vector into following clip "${nextClip.title}" (${candidateEye} → ${nextClip.eyelineDirection}).`,
    };
  }

  return { ok: true };
}

/**
 * Deterministic ShotBench 8-Dimension Cinematography Simulator baseline.
 * Scores all 6 virtual cameras based on dramatic beat keywords, pacing, and adjacent continuity.
 */
export function evaluateSceneCamerasBaseline(
  clip: TimelineClip,
  prevClip?: TimelineClip,
  nextClip?: TimelineClip
): CameraCandidateEvaluation[] {
  const text = `${clip.title} ${clip.narration} ${clip.visualPrompt}`.toLowerCase();
  const isTensionBeat = /crack|short|fail|dendrite|bottleneck|risk|crisis|problem|fracture/.test(text);
  const isMicroDetail = /micro|atom|ceramic|wafer|crystal|interface|cell|lab/.test(text);
  const isScaleEstablishing = /grid|factory|horizon|world|mass|chassis|line|gigawatt|future/.test(text);

  const allRigs = Object.values(CAMERA_RIG_CATALOG);

  const evaluations = allRigs.map((rig): CameraCandidateEvaluation => {
    const continuity = check180DegreeContinuity(prevClip, rig.id, nextClip);

    let framing = 84;
    let anglePsych = 82;
    let focalFit = 83;
    let lightingContrast = 85;
    let depthSeparation = 84;
    let emotionalFit = 82;

    if (isTensionBeat) {
      if (rig.id === CameraRigId.IntimateCloseUp85) {
        anglePsych += 12;
        focalFit += 13;
        emotionalFit += 14;
      } else if (rig.id === CameraRigId.DutchTension28) {
        anglePsych += 11;
        emotionalFit += 10;
      }
    }

    if (isMicroDetail) {
      if (rig.id === CameraRigId.IntimateCloseUp85 || rig.id === CameraRigId.OverTheShoulder50) {
        focalFit += 11;
        depthSeparation += 12;
        framing += 9;
      }
    }

    if (isScaleEstablishing) {
      if (rig.id === CameraRigId.BirdsEye18 || rig.id === CameraRigId.LowAngleHero24) {
        framing += 12;
        anglePsych += 11;
        focalFit += 10;
      }
    }

    if (!isTensionBeat && !isScaleEstablishing && rig.id === CameraRigId.SlowPushIn35) {
      framing += 10;
      emotionalFit += 11;
      focalFit += 9;
    }

    // Avoid repeating the exact same camera focal length back-to-back (jump-cut guard)
    const jumpCutPenalty = prevClip && prevClip.cameraRig === rig.id ? 8 : 0;
    const continuityScore = continuity.ok ? 94 - jumpCutPenalty : 68;

    const clampScore = (n: number) => Math.min(99, Math.max(55, Math.round(n - jumpCutPenalty * 0.5)));

    const dimensions = [
      { dimension: 'Shot Size & Subject Weight', score: clampScore(framing) },
      { dimension: 'Rule-of-Thirds & Lead Room', score: clampScore(framing + 2) },
      { dimension: 'Camera Angle Psychology', score: clampScore(anglePsych) },
      { dimension: 'Focal Length Compression', score: clampScore(focalFit) },
      { dimension: 'Silhouette & Rim Contrast', score: clampScore(lightingContrast) },
      { dimension: 'Foreground-Background Depth', score: clampScore(depthSeparation) },
      { dimension: '180° Axis & Cut Continuity', score: continuityScore },
      { dimension: 'Narrative Beat Alignment', score: clampScore(emotionalFit) },
    ];

    const overallScore = Math.round(
      dimensions.reduce((sum, d) => sum + d.score, 0) / dimensions.length
    );

    const rationale = continuity.ok
      ? `${rig.label} delivers ${rig.psychologyTag.toLowerCase()} while preserving eyeline flow${
          prevClip && prevClip.cameraRig === rig.id ? ' (slight penalty for repeating prior lens).' : '.'
        }`
      : `${rig.label} scores well visually, but ${continuity.warning}`;

    return {
      rigId: rig.id,
      label: rig.label,
      focalLengthMm: rig.focalLengthMm,
      overallScore,
      continuityOk: continuity.ok,
      continuityWarning: continuity.warning,
      rationale,
      dimensions,
    };
  });

  return evaluations.sort((a, b) => b.overallScore - a.overallScore);
}

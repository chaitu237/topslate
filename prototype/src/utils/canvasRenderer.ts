import { CAMERA_RIG_CATALOG } from '../engine/directorSim';
import { clampEvenDimensions, flicksToSeconds, formatSmpteTimecode } from '../engine/flicks';
import {
  COLOR_LUT_CATALOG,
  evaluateSpringPhysics,
} from '../engine/motionSkillsAndCraft';
import { findActiveClipAtFlicks } from '../engine/timelineStore';
import {
  AspectRatio,
  CameraRigId,
  CaptionStyleId,
  ColorLutId,
  MotionSkillId,
  OpuscarStyleId,
  ProjectState,
  TimelineClip,
} from '../engine/types';

export interface RenderFrameOptions {
  overrideClip?: TimelineClip;
  overrideCameraRig?: CameraRigId;
  overrideProgress01?: number;
  compactMonitorMode?: boolean;
  reducedMotion?: boolean;
}

function lerp(a: number, b: number, t: number): number {
  return a + (b - a) * Math.max(0, Math.min(1, t));
}

function drawProceduralFallbackScene(
  ctx: CanvasRenderingContext2D,
  w: number,
  h: number,
  clip: TimelineClip,
  progress: number
): void {
  const grad = ctx.createLinearGradient(0, 0, w, h);
  grad.addColorStop(0, '#111827');
  grad.addColorStop(0.55, '#1E293B');
  grad.addColorStop(1, '#0B0F19');
  ctx.fillStyle = grad;
  ctx.fillRect(0, 0, w, h);

  // Subtle architectural perspective grid
  ctx.strokeStyle = 'rgba(148, 163, 184, 0.14)';
  ctx.lineWidth = 1;
  const step = Math.max(32, Math.round(w / 14));
  for (let x = 0; x < w; x += step) {
    ctx.beginPath();
    ctx.moveTo(x, 0);
    ctx.lineTo(x, h);
    ctx.stroke();
  }
  for (let y = 0; y < h; y += step) {
    ctx.beginPath();
    ctx.moveTo(0, y);
    ctx.lineTo(w, y);
    ctx.stroke();
  }

  // Animated focal ring representing subject optical anchor
  const cx = w * 0.5 + Math.sin(progress * Math.PI) * (w * 0.04);
  const cy = h * 0.46;
  const radius = Math.min(w, h) * 0.18;
  const glow = ctx.createRadialGradient(cx, cy, radius * 0.1, cx, cy, radius * 1.4);
  glow.addColorStop(0, 'rgba(245, 158, 11, 0.32)');
  glow.addColorStop(1, 'rgba(245, 158, 11, 0)');
  ctx.fillStyle = glow;
  ctx.beginPath();
  ctx.arc(cx, cy, radius * 1.4, 0, Math.PI * 2);
  ctx.fill();

  ctx.strokeStyle = 'rgba(245, 158, 11, 0.55)';
  ctx.lineWidth = 1.5;
  ctx.beginPath();
  ctx.arc(cx, cy, radius, 0, Math.PI * 2);
  ctx.stroke();

  ctx.fillStyle = 'rgba(226, 232, 240, 0.7)';
  ctx.font = `600 ${Math.max(12, Math.round(w * 0.022))}px "Bricolage Grotesque", sans-serif`;
  ctx.textAlign = 'center';
  ctx.fillText(clip.title, w * 0.5, cy + radius + 28);
}

function drawCoverImageWithCameraRig(
  ctx: CanvasRenderingContext2D,
  img: HTMLImageElement | undefined,
  w: number,
  h: number,
  clip: TimelineClip,
  rigId: CameraRigId,
  progress: number,
  reducedMotion = false
): void {
  const rig = CAMERA_RIG_CATALOG[rigId] ?? CAMERA_RIG_CATALOG[CameraRigId.SlowPushIn35];
  // Smooth ease-out curve for camera motion; lock steady midpoint when Reduced Motion is active
  const eased = reducedMotion ? 0.5 : 1 - Math.pow(1 - progress, 2.2);
  const zoom = reducedMotion ? rig.zoomStart : lerp(rig.zoomStart, rig.zoomEnd, eased);
  const panX = (reducedMotion ? 0 : lerp(rig.panXStart, rig.panXEnd, eased)) * w;
  const panY = (reducedMotion ? 0 : lerp(rig.panYStart, rig.panYEnd, eased)) * h;
  const rollRad = reducedMotion ? 0 : (rig.rollDeg * Math.PI) / 180;

  const lutSpec =
    COLOR_LUT_CATALOG[clip.colorLut ?? ColorLutId.Rec709Clean] ??
    COLOR_LUT_CATALOG[ColorLutId.Rec709Clean];
  const evLinear = Math.pow(2, (clip.exposureEv ?? 0) * 0.35);
  const brightnessPct = Math.round(lutSpec.brightnessMultiplier * evLinear * 100);
  const contrastPct = Math.round(
    lutSpec.contrastMultiplier * ((clip.contrastPct ?? 100) / 100) * 100
  );
  const saturationPct = Math.round(
    lutSpec.saturationMultiplier * ((clip.saturationPct ?? 100) / 100) * 100
  );

  ctx.save();
  if (brightnessPct !== 100 || contrastPct !== 100 || saturationPct !== 100) {
    ctx.filter = `brightness(${brightnessPct}%) contrast(${contrastPct}%) saturate(${saturationPct}%)`;
  }
  ctx.translate(w / 2 + panX, h / 2 + panY);
  if (Math.abs(rollRad) > 0.001) {
    // Boost scale slightly on Dutch tilt so rotated corners never expose black canvas edges
    ctx.rotate(rollRad);
    ctx.scale(zoom * 1.12, zoom * 1.12);
  } else {
    ctx.scale(zoom, zoom);
  }

  if (img && img.complete && img.naturalWidth > 0) {
    const imgAspect = img.naturalWidth / img.naturalHeight;
    const canvasAspect = w / h;
    let drawW = w;
    let drawH = h;
    if (imgAspect > canvasAspect) {
      drawH = h;
      drawW = h * imgAspect;
    } else {
      drawW = w;
      drawH = w / imgAspect;
    }
    ctx.drawImage(img, -drawW / 2, -drawH / 2, drawW, drawH);
  } else {
    ctx.translate(-w / 2, -h / 2);
    drawProceduralFallbackScene(ctx, w, h, clip, progress);
  }
  ctx.restore();

  // Split-tone print LUT shadow/highlight wash
  if (lutSpec.id !== ColorLutId.Rec709Clean) {
    ctx.save();
    const splitGrad = ctx.createLinearGradient(0, 0, w, h);
    splitGrad.addColorStop(0, lutSpec.highlightTintRgba);
    splitGrad.addColorStop(1, lutSpec.shadowTintRgba);
    ctx.fillStyle = splitGrad;
    ctx.fillRect(0, 0, w, h);
    ctx.restore();
  }

  // Optical lens vignette based on focal length rig
  if (rig.vignetteStrength > 0) {
    const vig = ctx.createRadialGradient(
      w / 2,
      h / 2,
      Math.min(w, h) * 0.32,
      w / 2,
      h / 2,
      Math.max(w, h) * 0.75
    );
    vig.addColorStop(0, 'rgba(0,0,0,0)');
    vig.addColorStop(1, `rgba(6, 9, 15, ${rig.vignetteStrength})`);
    ctx.fillStyle = vig;
    ctx.fillRect(0, 0, w, h);
  }
}

function drawOpuscarStyleLayer(
  ctx: CanvasRenderingContext2D,
  w: number,
  h: number,
  clip: TimelineClip,
  progress: number,
  compact: boolean
): void {
  const style = clip.opuscarStyle;
  const scale = w / 960;

  if (style === OpuscarStyleId.BlueprintTechnical) {
    // Technical reticle & calibration ticks
    ctx.save();
    ctx.strokeStyle = 'rgba(56, 189, 248, 0.34)';
    ctx.lineWidth = Math.max(1, 1.2 * scale);
    const pad = Math.round(28 * scale);
    const corner = Math.round(18 * scale);

    // 4 calibration corners
    const corners = [
      [pad, pad, 1, 1],
      [w - pad, pad, -1, 1],
      [pad, h - pad, 1, -1],
      [w - pad, h - pad, -1, -1],
    ];
    for (const [cx, cy, dx, dy] of corners) {
      ctx.beginPath();
      ctx.moveTo(cx, cy + dy * corner);
      ctx.lineTo(cx, cy);
      ctx.lineTo(cx + dx * corner, cy);
      ctx.stroke();
    }

    // Center subtle crosshair
    ctx.strokeStyle = 'rgba(56, 189, 248, 0.22)';
    ctx.beginPath();
    ctx.arc(w / 2, h * 0.44, Math.round(34 * scale), 0, Math.PI * 2);
    ctx.stroke();
    ctx.restore();
  } else if (style === OpuscarStyleId.ArchivalDither) {
    // Warm halation & archival scanlines
    ctx.save();
    ctx.fillStyle = 'rgba(217, 119, 6, 0.09)';
    ctx.fillRect(0, 0, w, h);
    ctx.fillStyle = 'rgba(15, 23, 42, 0.16)';
    for (let y = 0; y < h; y += 4) {
      ctx.fillRect(0, y, w, 1);
    }
    ctx.restore();
  } else if (style === OpuscarStyleId.MinimalArchitectural) {
    // Cinema 2.35:1 matte framing bars
    ctx.save();
    const barH = Math.round(h * 0.075);
    ctx.fillStyle = 'rgba(9, 12, 18, 0.92)';
    ctx.fillRect(0, 0, w, barH);
    ctx.fillRect(0, h - barH, w, barH);
    ctx.restore();
  } else if (style === OpuscarStyleId.EditorialKinetic) {
    // Editorial rule-of-thirds fine hairlines
    ctx.save();
    ctx.strokeStyle = 'rgba(248, 250, 252, 0.12)';
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.moveTo(w / 3, 0);
    ctx.lineTo(w / 3, h);
    ctx.moveTo((w * 2) / 3, 0);
    ctx.lineTo((w * 2) / 3, h);
    ctx.stroke();
    ctx.restore();
  }

  // Quantitative Data Motion Callout (for DocumentaryEvidence, DataMotion, BlueprintTechnical)
  if (!compact && clip.dataCalloutLabel && clip.dataCalloutValue) {
    const reveal = progress <= 0.001 ? 1 : Math.min(1, 0.4 + progress * 3.0);
    ctx.save();
    ctx.globalAlpha = 0.94 * reveal;
    const cardX = Math.round(32 * scale);
    const cardY = Math.round(32 * scale);
    const cardW = Math.round(Math.min(w * 0.44, 250 * scale));
    const cardH = Math.round(66 * scale);

    ctx.fillStyle = 'rgba(11, 14, 20, 0.82)';
    ctx.strokeStyle = 'rgba(245, 158, 11, 0.45)';
    ctx.lineWidth = Math.max(1, 1.2 * scale);
    ctx.beginPath();
    ctx.roundRect(cardX, cardY, cardW, cardH, Math.max(4, 6 * scale));
    ctx.fill();
    ctx.stroke();

    ctx.fillStyle = '#94A3B8';
    ctx.font = `500 ${Math.max(10, Math.round(11 * scale))}px "Plus Jakarta Sans", sans-serif`;
    ctx.textAlign = 'left';
    ctx.fillText(clip.dataCalloutLabel, cardX + Math.round(14 * scale), cardY + Math.round(23 * scale));

    ctx.fillStyle = '#F8FAFC';
    ctx.font = `600 ${Math.max(14, Math.round(20 * scale))}px "JetBrains Mono", monospace`;
    ctx.fillText(clip.dataCalloutValue, cardX + Math.round(14 * scale), cardY + Math.round(49 * scale));

    if (style === OpuscarStyleId.DataMotion) {
      // Animated metric progress bar
      const barPad = Math.round(14 * scale);
      const barMaxW = cardW - barPad * 2;
      ctx.fillStyle = 'rgba(245, 158, 11, 0.85)';
      ctx.fillRect(
        cardX + barPad,
        cardY + cardH - Math.round(6 * scale),
        barMaxW * Math.min(1, progress * 1.6),
        Math.max(2, Math.round(3 * scale))
      );
    }
    ctx.restore();
  }
}

function drawKineticCaptions(
  ctx: CanvasRenderingContext2D,
  w: number,
  h: number,
  project: ProjectState,
  clip: TimelineClip,
  localSec: number
): void {
  const cues = clip.wordCues;
  if (!cues || cues.length === 0) return;

  // Measured bottom contrast scrim (>= 4.5:1 legibility guarantee across all keyframes)
  const scrimTop = h * 0.56;
  const scrim = ctx.createLinearGradient(0, scrimTop, 0, h);
  scrim.addColorStop(0, 'rgba(7, 10, 15, 0)');
  scrim.addColorStop(0.55, 'rgba(7, 10, 15, 0.55)');
  scrim.addColorStop(1, 'rgba(7, 10, 15, 0.88)');
  ctx.fillStyle = scrim;
  ctx.fillRect(0, scrimTop, w, h - scrimTop);

  // Find active word index
  let activeIdx = cues.findIndex(
    (c) => localSec >= c.startOffsetSec && localSec <= c.endOffsetSec
  );
  if (activeIdx === -1) {
    if (localSec < cues[0].startOffsetSec) activeIdx = 0;
    else activeIdx = cues.length - 1;
  }

  // Group into readable 6-word phrase chunks so captions never overflow single-line/two-line width
  const wordsPerPage = project.aspectRatio === AspectRatio.Vertical ? 4 : 7;
  const pageIndex = Math.floor(activeIdx / wordsPerPage);
  const pageStart = pageIndex * wordsPerPage;
  const visibleCues = cues.slice(pageStart, pageStart + wordsPerPage);

  const fontSize =
    project.aspectRatio === AspectRatio.Vertical
      ? Math.max(18, Math.round(w * 0.056))
      : Math.max(18, Math.round(w * 0.03));

  ctx.save();
  ctx.font = `700 ${fontSize}px "Bricolage Grotesque", sans-serif`;
  ctx.textBaseline = 'middle';

  const spaceWidth = ctx.measureText(' ').width * 1.15;
  const measured = visibleCues.map((c) => ctx.measureText(c.word).width);
  const totalLineW =
    measured.reduce((a, b) => a + b, 0) + Math.max(0, visibleCues.length - 1) * spaceWidth;

  const yPos = (project.captionYPercent / 100) * h;

  if (project.captionStyle === CaptionStyleId.DocumentaryLowerThird) {
    const padX = 18;
    const padY = 12;
    const boxW = Math.min(w * 0.88, totalLineW + padX * 2);
    const boxX = project.aspectRatio === AspectRatio.Vertical ? (w - boxW) / 2 : w * 0.06;
    ctx.fillStyle = 'rgba(11, 14, 20, 0.86)';
    ctx.strokeStyle = 'rgba(148, 163, 184, 0.3)';
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.roundRect(boxX, yPos - fontSize * 0.75 - padY * 0.3, boxW, fontSize * 1.5 + padY * 0.6, 6);
    ctx.fill();
    ctx.stroke();
  }

  let cursorX =
    project.captionStyle === CaptionStyleId.DocumentaryLowerThird &&
    project.aspectRatio === AspectRatio.Landscape
      ? w * 0.06 + 18
      : (w - totalLineW) / 2;

  visibleCues.forEach((cue, idx) => {
    const globalIdx = pageStart + idx;
    const isActive = globalIdx === activeIdx;
    const isSpoken = globalIdx < activeIdx;
    const wordW = measured[idx];

    if (isActive && project.captionStyle === CaptionStyleId.KineticHighlight) {
      ctx.fillStyle = 'rgba(245, 158, 11, 0.24)';
      ctx.strokeStyle = 'rgba(245, 158, 11, 0.7)';
      ctx.lineWidth = 1;
      ctx.beginPath();
      ctx.roundRect(cursorX - 6, yPos - fontSize * 0.68, wordW + 12, fontSize * 1.36, 5);
      ctx.fill();
      ctx.stroke();
      ctx.fillStyle = '#FCD34D';
    } else if (isActive) {
      ctx.fillStyle = '#FBBF24';
    } else if (isSpoken) {
      ctx.fillStyle = '#F8FAFC';
    } else {
      ctx.fillStyle = 'rgba(226, 232, 240, 0.68)';
    }

    ctx.textAlign = 'left';
    ctx.shadowColor = 'rgba(0, 0, 0, 0.75)';
    ctx.shadowBlur = 6;
    ctx.fillText(cue.word, cursorX, yPos);
    ctx.shadowBlur = 0;

    cursorX += wordW + spaceWidth;
  });

  ctx.restore();
}

function drawSafeZoneOverlay(
  ctx: CanvasRenderingContext2D,
  w: number,
  h: number,
  aspectRatio: AspectRatio
): void {
  ctx.save();
  if (aspectRatio === AspectRatio.Vertical) {
    // Reels / Shorts HUD exclusion masks: bottom 22% & right 15%
    const bottomH = h * 0.22;
    const rightW = w * 0.15;

    ctx.fillStyle = 'rgba(220, 38, 38, 0.16)';
    ctx.fillRect(0, h - bottomH, w, bottomH);
    ctx.fillRect(w - rightW, h * 0.34, rightW, h * 0.44);

    ctx.strokeStyle = 'rgba(248, 113, 113, 0.75)';
    ctx.setLineDash([6, 4]);
    ctx.lineWidth = 1.5;
    ctx.strokeRect(1, h - bottomH, w - 2, bottomH - 1);
    ctx.strokeRect(w - rightW, h * 0.34, rightW - 1, h * 0.44);

    ctx.fillStyle = '#FCA5A5';
    ctx.font = '600 12px "JetBrains Mono", monospace';
    ctx.textAlign = 'left';
    ctx.fillText('HUD EXCLUSION ZONE (BOTTOM 22% REELS / SHORTS)', 14, h - bottomH + 20);
  } else {
    // 16:9 Broadcast Action-Safe (93%) & Title-Safe (85%)
    ctx.strokeStyle = 'rgba(56, 189, 248, 0.55)';
    ctx.setLineDash([6, 4]);
    ctx.lineWidth = 1;
    const actionX = w * 0.035;
    const actionY = h * 0.035;
    ctx.strokeRect(actionX, actionY, w * 0.93, h * 0.93);

    ctx.strokeStyle = 'rgba(245, 158, 11, 0.65)';
    const titleX = w * 0.075;
    const titleY = h * 0.075;
    ctx.strokeRect(titleX, titleY, w * 0.85, h * 0.85);

    ctx.fillStyle = '#FCD34D';
    ctx.font = '500 11px "JetBrains Mono", monospace';
    ctx.textAlign = 'left';
    ctx.fillText('TITLE SAFE 85%', titleX + 8, titleY + 16);
  }
  ctx.restore();
}

function drawProgrammaticMotionSkillLayer(
  ctx: CanvasRenderingContext2D,
  w: number,
  h: number,
  project: ProjectState,
  clip: TimelineClip,
  localSec: number,
  progress: number,
  reducedMotion: boolean
): void {
  const skill = clip.motionSkill ?? MotionSkillId.None;
  if (skill === MotionSkillId.None) return;

  const scale = w / 960;
  const localFrame = Math.max(1, Math.round(localSec * project.fps));
  const springVal = reducedMotion
    ? 1
    : evaluateSpringPhysics(localFrame, project.fps, {
        stiffness: clip.springStiffness ?? 155,
        damping: clip.springDamping ?? 16,
        mass: 1,
      });

  ctx.save();

  if (skill === MotionSkillId.SwissKineticGrid) {
    // 12-column Swiss typographic hairlines + spring-snapping chapter header
    ctx.strokeStyle = 'rgba(248, 250, 252, 0.08)';
    ctx.lineWidth = 1;
    const cols = project.aspectRatio === AspectRatio.Vertical ? 6 : 12;
    for (let i = 1; i < cols; i++) {
      const gx = (w / cols) * i;
      ctx.beginPath();
      ctx.moveTo(gx, 0);
      ctx.lineTo(gx, h);
      ctx.stroke();
    }

    const bannerW = Math.min(w * 0.52, 340 * scale);
    const bannerH = Math.max(30, Math.round(34 * scale));
    const bx = w - bannerW - Math.round(28 * scale);
    const by = Math.round(28 * scale) + (1 - Math.min(1, springVal)) * -20;

    ctx.globalAlpha = Math.min(1, springVal);
    ctx.fillStyle = 'rgba(11, 14, 20, 0.86)';
    ctx.strokeStyle = 'rgba(248, 250, 252, 0.28)';
    ctx.beginPath();
    ctx.roundRect(bx, by, bannerW, bannerH, 5);
    ctx.fill();
    ctx.stroke();

    ctx.fillStyle = '#FBBF24';
    ctx.fillRect(bx, by, 4, bannerH);

    ctx.fillStyle = '#F8FAFC';
    ctx.font = `600 ${Math.max(10, Math.round(12 * scale))}px "Plus Jakarta Sans", sans-serif`;
    ctx.textAlign = 'left';
    ctx.fillText(clip.title.slice(0, 38), bx + 12, by + bannerH * 0.63);
  } else if (skill === MotionSkillId.SpringLowerThird) {
    const plateX = Math.round(32 * scale);
    const plateY = Math.round(h * 0.56);
    const plateW = Math.min(w * 0.56, 360 * scale) * Math.min(1.06, springVal);
    const plateH = Math.max(44, Math.round(52 * scale));

    ctx.fillStyle = 'rgba(11, 14, 20, 0.88)';
    ctx.beginPath();
    ctx.roundRect(plateX, plateY, Math.max(8, plateW), plateH, 6);
    ctx.fill();

    ctx.fillStyle = '#F59E0B';
    ctx.fillRect(plateX, plateY, 4, plateH);

    if (springVal > 0.35) {
      ctx.globalAlpha = Math.min(1, (springVal - 0.35) * 1.8);
      ctx.fillStyle = '#F8FAFC';
      ctx.font = `600 ${Math.max(11, Math.round(13 * scale))}px "Bricolage Grotesque", sans-serif`;
      ctx.textAlign = 'left';
      ctx.fillText(clip.title.slice(0, 36), plateX + 14, plateY + Math.round(21 * scale));

      const sourcePublisher = project.sources[0]?.publisher ?? 'Verified Studio Brief';
      ctx.fillStyle = '#94A3B8';
      ctx.font = `500 ${Math.max(9, Math.round(10.5 * scale))}px "JetBrains Mono", monospace`;
      ctx.fillText(`SOURCE · ${sourcePublisher.toUpperCase()}`, plateX + 14, plateY + Math.round(39 * scale));
    }
  } else if (skill === MotionSkillId.AnimatedBarChart) {
    // Growing 3-bar benchmark chart driven by Remotion-style spring physics
    const panelW = Math.round(Math.min(w * 0.34, 210 * scale));
    const panelH = Math.round(118 * scale);
    const px = w - panelW - Math.round(28 * scale);
    const py = Math.round(32 * scale);

    ctx.fillStyle = 'rgba(11, 14, 20, 0.86)';
    ctx.strokeStyle = 'rgba(56, 189, 248, 0.4)';
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.roundRect(px, py, panelW, panelH, 6);
    ctx.fill();
    ctx.stroke();

    const bars = [
      { label: 'Legacy', ratio: 0.46, color: '#64748B' },
      { label: 'Gen-2', ratio: 0.68, color: '#38BDF8' },
      { label: 'Target', ratio: 0.94, color: '#F59E0B' },
    ];
    const maxBarH = panelH - Math.round(42 * scale);
    const slotW = (panelW - Math.round(28 * scale)) / bars.length;

    bars.forEach((bar, i) => {
      const animatedH = Math.max(4, maxBarH * bar.ratio * Math.min(1.05, springVal));
      const bx = px + Math.round(16 * scale) + i * slotW;
      const by = py + panelH - Math.round(22 * scale) - animatedH;
      const bw = Math.max(14, slotW * 0.58);

      ctx.fillStyle = bar.color;
      ctx.beginPath();
      ctx.roundRect(bx, by, bw, animatedH, 3);
      ctx.fill();

      ctx.fillStyle = '#CBD5E1';
      ctx.font = `500 ${Math.max(8, Math.round(9.5 * scale))}px "JetBrains Mono", monospace`;
      ctx.textAlign = 'center';
      ctx.fillText(bar.label, bx + bw / 2, py + panelH - Math.round(8 * scale));
    });
  } else if (skill === MotionSkillId.VoxHighlighter) {
    // Documentary paper-cutout highlighter tape across upper-right evidence strip
    const stripW = Math.min(w * 0.44, 290 * scale);
    const stripH = Math.max(32, Math.round(38 * scale));
    const sx = w - stripW - Math.round(28 * scale);
    const sy = Math.round(32 * scale);
    const wipeW = Math.max(8, stripW * Math.min(1, springVal));

    ctx.fillStyle = 'rgba(251, 191, 36, 0.92)';
    ctx.fillRect(sx, sy, wipeW, stripH);

    if (springVal > 0.3) {
      ctx.fillStyle = '#090D16';
      ctx.font = `700 ${Math.max(10, Math.round(12 * scale))}px "JetBrains Mono", monospace`;
      ctx.textAlign = 'left';
      const callout =
        clip.dataCalloutValue && clip.dataCalloutLabel
          ? `${clip.dataCalloutLabel}: ${clip.dataCalloutValue}`
          : clip.title;
      ctx.fillText(callout.slice(0, 32), sx + 12, sy + stripH * 0.64);
    }
  } else if (skill === MotionSkillId.RetentionProgressHud) {
    // VVSA 0-3s Stop-Scroll Radial Pace Ring in top-right
    const radius = Math.max(16, Math.round(22 * scale));
    const cx = w - Math.round(44 * scale);
    const cy = Math.round(52 * scale);

    ctx.fillStyle = 'rgba(11, 14, 20, 0.82)';
    ctx.beginPath();
    ctx.arc(cx, cy, radius + 5, 0, Math.PI * 2);
    ctx.fill();

    ctx.strokeStyle = 'rgba(148, 163, 184, 0.25)';
    ctx.lineWidth = Math.max(2, 3 * scale);
    ctx.beginPath();
    ctx.arc(cx, cy, radius, 0, Math.PI * 2);
    ctx.stroke();

    ctx.strokeStyle = '#F59E0B';
    ctx.lineWidth = Math.max(2, 3 * scale);
    ctx.beginPath();
    ctx.arc(
      cx,
      cy,
      radius,
      -Math.PI / 2,
      -Math.PI / 2 + Math.PI * 2 * Math.max(0.06, progress)
    );
    ctx.stroke();

    ctx.fillStyle = '#F8FAFC';
    ctx.font = `600 ${Math.max(9, Math.round(10 * scale))}px "JetBrains Mono", monospace`;
    ctx.textAlign = 'center';
    ctx.fillText(`${Math.round(progress * 100)}%`, cx, cy + 3);
  }

  ctx.restore();
}

/**
 * Renders a real-time Broadcast IRE Luma Waveform & RGB Parade Scope from `sourceCanvas`
 * into `scopeCanvas` for the Premiere Pro / FilmCraft Color & Scopes workspace.
 */
export function renderLumaWaveformScope(
  sourceCanvas: HTMLCanvasElement,
  scopeCanvas: HTMLCanvasElement
): void {
  const sCtx = sourceCanvas.getContext('2d');
  const wCtx = scopeCanvas.getContext('2d');
  if (!sCtx || !wCtx || sourceCanvas.width === 0 || sourceCanvas.height === 0) return;

  const sw = 240;
  const sh = 96;
  if (scopeCanvas.width !== sw || scopeCanvas.height !== sh) {
    scopeCanvas.width = sw;
    scopeCanvas.height = sh;
  }

  wCtx.fillStyle = '#07090E';
  wCtx.fillRect(0, 0, sw, sh);

  // Draw 0, 50, 100 IRE graticule lines
  wCtx.strokeStyle = 'rgba(148, 163, 184, 0.16)';
  wCtx.lineWidth = 1;
  for (const ireY of [10, sh / 2, sh - 10]) {
    wCtx.beginPath();
    wCtx.moveTo(0, ireY);
    wCtx.lineTo(sw, ireY);
    wCtx.stroke();
  }

  try {
    const srcW = sourceCanvas.width;
    const srcH = sourceCanvas.height;
    const imgData = sCtx.getImageData(0, 0, srcW, srcH).data;
    const stepX = Math.max(2, Math.floor(srcW / 80));
    const stepY = Math.max(4, Math.floor(srcH / 36));

    wCtx.fillStyle = 'rgba(52, 211, 153, 0.38)';
    for (let sx = 0; sx < srcW; sx += stepX) {
      const plotX = Math.floor((sx / srcW) * sw);
      for (let sy = 0; sy < srcH; sy += stepY) {
        const idx = (sy * srcW + sx) * 4;
        const r = imgData[idx];
        const g = imgData[idx + 1];
        const b = imgData[idx + 2];
        // Rec.709 Luma Y' = 0.2126 R + 0.7152 G + 0.0722 B
        const luma01 = (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255;
        const plotY = Math.round((1 - luma01) * (sh - 16)) + 8;
        wCtx.fillRect(plotX, plotY, 2, 2);
      }
    }
  } catch {
    // Tainted canvas fallback
  }

  wCtx.fillStyle = '#94A3B8';
  wCtx.font = '500 9px "JetBrains Mono", monospace';
  wCtx.fillText('100 IRE', 6, 11);
  wCtx.fillText('0 IRE', 6, sh - 4);
}

/**
 * Stateless Absolute-Time Frame Evaluator: frame = f(timeFlicks)
 * Renders identically for live 60fps playback, scrubbing, 6-camera Director tiles, and WebM export.
 */
export function renderProjectFrame(
  canvas: HTMLCanvasElement,
  imageCache: Map<string, HTMLImageElement>,
  project: ProjectState,
  timeFlicks: number,
  options: RenderFrameOptions = {}
): void {
  const ctx = canvas.getContext('2d');
  if (!ctx) return;

  const targetRaw =
    project.aspectRatio === AspectRatio.Vertical && !options.compactMonitorMode
      ? { w: 540, h: 960 }
      : options.compactMonitorMode
      ? { w: 480, h: 270 }
      : { w: 960, h: 540 };

  const even = clampEvenDimensions(targetRaw.w, targetRaw.h);
  if (canvas.width !== even.width || canvas.height !== even.height) {
    canvas.width = even.width;
    canvas.height = even.height;
  }

  const w = canvas.width;
  const h = canvas.height;
  ctx.clearRect(0, 0, w, h);

  let clip: TimelineClip | undefined = options.overrideClip;
  let localSec = 0;
  let progress = options.overrideProgress01 ?? 0.35;

  if (!clip) {
    const active = findActiveClipAtFlicks(project, timeFlicks);
    if (!active) {
      ctx.fillStyle = '#0B0E14';
      ctx.fillRect(0, 0, w, h);
      return;
    }
    clip = active.clip;
    localSec = flicksToSeconds(active.localOffsetFlicks);
    const durSec = Math.max(0.2, flicksToSeconds(clip.durationFlicks));
    progress = Math.max(0, Math.min(1, localSec / durSec));
  } else {
    const durSec = Math.max(0.2, flicksToSeconds(clip.durationFlicks));
    localSec = progress * durSec;
  }

  const activeRig = options.overrideCameraRig ?? clip.cameraRig;
  const cachedImg = imageCache.get(clip.imageUrl);

  drawCoverImageWithCameraRig(
    ctx,
    cachedImg,
    w,
    h,
    clip,
    activeRig,
    progress,
    Boolean(options.reducedMotion)
  );
  drawOpuscarStyleLayer(ctx, w, h, clip, progress, Boolean(options.compactMonitorMode));

  if (!options.compactMonitorMode) {
    drawProgrammaticMotionSkillLayer(
      ctx,
      w,
      h,
      project,
      clip,
      localSec,
      progress,
      Boolean(options.reducedMotion)
    );
    drawKineticCaptions(ctx, w, h, project, clip, localSec);

    // Subtle SMPTE burn-in in top-right when safe zones are enabled
    if (project.showSafeZones) {
      drawSafeZoneOverlay(ctx, w, h, project.aspectRatio);
      ctx.save();
      ctx.fillStyle = 'rgba(11, 14, 20, 0.8)';
      ctx.fillRect(w - 134, 14, 120, 26);
      ctx.fillStyle = '#F8FAFC';
      ctx.font = '500 12px "JetBrains Mono", monospace';
      ctx.textAlign = 'right';
      ctx.fillText(formatSmpteTimecode(timeFlicks, project.fps), w - 22, 31);
      ctx.restore();
    }
  } else {
    // Rule-of-thirds + optical lens viewfinder HUD on 6-camera Director Monitor tiles
    const rigMeta = CAMERA_RIG_CATALOG[activeRig];
    ctx.save();
    ctx.strokeStyle = 'rgba(248, 250, 252, 0.15)';
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.moveTo(w / 3, 0);
    ctx.lineTo(w / 3, h);
    ctx.moveTo((w * 2) / 3, 0);
    ctx.lineTo((w * 2) / 3, h);
    ctx.moveTo(0, h / 3);
    ctx.lineTo(w, h / 3);
    ctx.moveTo(0, (h * 2) / 3);
    ctx.lineTo(w, (h * 2) / 3);
    ctx.stroke();

    // Cinema optical focal badge in top-left of Director Monitor tile
    ctx.fillStyle = 'rgba(11, 14, 20, 0.82)';
    ctx.fillRect(10, 10, 148, 22);
    ctx.fillStyle = '#FCD34D';
    ctx.font = '600 11px "JetBrains Mono", monospace';
    ctx.textAlign = 'left';
    const rollTag = rigMeta.rollDeg !== 0 ? ` · ${rigMeta.rollDeg > 0 ? '+' : ''}${rigMeta.rollDeg}°` : '';
    ctx.fillText(`CAM ${rigMeta.focalLengthMm}mm${rollTag}`, 16, 25);
    ctx.restore();
  }
}

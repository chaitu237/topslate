import { flicksToSeconds } from '../engine/flicks';
import { TRANSITION_SFX_CATALOG } from '../engine/motionSkillsAndCraft';
import { getTotalDurationFlicks } from '../engine/timelineStore';
import { ProjectState, TransitionSfxId } from '../engine/types';
import { renderProjectFrame } from './canvasRenderer';

function dbToLinear(db: number): number {
  return Math.pow(10, db / 20);
}

/**
 * Web Audio API Studio Mixer:
 * - Fixed 48,000 Hz audio graph with procedural documentary ambient synth underscore
 * - Automatic sidechain ducking (lowers BGM by autoDuckDb whenever clip narration is active)
 * - Plays real synthesized WAV voiceover clips in sync with timeline playback
 */
export class StudioAudioController {
  private ctx: AudioContext | null = null;
  private bgmGain: GainNode | null = null;
  private oscA: OscillatorNode | null = null;
  private oscB: OscillatorNode | null = null;
  private activeVoiceEl: HTMLAudioElement | null = null;
  private customScoreEl: HTMLAudioElement | null = null;
  private activeClipId: string | null = null;

  public startPlayback(project: ProjectState): void {
    if (typeof window === 'undefined') return;
    const AudioCtx = window.AudioContext || (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
    if (!AudioCtx) return;

    if (!this.ctx) {
      this.ctx = new AudioCtx({ sampleRate: 48000 });
    }
    if (this.ctx.state === 'suspended') {
      void this.ctx.resume();
    }

    this.stopBgmNodes();

    if (project.audioMix.bgmEnabled) {
      if (project.audioMix.customScoreDataUrl) {
        const scoreAudio = new Audio(project.audioMix.customScoreDataUrl);
        scoreAudio.loop = true;
        const baseVol = dbToLinear(project.audioMix.bgmGainDb + project.audioMix.autoDuckDb);
        scoreAudio.volume = Math.max(0.05, Math.min(0.65, baseVol));
        void scoreAudio.play().catch(() => {
          // Autoplay policy fallback
        });
        this.customScoreEl = scoreAudio;
        return;
      }

      const filter = this.ctx.createBiquadFilter();
      filter.type = 'lowpass';
      filter.frequency.value = 340;

      const gain = this.ctx.createGain();
      const baseLinear = dbToLinear(project.audioMix.bgmGainDb + project.audioMix.autoDuckDb);
      gain.gain.setValueAtTime(Math.min(0.25, baseLinear), this.ctx.currentTime);

      // Warm fifth ambient drone (D2 + A2)
      const oscA = this.ctx.createOscillator();
      oscA.type = 'triangle';
      oscA.frequency.value = 73.42;

      const oscB = this.ctx.createOscillator();
      oscB.type = 'sine';
      oscB.frequency.value = 110.0;

      oscA.connect(filter);
      oscB.connect(filter);
      filter.connect(gain);
      gain.connect(this.ctx.destination);

      oscA.start();
      oscB.start();

      this.oscA = oscA;
      this.oscB = oscB;
      this.bgmGain = gain;
    }
  }

  public syncClipVoiceover(
    project: ProjectState,
    clipId: string,
    voiceDataUrl: string | undefined,
    localOffsetSec: number
  ): void {
    const hasNarration = Boolean(voiceDataUrl);
    const targetDb = hasNarration
      ? project.audioMix.bgmGainDb + project.audioMix.autoDuckDb
      : project.audioMix.bgmGainDb;

    if (this.customScoreEl) {
      this.customScoreEl.volume = Math.max(0.05, Math.min(0.7, dbToLinear(targetDb)));
    }
    if (this.bgmGain && this.ctx) {
      this.bgmGain.gain.setTargetAtTime(
        Math.min(0.3, dbToLinear(targetDb)),
        this.ctx.currentTime,
        0.06
      );
    }

    if (this.activeClipId === clipId) return;
    this.stopVoiceElement();
    this.activeClipId = clipId;

    const matchedClip = project.clips.find((c) => c.id === clipId);
    if (matchedClip?.transitionSfx && matchedClip.transitionSfx !== TransitionSfxId.None) {
      playProceduralSfxCue(matchedClip.transitionSfx, this.ctx);
    }

    if (voiceDataUrl) {
      const audio = new Audio(voiceDataUrl);
      audio.volume = Math.max(0, Math.min(1, dbToLinear(project.audioMix.voiceGainDb)));
      audio.currentTime = Math.max(0, localOffsetSec);
      void audio.play().catch(() => {
        // Autoplay policy or aborted transition
      });
      this.activeVoiceEl = audio;
    }
  }

  public stopAll(): void {
    this.stopVoiceElement();
    this.stopBgmNodes();
    this.activeClipId = null;
  }

  private stopVoiceElement(): void {
    if (this.activeVoiceEl) {
      this.activeVoiceEl.pause();
      this.activeVoiceEl.src = '';
      this.activeVoiceEl = null;
    }
  }

  private stopBgmNodes(): void {
    if (this.customScoreEl) {
      this.customScoreEl.pause();
      this.customScoreEl.src = '';
      this.customScoreEl = null;
    }
    try {
      this.oscA?.stop();
      this.oscB?.stop();
    } catch {
      // Already stopped
    }
    this.oscA = null;
    this.oscB = null;
    this.bgmGain = null;
  }
}

let sharedPreviewCtx: AudioContext | null = null;

/**
 * Synthesizes clean 48kHz SoundCraft transition Foley/SFX (`CinemaWhoosh`, `SubDrop`, `AnalogTick`, `WarmRiser`)
 * using Web Audio oscillators & envelope shaping — zero external audio file dependencies.
 */
export function playProceduralSfxCue(
  sfxId: TransitionSfxId,
  existingCtx?: AudioContext | null
): void {
  if (typeof window === 'undefined' || sfxId === TransitionSfxId.None) return;
  const spec = TRANSITION_SFX_CATALOG[sfxId];
  if (!spec || spec.durationMs <= 0) return;

  const AudioCtx =
    window.AudioContext ||
    (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
  if (!AudioCtx) return;

  const ctx = existingCtx ?? (sharedPreviewCtx || (sharedPreviewCtx = new AudioCtx({ sampleRate: 48000 })));
  if (ctx.state === 'suspended') {
    void ctx.resume();
  }

  const now = ctx.currentTime;
  const durSec = spec.durationMs / 1000;
  const osc = ctx.createOscillator();
  const gain = ctx.createGain();

  osc.type = sfxId === TransitionSfxId.WarmRiser ? 'triangle' : 'sine';
  osc.frequency.setValueAtTime(Math.max(24, spec.freqStartHz), now);
  osc.frequency.exponentialRampToValueAtTime(Math.max(24, spec.freqEndHz), now + durSec);

  gain.gain.setValueAtTime(0.001, now);
  gain.gain.linearRampToValueAtTime(0.18, now + Math.min(0.03, durSec * 0.25));
  gain.gain.exponentialRampToValueAtTime(0.001, now + durSec);

  osc.connect(gain);
  gain.connect(ctx.destination);
  osc.start(now);
  osc.stop(now + durSec + 0.02);
}

/**
 * Exports a real downloadable .webm video from the stateless render(t) canvas engine.
 */
export async function exportTimelineToWebm(
  project: ProjectState,
  imageCache: Map<string, HTMLImageElement>,
  onProgress: (pct: number) => void
): Promise<Blob> {
  const offscreen = document.createElement('canvas');
  const fps = 24;
  const totalFlicks = getTotalDurationFlicks(project);
  const totalSec = Math.min(12, Math.max(2, flicksToSeconds(totalFlicks)));
  const totalFrames = Math.ceil(totalSec * fps);

  renderProjectFrame(offscreen, imageCache, project, 0);

  const stream = offscreen.captureStream(fps);
  const mimeCandidates = [
    'video/webm;codecs=vp9',
    'video/webm;codecs=vp8',
    'video/webm',
  ];
  const supportedMime =
    mimeCandidates.find((m) => typeof MediaRecorder !== 'undefined' && MediaRecorder.isTypeSupported(m)) ||
    'video/webm';

  const recorder = new MediaRecorder(stream, {
    mimeType: supportedMime,
    videoBitsPerSecond: 4_500_000,
  });

  const chunks: BlobPart[] = [];
  recorder.ondataavailable = (ev) => {
    if (ev.data && ev.data.size > 0) chunks.push(ev.data);
  };

  return new Promise<Blob>((resolve, reject) => {
    recorder.onerror = () => reject(new Error('Browser MediaRecorder failed during WebM encoding.'));
    recorder.onstop = () => {
      resolve(new Blob(chunks, { type: supportedMime }));
    };

    recorder.start();

    let frameIdx = 0;
    const stepFrame = () => {
      if (frameIdx >= totalFrames) {
        recorder.stop();
        onProgress(100);
        return;
      }
      const ratio = frameIdx / totalFrames;
      const tFlicks = Math.round(ratio * totalFlicks);
      renderProjectFrame(offscreen, imageCache, project, tFlicks);
      frameIdx++;
      onProgress(Math.round((frameIdx / totalFrames) * 100));
      window.setTimeout(stepFrame, 1000 / 30);
    };

    stepFrame();
  });
}

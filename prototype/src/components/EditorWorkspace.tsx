import React, { useEffect, useRef, useState } from 'react';
import { CAMERA_RIG_CATALOG } from '../engine/directorSim';
import {
  FLICKS_PER_SECOND,
  flicksToSeconds,
  formatSmpteTimecode,
  secondsToFlicks,
} from '../engine/flicks';
import {
  addSequenceMarker,
  applyDeleteClipRipple,
  applyMoveClip,
  applyRollTrim,
  applySplitAtFlicks,
  applyStyleToClip,
  applyTrimClip,
  cleanTranscriptFillerWords,
  evaluatePublishingCompliance,
  findActiveClipAtFlicks,
  getTotalDurationFlicks,
  reflowContiguousClips,
  removeSequenceMarker,
} from '../engine/timelineStore';
import {
  COLOR_LUT_CATALOG,
  MOTION_SKILL_CATALOG,
  TRANSITION_SFX_CATALOG,
} from '../engine/motionSkillsAndCraft';
import {
  AspectRatio,
  CaptionStyleId,
  ColorLutId,
  MotionSkillId,
  OpuscarStyleId,
  OriginProvenance,
  ProjectState,
  TransitionSfxId,
} from '../engine/types';
import { playProceduralSfxCue, StudioAudioController } from '../utils/audioEngine';
import { renderLumaWaveformScope, renderProjectFrame } from '../utils/canvasRenderer';
import {
  computeSnapshotDiff,
  createProjectSnapshot,
  ProjectSnapshot,
} from '../engine/studioOps';
import {
  ArrowLeft,
  ArrowRight,
  GitBranch,
  Loader2,
  Pause,
  Play,
  Redo2,
  RotateCcw,
  Scissors,
  Trash2,
  Undo2,
  Upload,
  Volume2,
} from 'lucide-react';
import { MicRecorderButton } from './MicRecorderButton';

interface EditorWorkspaceProps {
  project: ProjectState;
  imageCache: Map<string, HTMLImageElement>;
  canUndo: boolean;
  canRedo: boolean;
  onUndo: () => void;
  onRedo: () => void;
  onUpdateProject: (updater: (prev: ProjectState) => ProjectState) => void;
}

const OPUSCAR_STYLE_OPTIONS: Array<{ id: OpuscarStyleId; label: string }> = [
  { id: OpuscarStyleId.DocumentaryEvidence, label: 'Documentary Evidence' },
  { id: OpuscarStyleId.BlueprintTechnical, label: 'Blueprint Technical' },
  { id: OpuscarStyleId.DataMotion, label: 'Data Motion Metric' },
  { id: OpuscarStyleId.EditorialKinetic, label: 'Editorial Kinetic' },
  { id: OpuscarStyleId.ArchivalDither, label: 'Archival Film Halation' },
  { id: OpuscarStyleId.MinimalArchitectural, label: 'Cinema 2.35:1 Matte' },
];

const CAPTION_STYLE_OPTIONS: Array<{ id: CaptionStyleId; label: string }> = [
  { id: CaptionStyleId.KineticHighlight, label: 'Kinetic Word Highlight' },
  { id: CaptionStyleId.DocumentaryLowerThird, label: 'Documentary Lower-Third' },
  { id: CaptionStyleId.EditorialClean, label: 'Editorial Centered' },
  { id: CaptionStyleId.SubtitleMinimal, label: 'Broadcast Minimal' },
];

export function EditorWorkspace({
  project,
  imageCache,
  canUndo,
  canRedo,
  onUndo,
  onRedo,
  onUpdateProject,
}: EditorWorkspaceProps) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const scopeCanvasRef = useRef<HTMLCanvasElement | null>(null);
  const audioControllerRef = useRef<StudioAudioController | null>(null);
  const projectRef = useRef<ProjectState>(project);
  projectRef.current = project;

  const [playheadFlicks, setPlayheadFlicks] = useState<number>(0);
  const playheadRef = useRef<number>(0);
  const [isPlaying, setIsPlaying] = useState<boolean>(false);
  const [selectedClipId, setSelectedClipId] = useState<string>(project.clips[0]?.id ?? '');
  const [inspectorTab, setInspectorTab] = useState<
    'scene' | 'motion' | 'color' | 'sound' | 'paper'
  >('scene');
  const [markerLabelInput, setMarkerLabelInput] = useState<string>('');
  const [editorNotice, setEditorNotice] = useState<string | null>(null);
  const [isGeneratingTts, setIsGeneratingTts] = useState<boolean>(false);
  const [isTranscribing, setIsTranscribing] = useState<boolean>(false);
  const [reducedMotion, setReducedMotion] = useState<boolean>(() =>
    typeof window !== 'undefined' && typeof window.matchMedia === 'function'
      ? window.matchMedia('(prefers-reduced-motion: reduce)').matches
      : false
  );
  const reducedMotionRef = useRef<boolean>(reducedMotion);
  reducedMotionRef.current = reducedMotion;

  const [snapshots, setSnapshots] = useState<ProjectSnapshot[]>(() => [
    createProjectSnapshot(project, 'v1 · Initial Cut'),
  ]);
  const [snapshotLabel, setSnapshotLabel] = useState<string>('');

  const totalFlicks = getTotalDurationFlicks(project);
  const totalSec = flicksToSeconds(totalFlicks);
  const compliance = evaluatePublishingCompliance(project);

  // Ensure selectedClipId stays valid after splits/deletes
  useEffect(() => {
    if (!project.clips.some((c) => c.id === selectedClipId) && project.clips[0]) {
      setSelectedClipId(project.clips[0].id);
    }
  }, [project.clips, selectedClipId]);

  // Repaint stateless canvas (and Broadcast IRE Luma Scope when active) whenever project, playhead, reducedMotion, or loaded images update
  useEffect(() => {
    if (canvasRef.current) {
      renderProjectFrame(canvasRef.current, imageCache, project, playheadFlicks, {
        reducedMotion,
      });
      if (scopeCanvasRef.current && inspectorTab === 'color') {
        renderLumaWaveformScope(canvasRef.current, scopeCanvasRef.current);
      }
    }
  }, [project, playheadFlicks, imageCache, reducedMotion, inspectorTab]);

  // 60Hz requestAnimationFrame transport loop (updates canvas directly and throttles React state cleanly)
  useEffect(() => {
    if (!isPlaying) {
      audioControllerRef.current?.stopAll();
      return;
    }

    if (!audioControllerRef.current) {
      audioControllerRef.current = new StudioAudioController();
    }
    audioControllerRef.current.startPlayback(projectRef.current);

    let rafId = 0;
    let lastPerf = performance.now();
    let lastUiSync = lastPerf;

    const tick = (now: number) => {
      const dtSec = Math.min(0.1, (now - lastPerf) / 1000);
      lastPerf = now;

      const currentProj = projectRef.current;
      const maxFlicks = getTotalDurationFlicks(currentProj);
      let nextFlicks = playheadRef.current + Math.round(dtSec * FLICKS_PER_SECOND);

      if (nextFlicks >= maxFlicks) {
        nextFlicks = 0;
      }
      playheadRef.current = nextFlicks;

      const active = findActiveClipAtFlicks(currentProj, nextFlicks);
      if (active) {
        audioControllerRef.current?.syncClipVoiceover(
          currentProj,
          active.clip.id,
          active.clip.voiceAudioDataUrl,
          flicksToSeconds(active.localOffsetFlicks)
        );
      }

      if (canvasRef.current) {
        renderProjectFrame(canvasRef.current, imageCache, currentProj, nextFlicks, {
          reducedMotion: reducedMotionRef.current,
        });
      }

      // Sync React playhead readout (and live Luma Scope) at ~15Hz to keep DOM snappy without 60Hz React re-renders
      if (now - lastUiSync >= 66) {
        lastUiSync = now;
        setPlayheadFlicks(nextFlicks);
        if (canvasRef.current && scopeCanvasRef.current) {
          renderLumaWaveformScope(canvasRef.current, scopeCanvasRef.current);
        }
      }

      rafId = window.requestAnimationFrame(tick);
    };

    rafId = window.requestAnimationFrame(tick);
    return () => {
      window.cancelAnimationFrame(rafId);
      audioControllerRef.current?.stopAll();
    };
  }, [isPlaying, imageCache]);

  const seekToFlicks = (target: number) => {
    const clamped = Math.max(0, Math.min(target, Math.max(0, totalFlicks - 1)));
    playheadRef.current = clamped;
    setPlayheadFlicks(clamped);
    const active = findActiveClipAtFlicks(project, clamped);
    if (active) {
      setSelectedClipId(active.clip.id);
    }
  };

  const selectedClip =
    project.clips.find((c) => c.id === selectedClipId) ?? project.clips[0];

  const handleSplitAtPlayhead = () => {
    setEditorNotice(null);
    const res = applySplitAtFlicks(project, playheadFlicks);
    if (!res.splitSucceeded) {
      setEditorNotice(res.reason ?? 'Move playhead inside a clip to split.');
      return;
    }
    onUpdateProject(() => res.next);
    setEditorNotice(`Split scene at ${formatSmpteTimecode(playheadFlicks, project.fps)}.`);
  };

  const handleSaveSnapshot = () => {
    const label =
      snapshotLabel.trim() || `v${snapshots.length + 1} · r${project.videoRevision} Cut`;
    const snap = createProjectSnapshot(project, label);
    setSnapshots((prev) => [snap, ...prev].slice(0, 8));
    setSnapshotLabel('');
    setEditorNotice(`Saved immutable snapshot "${snap.label}".`);
  };

  const handleDropMarkerAtPlayhead = () => {
    const label =
      markerLabelInput.trim() ||
      `Beat @ ${formatSmpteTimecode(playheadFlicks, project.fps)}`;
    onUpdateProject((prev) => addSequenceMarker(prev, playheadFlicks, label, 'chapter'));
    setMarkerLabelInput('');
    setEditorNotice(
      `Pinned sequence marker "${label}" at ${formatSmpteTimecode(playheadFlicks, project.fps)}.`
    );
  };

  const handleRollSelected = (deltaSec: number) => {
    if (!selectedClip) return;
    const res = applyRollTrim(project, selectedClip.id, deltaSec);
    if (!res.rolled) {
      setEditorNotice(res.reason ?? 'Cannot roll cut further.');
      return;
    }
    onUpdateProject(() => res.next);
    setEditorNotice(
      `Rolled edit point ${deltaSec > 0 ? `+${deltaSec}s` : `${deltaSec}s`} (total sequence Flicks preserved).`
    );
  };

  // NLE Single-Key Transport & Cut Shortcuts (J/K/L, Space, S, M, Cmd/Ctrl+Z)
  const shortcutHandlersRef = useRef({
    togglePlay: () => setIsPlaying((p) => !p),
    stepSec: (deltaSec: number) => {
      setIsPlaying(false);
      seekToFlicks(playheadRef.current + secondsToFlicks(deltaSec));
    },
    split: handleSplitAtPlayhead,
    dropMarker: handleDropMarkerAtPlayhead,
    undo: onUndo,
    redo: onRedo,
    canUndo,
    canRedo,
  });
  shortcutHandlersRef.current = {
    togglePlay: () => setIsPlaying((p) => !p),
    stepSec: (deltaSec: number) => {
      setIsPlaying(false);
      seekToFlicks(playheadRef.current + secondsToFlicks(deltaSec));
    },
    split: handleSplitAtPlayhead,
    dropMarker: handleDropMarkerAtPlayhead,
    undo: onUndo,
    redo: onRedo,
    canUndo,
    canRedo,
  };

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      if (
        target &&
        (target.tagName === 'INPUT' ||
          target.tagName === 'TEXTAREA' ||
          target.tagName === 'SELECT' ||
          target.isContentEditable)
      ) {
        return;
      }

      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'z') {
        e.preventDefault();
        if (e.shiftKey) {
          if (shortcutHandlersRef.current.canRedo) shortcutHandlersRef.current.redo();
        } else if (shortcutHandlersRef.current.canUndo) {
          shortcutHandlersRef.current.undo();
        }
        return;
      }

      if (e.metaKey || e.ctrlKey || e.altKey) return;

      const key = e.key.toLowerCase();
      if (e.code === 'Space' || key === 'k') {
        e.preventDefault();
        shortcutHandlersRef.current.togglePlay();
      } else if (key === 'j') {
        e.preventDefault();
        shortcutHandlersRef.current.stepSec(-1.0);
      } else if (key === 'l') {
        e.preventDefault();
        shortcutHandlersRef.current.stepSec(1.0);
      } else if (key === 's') {
        e.preventDefault();
        shortcutHandlersRef.current.split();
      } else if (key === 'm') {
        e.preventDefault();
        shortcutHandlersRef.current.dropMarker();
      }
    };

    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, []);

  const handleDeleteSelected = () => {
    if (!selectedClip) return;
    const res = applyDeleteClipRipple(project, selectedClip.id);
    if (!res.deleted) {
      setEditorNotice(res.reason ?? 'Cannot delete final clip.');
      return;
    }
    onUpdateProject(() => res.next);
    seekToFlicks(0);
    setEditorNotice(`Ripple-deleted "${selectedClip.title}".`);
  };

  const handleSynthesizeVoiceover = async () => {
    if (!selectedClip) return;
    setIsGeneratingTts(true);
    setEditorNotice(null);

    try {
      const resp = await fetch('/api/audio/tts', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          text: selectedClip.narration,
          voiceName: project.audioMix.selectedVoice,
        }),
      });
      const data = await resp.json();
      if (!resp.ok) {
        throw new Error(data.error || 'Voice synthesis failed.');
      }

      onUpdateProject((prev) => ({
        ...prev,
        videoRevision: prev.videoRevision + 1,
        clips: prev.clips.map((c) =>
          c.id === selectedClip.id
            ? {
                ...c,
                voiceAudioDataUrl: data.audioDataUrl,
                voiceName: data.voiceName,
              }
            : c
        ),
      }));
      setEditorNotice(
        `Synthesized 24kHz WAV voiceover (${data.voiceName}) for "${selectedClip.title}".`
      );
    } catch (err) {
      setEditorNotice(err instanceof Error ? err.message : 'TTS request failed.');
    } finally {
      setIsGeneratingTts(false);
    }
  };

  const handleUploadAudioForStt = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file || !selectedClip) return;
    setIsTranscribing(true);
    setEditorNotice(null);

    try {
      const base64Audio = await new Promise<string>((resolve, reject) => {
        const reader = new FileReader();
        reader.onload = () => {
          const result = String(reader.result || '');
          const commaIdx = result.indexOf(',');
          resolve(commaIdx >= 0 ? result.slice(commaIdx + 1) : result);
        };
        reader.onerror = () => reject(new Error('Could not read audio file.'));
        reader.readAsDataURL(file);
      });

      const resp = await fetch('/api/audio/transcribe', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          base64Audio,
          mimeType: file.type || 'audio/wav',
        }),
      });
      const data = await resp.json();
      if (!resp.ok) {
        throw new Error(data.error || 'Audio transcription failed.');
      }

      if (data.transcript) {
        onUpdateProject((prev) => ({
          ...prev,
          videoRevision: prev.videoRevision + 1,
          clips: reflowContiguousClips(
            prev.clips.map((c) =>
              c.id === selectedClip.id ? { ...c, narration: data.transcript } : c
            )
          ),
        }));
        setEditorNotice(`Transcribed audio into "${selectedClip.title}" word cues.`);
      }
    } catch (err) {
      setEditorNotice(err instanceof Error ? err.message : 'Transcription failed.');
    } finally {
      setIsTranscribing(false);
      e.target.value = '';
    }
  };

  return (
    <div className="max-w-[1400px] mx-auto px-6 py-4 space-y-4">
      {/* Top Editor Controls Bar */}
      <div className="flex flex-wrap items-center justify-between gap-4 pb-3 border-b border-[#1E2636]">
        <div className="space-y-0.5">
          <h1 className="font-display text-xl font-semibold text-slate-100">
            Non-Linear Q-Map Timeline &amp; Stateless Compositor
          </h1>
          <div className="flex flex-wrap items-center gap-2 text-xs text-slate-400 font-mono tabular-nums">
            <span>{formatSmpteTimecode(playheadFlicks, project.fps)}</span>
            <span aria-hidden="true">/</span>
            <span>{formatSmpteTimecode(totalFlicks, project.fps)}</span>
            <span aria-hidden="true">·</span>
            <span>{project.fps} fps Flicks Grid</span>
            <span aria-hidden="true">·</span>
            <span>Revision r{project.videoRevision}</span>
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-2.5">
          {/* Aspect Ratio Segmented Control */}
          <div
            role="group"
            aria-label="Aspect Ratio"
            className="flex items-center p-0.5 bg-[#121721] border border-[#1E2636] rounded-lg"
          >
            <button
              type="button"
              onClick={() =>
                onUpdateProject((p) => ({ ...p, aspectRatio: AspectRatio.Landscape }))
              }
              className={`px-3 py-1.5 text-xs font-medium rounded-md transition-colors whitespace-nowrap shrink-0 ${
                project.aspectRatio === AspectRatio.Landscape
                  ? 'bg-slate-800 text-slate-100'
                  : 'text-slate-400 hover:text-slate-200'
              }`}
            >
              16:9 YouTube / X
            </button>
            <button
              type="button"
              onClick={() =>
                onUpdateProject((p) => ({ ...p, aspectRatio: AspectRatio.Vertical }))
              }
              className={`px-3 py-1.5 text-xs font-medium rounded-md transition-colors whitespace-nowrap shrink-0 ${
                project.aspectRatio === AspectRatio.Vertical
                  ? 'bg-slate-800 text-slate-100'
                  : 'text-slate-400 hover:text-slate-200'
              }`}
            >
              9:16 Shorts / Reels
            </button>
          </div>

          <button
            type="button"
            onClick={() =>
              onUpdateProject((p) => ({ ...p, showSafeZones: !p.showSafeZones }))
            }
            aria-pressed={project.showSafeZones}
            className={`px-3 py-1.5 text-xs font-medium rounded-lg border transition-colors whitespace-nowrap shrink-0 ${
              project.showSafeZones
                ? 'bg-amber-500/15 border-amber-500/50 text-amber-300'
                : 'bg-[#121721] border-[#1E2636] text-slate-300 hover:text-slate-100'
            }`}
          >
            Safe-Zone HUD
          </button>

          <button
            type="button"
            onClick={() => setReducedMotion((prev) => !prev)}
            aria-pressed={reducedMotion}
            className={`px-3 py-1.5 text-xs font-medium rounded-lg border transition-colors whitespace-nowrap shrink-0 ${
              reducedMotion
                ? 'bg-amber-500/15 border-amber-500/50 text-amber-300'
                : 'bg-[#121721] border-[#1E2636] text-slate-300 hover:text-slate-100'
            }`}
          >
            Reduced Motion
          </button>

          <button
            type="button"
            onClick={onUndo}
            disabled={!canUndo}
            aria-label="Undo timeline edit"
            className="p-2 text-slate-300 bg-[#121721] border border-[#1E2636] rounded-lg hover:bg-slate-800 disabled:opacity-40 transition-colors"
          >
            <Undo2 className="w-4 h-4" aria-hidden="true" />
          </button>
          <button
            type="button"
            onClick={onRedo}
            disabled={!canRedo}
            aria-label="Redo timeline edit"
            className="p-2 text-slate-300 bg-[#121721] border border-[#1E2636] rounded-lg hover:bg-slate-800 disabled:opacity-40 transition-colors"
          >
            <Redo2 className="w-4 h-4" aria-hidden="true" />
          </button>
        </div>
      </div>

      {/* Viewport + Clip Inspector Split */}
      <div className="grid grid-cols-1 lg:grid-cols-12 gap-6 items-stretch">
        {/* Left/Center: Live Stateless render(t) Canvas Viewport */}
        <div className="lg:col-span-8 bg-[#121721] border border-[#1E2636] rounded-xl p-4 flex flex-col justify-between gap-3">
          <div className="flex-1 flex items-center justify-center bg-[#07090E] rounded-lg p-2 min-h-[280px]">
            <canvas
              ref={canvasRef}
              data-testid="studio-preview-canvas"
              className={`rounded shadow-sm bg-black ${
                project.aspectRatio === AspectRatio.Vertical
                  ? 'max-h-[350px] w-auto aspect-[9/16]'
                  : 'w-full max-h-[350px] aspect-video'
              }`}
            />
          </div>

          {/* Transport Bar */}
          <div className="space-y-3">
            <div className="flex items-center gap-3">
              <button
                type="button"
                onClick={() => setIsPlaying((p) => !p)}
                aria-label={isPlaying ? 'Pause preview' : 'Play preview'}
                className="inline-flex items-center gap-2 px-4 py-2 text-xs font-semibold text-slate-950 bg-amber-400 rounded-lg hover:bg-amber-300 transition-colors whitespace-nowrap shrink-0"
              >
                {isPlaying ? (
                  <>
                    <Pause className="w-3.5 h-3.5" aria-hidden="true" />
                    Pause
                  </>
                ) : (
                  <>
                    <Play className="w-3.5 h-3.5" aria-hidden="true" />
                    Play 60fps
                  </>
                )}
              </button>

              <label htmlFor="playhead-scrubber" className="sr-only">
                Timeline Playhead Position
              </label>
              <input
                id="playhead-scrubber"
                type="range"
                min={0}
                max={Math.max(1, Math.round(totalSec * 100))}
                value={Math.round(flicksToSeconds(playheadFlicks) * 100)}
                onChange={(e) => {
                  setIsPlaying(false);
                  seekToFlicks(secondsToFlicks(Number(e.target.value) / 100));
                }}
                className="flex-1 accent-amber-400 cursor-pointer"
              />

              <span className="text-xs font-mono tabular-nums text-slate-300 whitespace-nowrap shrink-0">
                {flicksToSeconds(playheadFlicks).toFixed(2)}s / {totalSec.toFixed(2)}s
              </span>
            </div>

            <div className="flex flex-wrap items-center justify-between gap-3 pt-1 border-t border-[#1E2636]">
              <div className="flex flex-wrap items-center gap-2">
                <button
                  type="button"
                  onClick={handleSplitAtPlayhead}
                  className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-medium text-slate-200 bg-[#0B0E14] border border-[#1E2636] rounded-md hover:border-slate-600 transition-colors whitespace-nowrap shrink-0"
                >
                  <Scissors className="w-3.5 h-3.5" aria-hidden="true" />
                  Split at Playhead
                </button>

                {selectedClip && (
                  <>
                    <button
                      type="button"
                      onClick={() =>
                        onUpdateProject((p) => applyTrimClip(p, selectedClip.id, -0.5))
                      }
                      className="px-2.5 py-1.5 text-xs font-mono tabular-nums text-slate-300 bg-[#0B0E14] border border-[#1E2636] rounded-md hover:border-slate-600 transition-colors whitespace-nowrap shrink-0"
                    >
                      Trim -0.5s
                    </button>
                    <button
                      type="button"
                      onClick={() =>
                        onUpdateProject((p) => applyTrimClip(p, selectedClip.id, 0.5))
                      }
                      className="px-2.5 py-1.5 text-xs font-mono tabular-nums text-slate-300 bg-[#0B0E14] border border-[#1E2636] rounded-md hover:border-slate-600 transition-colors whitespace-nowrap shrink-0"
                    >
                      Trim +0.5s
                    </button>
                    <button
                      type="button"
                      onClick={() => handleRollSelected(-0.4)}
                      className="px-2.5 py-1.5 text-xs font-mono tabular-nums text-slate-300 bg-[#0B0E14] border border-[#1E2636] rounded-md hover:border-slate-600 transition-colors whitespace-nowrap shrink-0"
                    >
                      Roll -0.4s
                    </button>
                    <button
                      type="button"
                      onClick={() => handleRollSelected(0.4)}
                      className="px-2.5 py-1.5 text-xs font-mono tabular-nums text-slate-300 bg-[#0B0E14] border border-[#1E2636] rounded-md hover:border-slate-600 transition-colors whitespace-nowrap shrink-0"
                    >
                      Roll +0.4s
                    </button>
                    <button
                      type="button"
                      onClick={handleDropMarkerAtPlayhead}
                      className="px-2.5 py-1.5 text-xs font-medium text-slate-300 bg-[#0B0E14] border border-[#1E2636] rounded-md hover:border-slate-600 transition-colors whitespace-nowrap shrink-0"
                    >
                      Add Marker (M)
                    </button>
                    <button
                      type="button"
                      onClick={() =>
                        onUpdateProject((p) => applyMoveClip(p, selectedClip.id, 'left'))
                      }
                      aria-label={`Move ${selectedClip.title} earlier`}
                      className="p-1.5 text-slate-300 bg-[#0B0E14] border border-[#1E2636] rounded-md hover:border-slate-600 transition-colors"
                    >
                      <ArrowLeft className="w-3.5 h-3.5" aria-hidden="true" />
                    </button>
                    <button
                      type="button"
                      onClick={() =>
                        onUpdateProject((p) => applyMoveClip(p, selectedClip.id, 'right'))
                      }
                      aria-label={`Move ${selectedClip.title} later`}
                      className="p-1.5 text-slate-300 bg-[#0B0E14] border border-[#1E2636] rounded-md hover:border-slate-600 transition-colors"
                    >
                      <ArrowRight className="w-3.5 h-3.5" aria-hidden="true" />
                    </button>
                    <button
                      type="button"
                      onClick={handleDeleteSelected}
                      aria-label={`Ripple delete ${selectedClip.title}`}
                      className="inline-flex items-center gap-1 px-2.5 py-1.5 text-xs font-medium text-red-300 bg-[#0B0E14] border border-[#1E2636] rounded-md hover:border-red-800 transition-colors whitespace-nowrap shrink-0"
                    >
                      <Trash2 className="w-3.5 h-3.5" aria-hidden="true" />
                      Ripple Delete
                    </button>
                  </>
                )}
              </div>

              {editorNotice ? (
                <p role="status" className="text-xs text-amber-300">
                  {editorNotice}
                </p>
              ) : (
                <span className="text-[11px] font-mono text-slate-400">
                  Keys: Space/K Play · J/L ±1s · S Split · M Marker · ⌘Z Undo
                </span>
              )}
            </div>
          </div>
        </div>

        {/* Right: Multi-Mode Premiere / ArtCraft Inspector (Scene, Motion, Color & Scope, SoundCraft, Paper Edit) */}
        <aside className="lg:col-span-4 bg-[#121721] border border-[#1E2636] rounded-xl p-5 space-y-4">
          {selectedClip && (
            <>
              <div className="space-y-1 pb-3 border-b border-[#1E2636]">
                <p className="text-xs text-slate-400">Active Scene Inspector</p>
                <h2 className="font-display text-base font-semibold text-slate-100 truncate">
                  {selectedClip.title}
                </h2>
                <div className="flex flex-wrap items-center gap-2 text-xs text-slate-400 font-mono tabular-nums">
                  <span>{flicksToSeconds(selectedClip.durationFlicks).toFixed(2)}s</span>
                  <span aria-hidden="true">·</span>
                  <span>{CAMERA_RIG_CATALOG[selectedClip.cameraRig]?.label}</span>
                </div>
              </div>

              {/* Inspector Mode Switcher */}
              <div
                role="tablist"
                aria-label="NLE Inspector Modes"
                className="flex items-center gap-1 p-1 bg-[#0B0E14] border border-[#1E2636] rounded-lg overflow-x-auto"
              >
                {(
                  [
                    { id: 'scene', label: 'Scene' },
                    { id: 'motion', label: 'Motion' },
                    { id: 'color', label: 'Color' },
                    { id: 'sound', label: 'SoundCraft' },
                    { id: 'paper', label: 'Paper Edit' },
                  ] as const
                ).map((mode) => {
                  const active = inspectorTab === mode.id;
                  return (
                    <button
                      key={mode.id}
                      role="tab"
                      type="button"
                      aria-selected={active}
                      onClick={() => setInspectorTab(mode.id)}
                      className={`px-2.5 py-1.5 text-xs font-medium rounded-md transition-colors whitespace-nowrap shrink-0 ${
                        active
                          ? 'bg-slate-800 text-slate-100'
                          : 'text-slate-400 hover:text-slate-200'
                      }`}
                    >
                      {mode.label}
                    </button>
                  );
                })}
              </div>

              {inspectorTab === 'scene' && (
                <div className="space-y-3">
                  <div>
                    <label
                      htmlFor="opuscar-style-select"
                      className="block text-xs font-medium text-slate-300 mb-1"
                    >
                      Code-Directed Visual Style (render(t))
                    </label>
                    <select
                      id="opuscar-style-select"
                      value={selectedClip.opuscarStyle}
                      onChange={(e) =>
                        onUpdateProject((p) =>
                          applyStyleToClip(p, selectedClip.id, e.target.value as OpuscarStyleId)
                        )
                      }
                      className="w-full px-3 py-2 text-xs text-slate-100 bg-[#0B0E14] border border-[#1E2636] rounded-lg focus:outline-none focus:border-amber-400"
                    >
                      {OPUSCAR_STYLE_OPTIONS.map((opt) => (
                        <option key={opt.id} value={opt.id}>
                          {opt.label}
                        </option>
                      ))}
                    </select>
                  </div>

                  <div>
                    <label
                      htmlFor="caption-style-select"
                      className="block text-xs font-medium text-slate-300 mb-1"
                    >
                      Grapheme Kinetic Caption Style
                    </label>
                    <select
                      id="caption-style-select"
                      value={project.captionStyle}
                      onChange={(e) =>
                        onUpdateProject((p) => ({
                          ...p,
                          captionStyle: e.target.value as CaptionStyleId,
                        }))
                      }
                      className="w-full px-3 py-2 text-xs text-slate-100 bg-[#0B0E14] border border-[#1E2636] rounded-lg focus:outline-none focus:border-amber-400"
                    >
                      {CAPTION_STYLE_OPTIONS.map((opt) => (
                        <option key={opt.id} value={opt.id}>
                          {opt.label}
                        </option>
                      ))}
                    </select>
                  </div>

                  <div>
                    <div className="flex items-center justify-between text-xs text-slate-300 mb-1">
                      <label htmlFor="caption-y-slider">Caption Vertical Position</label>
                      <span className="font-mono tabular-nums">{project.captionYPercent}%</span>
                    </div>
                    <input
                      id="caption-y-slider"
                      type="range"
                      min={55}
                      max={90}
                      value={project.captionYPercent}
                      onChange={(e) =>
                        onUpdateProject((p) => ({
                          ...p,
                          captionYPercent: Number(e.target.value),
                        }))
                      }
                      className="w-full accent-amber-400"
                    />
                    <p
                      className={`text-xs mt-1 ${
                        compliance.safeZoneCollision ? 'text-amber-400' : 'text-slate-400'
                      }`}
                    >
                      {compliance.safeZoneMessage}
                    </p>
                  </div>

                  <div>
                    <label
                      htmlFor="provenance-select"
                      className="block text-xs font-medium text-slate-300 mb-1"
                    >
                      Clip Provenance Lineage (2026 SGI Rule)
                    </label>
                    <select
                      id="provenance-select"
                      value={selectedClip.provenance}
                      onChange={(e) =>
                        onUpdateProject((p) => ({
                          ...p,
                          clips: p.clips.map((c) =>
                            c.id === selectedClip.id
                              ? { ...c, provenance: e.target.value as OriginProvenance }
                              : c
                          ),
                        }))
                      }
                      className="w-full px-3 py-2 text-xs text-slate-100 bg-[#0B0E14] border border-[#1E2636] rounded-lg focus:outline-none focus:border-amber-400"
                    >
                      <option value={OriginProvenance.AiGeneratedSynthetic}>
                        AI Synthetic Visual (Triggers Platform AI Flag)
                      </option>
                      <option value={OriginProvenance.AiCleanupExempt}>
                        AI Color / Denoise Cleanup Only (Exempt)
                      </option>
                      <option value={OriginProvenance.CameraRaw}>
                        Original Camera Capture (Exempt)
                      </option>
                    </select>
                  </div>
                </div>
              )}

              {inspectorTab === 'motion' && (
                <div className="space-y-3.5">
                  <div>
                    <label
                      htmlFor="motion-skill-select"
                      className="block text-xs font-medium text-slate-300 mb-1"
                    >
                      EffectCraft / Remotion Motion Skill Overlay
                    </label>
                    <select
                      id="motion-skill-select"
                      value={selectedClip.motionSkill ?? MotionSkillId.None}
                      onChange={(e) => {
                        const nextSkill = e.target.value as MotionSkillId;
                        const spec = MOTION_SKILL_CATALOG[nextSkill];
                        onUpdateProject((p) => ({
                          ...p,
                          videoRevision: p.videoRevision + 1,
                          clips: p.clips.map((c) =>
                            c.id === selectedClip.id
                              ? {
                                  ...c,
                                  motionSkill: nextSkill,
                                  springStiffness: c.springStiffness ?? spec.defaultStiffness,
                                  springDamping: c.springDamping ?? spec.defaultDamping,
                                }
                              : c
                          ),
                        }));
                      }}
                      className="w-full px-3 py-2 text-xs text-slate-100 bg-[#0B0E14] border border-[#1E2636] rounded-lg focus:outline-none focus:border-amber-400"
                    >
                      {Object.values(MOTION_SKILL_CATALOG).map((spec) => (
                        <option key={spec.id} value={spec.id}>
                          {spec.label} ({spec.craftEngine})
                        </option>
                      ))}
                    </select>
                    <p className="text-xs text-slate-400 mt-1">
                      {
                        MOTION_SKILL_CATALOG[selectedClip.motionSkill ?? MotionSkillId.None]
                          .summary
                      }
                    </p>
                  </div>

                  <div>
                    <div className="flex items-center justify-between text-xs text-slate-300 mb-1">
                      <label htmlFor="spring-stiffness-slider">
                        Spring Stiffness (Remotion `spring()`)
                      </label>
                      <span className="font-mono tabular-nums">
                        {selectedClip.springStiffness ?? 155}
                      </span>
                    </div>
                    <input
                      id="spring-stiffness-slider"
                      type="range"
                      min={80}
                      max={260}
                      value={selectedClip.springStiffness ?? 155}
                      onChange={(e) =>
                        onUpdateProject((p) => ({
                          ...p,
                          videoRevision: p.videoRevision + 1,
                          clips: p.clips.map((c) =>
                            c.id === selectedClip.id
                              ? { ...c, springStiffness: Number(e.target.value) }
                              : c
                          ),
                        }))
                      }
                      className="w-full accent-amber-400"
                    />
                  </div>

                  <div>
                    <div className="flex items-center justify-between text-xs text-slate-300 mb-1">
                      <label htmlFor="spring-damping-slider">
                        Harmonic Damping (`mass: 1`)
                      </label>
                      <span className="font-mono tabular-nums">
                        {selectedClip.springDamping ?? 16}
                      </span>
                    </div>
                    <input
                      id="spring-damping-slider"
                      type="range"
                      min={8}
                      max={30}
                      value={selectedClip.springDamping ?? 16}
                      onChange={(e) =>
                        onUpdateProject((p) => ({
                          ...p,
                          videoRevision: p.videoRevision + 1,
                          clips: p.clips.map((c) =>
                            c.id === selectedClip.id
                              ? { ...c, springDamping: Number(e.target.value) }
                              : c
                          ),
                        }))
                      }
                      className="w-full accent-amber-400"
                    />
                  </div>

                  <div className="grid grid-cols-2 gap-2 pt-1">
                    <div>
                      <label
                        htmlFor="callout-label-input"
                        className="block text-[11px] text-slate-400 mb-1"
                      >
                        Metric Callout Label
                      </label>
                      <input
                        id="callout-label-input"
                        type="text"
                        value={selectedClip.dataCalloutLabel ?? ''}
                        onChange={(e) =>
                          onUpdateProject((p) => ({
                            ...p,
                            clips: p.clips.map((c) =>
                              c.id === selectedClip.id
                                ? { ...c, dataCalloutLabel: e.target.value }
                                : c
                            ),
                          }))
                        }
                        placeholder="GRAVIMETRIC TARGET"
                        className="w-full px-2.5 py-1.5 text-xs text-slate-100 bg-[#0B0E14] border border-[#1E2636] rounded-md"
                      />
                    </div>
                    <div>
                      <label
                        htmlFor="callout-value-input"
                        className="block text-[11px] text-slate-400 mb-1"
                      >
                        Metric Value
                      </label>
                      <input
                        id="callout-value-input"
                        type="text"
                        value={selectedClip.dataCalloutValue ?? ''}
                        onChange={(e) =>
                          onUpdateProject((p) => ({
                            ...p,
                            clips: p.clips.map((c) =>
                              c.id === selectedClip.id
                                ? { ...c, dataCalloutValue: e.target.value }
                                : c
                            ),
                          }))
                        }
                        placeholder="450 Wh/kg"
                        className="w-full px-2.5 py-1.5 text-xs font-mono text-slate-100 bg-[#0B0E14] border border-[#1E2636] rounded-md"
                      />
                    </div>
                  </div>
                </div>
              )}

              {inspectorTab === 'color' && (
                <div className="space-y-3.5">
                  <div>
                    <label
                      htmlFor="color-lut-select"
                      className="block text-xs font-medium text-slate-300 mb-1"
                    >
                      FilmCraft / Lumetri Color Look LUT
                    </label>
                    <select
                      id="color-lut-select"
                      value={selectedClip.colorLut ?? ColorLutId.Rec709Clean}
                      onChange={(e) =>
                        onUpdateProject((p) => ({
                          ...p,
                          videoRevision: p.videoRevision + 1,
                          clips: p.clips.map((c) =>
                            c.id === selectedClip.id
                              ? { ...c, colorLut: e.target.value as ColorLutId }
                              : c
                          ),
                        }))
                      }
                      className="w-full px-3 py-2 text-xs text-slate-100 bg-[#0B0E14] border border-[#1E2636] rounded-lg focus:outline-none focus:border-amber-400"
                    >
                      {Object.values(COLOR_LUT_CATALOG).map((lut) => (
                        <option key={lut.id} value={lut.id}>
                          {lut.label}
                        </option>
                      ))}
                    </select>
                    <p className="text-xs text-slate-400 mt-1">
                      {COLOR_LUT_CATALOG[selectedClip.colorLut ?? ColorLutId.Rec709Clean].summary}
                    </p>
                  </div>

                  <div>
                    <div className="flex items-center justify-between text-xs text-slate-300 mb-1">
                      <label htmlFor="exposure-ev-slider">Exposure Offset (EV)</label>
                      <span className="font-mono tabular-nums">
                        {(selectedClip.exposureEv ?? 0) >= 0 ? '+' : ''}
                        {(selectedClip.exposureEv ?? 0).toFixed(2)} EV
                      </span>
                    </div>
                    <input
                      id="exposure-ev-slider"
                      type="range"
                      min={-100}
                      max={100}
                      step={5}
                      value={Math.round((selectedClip.exposureEv ?? 0) * 100)}
                      onChange={(e) =>
                        onUpdateProject((p) => ({
                          ...p,
                          clips: p.clips.map((c) =>
                            c.id === selectedClip.id
                              ? { ...c, exposureEv: Number(e.target.value) / 100 }
                              : c
                          ),
                        }))
                      }
                      className="w-full accent-amber-400"
                    />
                  </div>

                  <div className="grid grid-cols-2 gap-3">
                    <div>
                      <div className="flex items-center justify-between text-xs text-slate-300 mb-1">
                        <label htmlFor="contrast-pct-slider">Contrast</label>
                        <span className="font-mono tabular-nums">
                          {selectedClip.contrastPct ?? 100}%
                        </span>
                      </div>
                      <input
                        id="contrast-pct-slider"
                        type="range"
                        min={80}
                        max={135}
                        value={selectedClip.contrastPct ?? 100}
                        onChange={(e) =>
                          onUpdateProject((p) => ({
                            ...p,
                            clips: p.clips.map((c) =>
                              c.id === selectedClip.id
                                ? { ...c, contrastPct: Number(e.target.value) }
                                : c
                            ),
                          }))
                        }
                        className="w-full accent-amber-400"
                      />
                    </div>

                    <div>
                      <div className="flex items-center justify-between text-xs text-slate-300 mb-1">
                        <label htmlFor="saturation-pct-slider">Saturation</label>
                        <span className="font-mono tabular-nums">
                          {selectedClip.saturationPct ?? 100}%
                        </span>
                      </div>
                      <input
                        id="saturation-pct-slider"
                        type="range"
                        min={50}
                        max={145}
                        value={selectedClip.saturationPct ?? 100}
                        onChange={(e) =>
                          onUpdateProject((p) => ({
                            ...p,
                            clips: p.clips.map((c) =>
                              c.id === selectedClip.id
                                ? { ...c, saturationPct: Number(e.target.value) }
                                : c
                            ),
                          }))
                        }
                        className="w-full accent-amber-400"
                      />
                    </div>
                  </div>

                  <div className="pt-2 border-t border-[#1E2636] space-y-1.5">
                    <div className="flex items-center justify-between text-xs">
                      <span className="text-slate-300 font-medium">
                        Rec.709 Luma Waveform Scope
                      </span>
                      <span className="font-mono tabular-nums text-slate-400">0–100 IRE</span>
                    </div>
                    <canvas
                      ref={scopeCanvasRef}
                      data-testid="luma-waveform-scope"
                      className="w-full h-24 rounded bg-[#07090E]"
                    />
                  </div>
                </div>
              )}

              {inspectorTab === 'sound' && (
                <div className="space-y-3">
                  <div className="flex items-center justify-between">
                    <h3 className="text-xs font-semibold text-slate-200">
                      SoundCraft 48kHz DAW &amp; Voiceover
                    </h3>
                    <span className="text-xs font-mono tabular-nums text-slate-400">
                      {project.audioMix.targetLufs} LUFS · Duck {project.audioMix.autoDuckDb} dB
                    </span>
                  </div>

                  <div>
                    <label
                      htmlFor="lufs-target-select"
                      className="block text-xs font-medium text-slate-300 mb-1"
                    >
                      EBU R128 / Platform Loudness Target
                    </label>
                    <select
                      id="lufs-target-select"
                      value={project.audioMix.targetLufs}
                      onChange={(e) =>
                        onUpdateProject((p) => ({
                          ...p,
                          videoRevision: p.videoRevision + 1,
                          audioMix: {
                            ...p.audioMix,
                            targetLufs: Number(e.target.value) as -14 | -16 | -23,
                          },
                        }))
                      }
                      className="w-full px-3 py-2 text-xs font-mono text-slate-100 bg-[#0B0E14] border border-[#1E2636] rounded-lg focus:outline-none focus:border-amber-400"
                    >
                      <option value={-14}>-14 LUFS · YouTube &amp; X Longform</option>
                      <option value={-16}>-16 LUFS · Mobile Shorts &amp; Reels</option>
                      <option value={-23}>-23 LUFS · EBU R128 Broadcast Master</option>
                    </select>
                  </div>

                  <div>
                    <label
                      htmlFor="transition-sfx-select"
                      className="block text-xs font-medium text-slate-300 mb-1"
                    >
                      Beat Cut Foley / Transition SFX
                    </label>
                    <div className="flex items-center gap-2">
                      <select
                        id="transition-sfx-select"
                        value={selectedClip.transitionSfx ?? TransitionSfxId.None}
                        onChange={(e) =>
                          onUpdateProject((p) => ({
                            ...p,
                            videoRevision: p.videoRevision + 1,
                            clips: p.clips.map((c) =>
                              c.id === selectedClip.id
                                ? { ...c, transitionSfx: e.target.value as TransitionSfxId }
                                : c
                            ),
                          }))
                        }
                        className="flex-1 px-2.5 py-2 text-xs text-slate-200 bg-[#0B0E14] border border-[#1E2636] rounded-lg"
                      >
                        {Object.values(TRANSITION_SFX_CATALOG).map((sfx) => (
                          <option key={sfx.id} value={sfx.id}>
                            {sfx.label}
                          </option>
                        ))}
                      </select>
                      <button
                        type="button"
                        onClick={() =>
                          playProceduralSfxCue(
                            selectedClip.transitionSfx &&
                              selectedClip.transitionSfx !== TransitionSfxId.None
                              ? selectedClip.transitionSfx
                              : TransitionSfxId.CinemaWhoosh
                          )
                        }
                        className="px-2.5 py-2 text-xs font-medium text-slate-200 bg-[#0B0E14] border border-[#1E2636] rounded-lg hover:border-amber-400/50 transition-colors whitespace-nowrap shrink-0"
                      >
                        Audition SFX
                      </button>
                    </div>
                  </div>

                  <div>
                    <div className="flex items-center justify-between text-xs text-slate-300 mb-1">
                      <label htmlFor="jcut-ms-slider">Dialogue J-Cut Pre-Lap</label>
                      <span className="font-mono tabular-nums">-{selectedClip.jCutLeadMs}ms</span>
                    </div>
                    <input
                      id="jcut-ms-slider"
                      type="range"
                      min={0}
                      max={500}
                      step={20}
                      value={selectedClip.jCutLeadMs}
                      onChange={(e) =>
                        onUpdateProject((p) => ({
                          ...p,
                          clips: p.clips.map((c) =>
                            c.id === selectedClip.id
                              ? { ...c, jCutLeadMs: Number(e.target.value) }
                              : c
                          ),
                        }))
                      }
                      className="w-full accent-amber-400"
                    />
                  </div>

                  <div className="flex items-center gap-2 pt-1">
                    <label htmlFor="tts-voice-select" className="sr-only">
                      Narrator Voice
                    </label>
                    <select
                      id="tts-voice-select"
                      value={project.audioMix.selectedVoice}
                      onChange={(e) =>
                        onUpdateProject((p) => ({
                          ...p,
                          audioMix: {
                            ...p.audioMix,
                            selectedVoice: e.target
                              .value as ProjectState['audioMix']['selectedVoice'],
                          },
                        }))
                      }
                      className="px-2.5 py-2 text-xs text-slate-200 bg-[#0B0E14] border border-[#1E2636] rounded-lg"
                    >
                      <option value="Kore">Kore (Documentary)</option>
                      <option value="Charon">Charon (Deep Baritone)</option>
                      <option value="Fenrir">Fenrir (Crisp Tech)</option>
                      <option value="Zephyr">Zephyr (Warm Editorial)</option>
                      <option value="Puck">Puck (Energetic)</option>
                    </select>

                    <button
                      type="button"
                      disabled={isGeneratingTts}
                      onClick={handleSynthesizeVoiceover}
                      className="flex-1 inline-flex items-center justify-center gap-1.5 px-3 py-2 text-xs font-semibold text-amber-300 bg-amber-500/12 border border-amber-400/40 rounded-lg hover:bg-amber-500/20 disabled:opacity-60 transition-colors whitespace-nowrap shrink-0"
                    >
                      {isGeneratingTts ? (
                        <>
                          <Loader2 className="w-3.5 h-3.5 animate-spin" aria-hidden="true" />
                          Synthesizing...
                        </>
                      ) : (
                        <>
                          <Volume2 className="w-3.5 h-3.5" aria-hidden="true" />
                          {selectedClip.voiceAudioDataUrl
                            ? 'Re-Synthesize WAV'
                            : 'Generate WAV Voice'}
                        </>
                      )}
                    </button>
                  </div>

                  {selectedClip.voiceAudioDataUrl && (
                    <audio
                      controls
                      src={selectedClip.voiceAudioDataUrl}
                      className="w-full h-8"
                    />
                  )}

                  <div className="space-y-2 pt-1">
                    <label className="inline-flex items-center gap-2 text-xs text-slate-300 cursor-pointer">
                      <input
                        type="checkbox"
                        checked={project.audioMix.bgmEnabled}
                        onChange={(e) =>
                          onUpdateProject((p) => ({
                            ...p,
                            audioMix: { ...p.audioMix, bgmEnabled: e.target.checked },
                          }))
                        }
                        className="accent-amber-400"
                      />
                      <span>
                        {project.audioMix.customScoreTitle
                          ? `${project.audioMix.customScoreTitle} (Ducked)`
                          : 'Ambient BGM + Sidechain Ducking'}
                      </span>
                    </label>

                    <div className="flex flex-wrap items-center gap-2">
                      <MicRecorderButton
                        label="Record Mic STT"
                        ariaLabel="Record microphone narration for active scene"
                        onTranscribed={(transcript) => {
                          onUpdateProject((prev) => ({
                            ...prev,
                            videoRevision: prev.videoRevision + 1,
                            clips: reflowContiguousClips(
                              prev.clips.map((c) =>
                                c.id === selectedClip.id ? { ...c, narration: transcript } : c
                              )
                            ),
                          }));
                          setEditorNotice(
                            `Transcribed live mic take into "${selectedClip.title}" via gemini-3.5-transcribe.`
                          );
                        }}
                        onError={(msg) => setEditorNotice(msg)}
                      />

                      <label className="inline-flex items-center gap-1.5 px-2.5 py-1.5 text-xs font-medium text-slate-300 bg-[#0B0E14] border border-[#1E2636] rounded-md hover:border-slate-600 cursor-pointer whitespace-nowrap shrink-0">
                        <Upload className="w-3.5 h-3.5" aria-hidden="true" />
                        {isTranscribing ? 'Transcribing...' : 'Import Audio STT'}
                        <input
                          type="file"
                          accept="audio/*"
                          onChange={handleUploadAudioForStt}
                          disabled={isTranscribing}
                          className="sr-only"
                        />
                      </label>
                    </div>
                  </div>
                </div>
              )}

              {inspectorTab === 'paper' && (
                <div className="space-y-3">
                  <div className="flex items-center justify-between gap-2">
                    <span className="text-xs font-medium text-slate-200">
                      Premiere Text-Based Paper Edit
                    </span>
                    <button
                      type="button"
                      onClick={() => {
                        const res = cleanTranscriptFillerWords(project);
                        if (res.removedCount === 0) {
                          setEditorNotice('Transcript is already clean (0 filler words found).');
                        } else {
                          onUpdateProject(() => res.next);
                          setEditorNotice(
                            `Stripped ${res.removedCount} filler word(s) and tightened Flicks timing.`
                          );
                        }
                      }}
                      className="px-2.5 py-1 text-xs font-medium text-amber-300 bg-amber-500/12 border border-amber-400/40 rounded-md hover:bg-amber-500/20 transition-colors whitespace-nowrap shrink-0"
                    >
                      Strip Filler Words
                    </button>
                  </div>

                  <div>
                    <label
                      htmlFor="paper-edit-narration"
                      className="block text-[11px] text-slate-400 mb-1"
                    >
                      Active Scene Spoken Transcript (auto-rebuilds word cues)
                    </label>
                    <textarea
                      id="paper-edit-narration"
                      rows={3}
                      value={selectedClip.narration}
                      onChange={(e) => {
                        const nextText = e.target.value;
                        onUpdateProject((p) => ({
                          ...p,
                          videoRevision: p.videoRevision + 1,
                          clips: reflowContiguousClips(
                            p.clips.map((c) =>
                              c.id === selectedClip.id ? { ...c, narration: nextText } : c
                            )
                          ),
                        }));
                      }}
                      className="w-full px-3 py-2 text-xs text-slate-100 bg-[#0B0E14] border border-[#1E2636] rounded-lg focus:outline-none focus:border-amber-400 resize-none"
                    />
                  </div>

                  <div className="pt-2 border-t border-[#1E2636] space-y-2">
                    <label
                      htmlFor="marker-label-field"
                      className="block text-[11px] text-slate-400"
                    >
                      SMPTE Sequence Markers ({(project.markers ?? []).length})
                    </label>
                    <div className="flex items-center gap-2">
                      <input
                        id="marker-label-field"
                        type="text"
                        value={markerLabelInput}
                        onChange={(e) => setMarkerLabelInput(e.target.value)}
                        placeholder="Hook / Chapter / SFX cue..."
                        className="flex-1 px-2.5 py-1.5 text-xs text-slate-100 bg-[#0B0E14] border border-[#1E2636] rounded-md"
                      />
                      <button
                        type="button"
                        onClick={handleDropMarkerAtPlayhead}
                        className="px-2.5 py-1.5 text-xs font-medium text-slate-200 bg-[#0B0E14] border border-[#1E2636] rounded-md hover:border-amber-400/50 transition-colors whitespace-nowrap shrink-0"
                      >
                        Pin @ Playhead
                      </button>
                    </div>

                    {(project.markers ?? []).length > 0 && (
                      <div className="divide-y divide-[#1E2636] max-h-28 overflow-y-auto">
                        {(project.markers ?? []).map((m) => (
                          <div
                            key={m.id}
                            className="py-1.5 flex items-center justify-between gap-2 text-xs"
                          >
                            <button
                              type="button"
                              onClick={() => seekToFlicks(m.timeFlicks)}
                              className="text-left truncate text-slate-300 hover:text-amber-300 font-mono tabular-nums"
                            >
                              {formatSmpteTimecode(m.timeFlicks, project.fps)} · {m.label}
                            </button>
                            <button
                              type="button"
                              onClick={() =>
                                onUpdateProject((p) => removeSequenceMarker(p, m.id))
                              }
                              aria-label={`Remove marker ${m.label}`}
                              className="text-[11px] text-slate-500 hover:text-red-300 whitespace-nowrap shrink-0"
                            >
                              Remove
                            </button>
                          </div>
                        ))}
                      </div>
                    )}
                  </div>
                </div>
              )}
            </>
          )}
        </aside>
      </div>

      {/* Multi-Track Flicks Timeline */}
      <section
        aria-labelledby="multitrack-timeline-heading"
        className="bg-[#121721] border border-[#1E2636] rounded-xl p-5 space-y-4"
      >
        <div className="flex items-center justify-between gap-4">
          <h2
            id="multitrack-timeline-heading"
            className="font-display text-sm font-semibold text-slate-200"
          >
            Multi-Track Q-Map Sequence ({project.clips.length} Clips · Zero-Drift Integer Flicks)
          </h2>
          <span className="text-xs font-mono tabular-nums text-slate-400">
            Click any clip or marker to jump playhead &amp; inspect
          </span>
        </div>

        {(project.markers ?? []).length > 0 && (
          <div className="flex flex-wrap items-center gap-2 pb-1 border-b border-[#1E2636]">
            <span className="text-[11px] font-mono text-slate-400">M1 · Markers:</span>
            {(project.markers ?? []).map((mkr) => (
              <button
                key={mkr.id}
                type="button"
                onClick={() => seekToFlicks(mkr.timeFlicks)}
                className="px-2.5 py-1 text-[11px] font-mono tabular-nums text-amber-300 bg-[#0B0E14] border border-[#1E2636] rounded hover:border-amber-400/60 transition-colors whitespace-nowrap shrink-0"
              >
                {formatSmpteTimecode(mkr.timeFlicks, project.fps)} · {mkr.label}
              </button>
            ))}
          </div>
        )}

        {/* Track 1: V1 Video & Camera Rigs */}
        <div className="space-y-2">
          <div className="text-xs font-mono text-slate-400">V1 · Picture &amp; Virtual Camera Rig</div>
          <div className="flex gap-1.5 overflow-x-auto pb-1">
            {project.clips.map((clip) => {
              const widthPct = Math.max(
                14,
                (clip.durationFlicks / Math.max(1, totalFlicks)) * 100
              );
              const isSelected = clip.id === selectedClip?.id;
              return (
                <button
                  key={clip.id}
                  type="button"
                  style={{ flexBasis: `${widthPct}%` }}
                  onClick={() => {
                    setSelectedClipId(clip.id);
                    seekToFlicks(clip.startFlicks + secondsToFlicks(0.25));
                  }}
                  className={`flex-grow min-w-[165px] text-left p-3 rounded-lg border transition-colors ${
                    isSelected
                      ? 'bg-amber-500/12 border-amber-400 text-slate-100'
                      : 'bg-[#0B0E14] border-[#1E2636] text-slate-300 hover:border-slate-700'
                  }`}
                >
                  <p className="text-xs font-semibold truncate">{clip.title}</p>
                  <div className="flex items-center gap-1.5 mt-1 text-[11px] text-slate-400 font-mono tabular-nums truncate">
                    <span>{flicksToSeconds(clip.durationFlicks).toFixed(1)}s</span>
                    <span aria-hidden="true">·</span>
                    <span className="truncate">{clip.cameraRig}</span>
                  </div>
                </button>
              );
            })}
          </div>
        </div>

        {/* Track 2: C1 Word-Aligned Kinetic Captions */}
        <div className="space-y-1.5">
          <div className="text-xs font-mono text-slate-400">
            C1 · Grapheme Word Cues ({project.captionStyle})
          </div>
          <div className="flex gap-1.5 overflow-x-auto">
            {project.clips.map((clip) => {
              const widthPct = Math.max(
                14,
                (clip.durationFlicks / Math.max(1, totalFlicks)) * 100
              );
              return (
                <div
                  key={`cap_${clip.id}`}
                  style={{ flexBasis: `${widthPct}%` }}
                  className="flex-grow min-w-[165px] px-3 py-2 rounded bg-[#0B0E14] border border-[#1E2636] text-[11px] text-slate-400 truncate"
                >
                  {clip.wordCues.length} words · "{clip.narration}"
                </div>
              );
            })}
          </div>
        </div>

        {/* Track 3: A1 Voiceover + J-Cut & A2 Auto-Ducked BGM */}
        <div className="space-y-1.5">
          <div className="text-xs font-mono text-slate-400">
            A1/A2 · 48kHz Voiceover J-Cuts &amp; Sidechain-Ducked Score ({project.audioMix.targetLufs} LUFS)
          </div>
          <div className="flex gap-1.5 overflow-x-auto">
            {project.clips.map((clip) => {
              const widthPct = Math.max(
                14,
                (clip.durationFlicks / Math.max(1, totalFlicks)) * 100
              );
              return (
                <div
                  key={`aud_${clip.id}`}
                  style={{ flexBasis: `${widthPct}%` }}
                  className="flex-grow min-w-[165px] px-3 py-1.5 rounded bg-[#0B0E14] border border-[#1E2636] flex items-center justify-between text-[11px] font-mono tabular-nums text-slate-400"
                >
                  <span>
                    {clip.voiceAudioDataUrl ? `WAV (${clip.voiceName})` : 'Cue Ready'}
                  </span>
                  <span>J-Cut -{clip.jCutLeadMs}ms</span>
                </div>
              );
            })}
          </div>
        </div>
      </section>

      {/* Git-Style Named Version Snapshots & Structural Diffs */}
      <section
        aria-labelledby="version-snapshots-heading"
        className="bg-[#121721] border border-[#1E2636] rounded-xl p-5 space-y-4"
      >
        <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-3">
          <div className="space-y-0.5">
            <h2
              id="version-snapshots-heading"
              className="font-display text-sm font-semibold text-slate-200 inline-flex items-center gap-1.5"
            >
              <GitBranch className="w-4 h-4 text-amber-400" aria-hidden="true" />
              Immutable Timeline Snapshots &amp; Structural Diffs
            </h2>
            <p className="text-xs text-slate-400">
              Checkpoint cuts before client review, compare scene/camera/duration deltas, and restore any revision non-destructively.
            </p>
          </div>

          <div className="flex items-center gap-2">
            <label htmlFor="snapshot-label-input" className="sr-only">
              Snapshot Label
            </label>
            <input
              id="snapshot-label-input"
              type="text"
              value={snapshotLabel}
              onChange={(e) => setSnapshotLabel(e.target.value)}
              placeholder={`v${snapshots.length + 1} · Producer Cut`}
              className="px-3 py-1.5 text-xs text-slate-100 bg-[#0B0E14] border border-[#1E2636] rounded-lg focus:outline-none focus:border-amber-400"
            />
            <button
              type="button"
              onClick={handleSaveSnapshot}
              className="px-3.5 py-1.5 text-xs font-semibold text-amber-300 bg-amber-500/12 border border-amber-400/40 rounded-lg hover:bg-amber-500/20 transition-colors whitespace-nowrap shrink-0"
            >
              Save Snapshot
            </button>
          </div>
        </div>

        <div className="divide-y divide-[#1E2636] border-t border-[#1E2636]">
          {snapshots.map((snap) => {
            const diff = computeSnapshotDiff(snap.state, project);
            const isIdentical = diff.summary === 'Identical to active timeline';

            return (
              <div
                key={snap.snapshotId}
                className="py-2.5 flex flex-wrap items-center justify-between gap-3 text-xs"
              >
                <div className="flex flex-wrap items-center gap-2 min-w-0">
                  <span className="font-semibold text-slate-100">{snap.label}</span>
                  <span className="text-slate-400 font-mono tabular-nums">
                    · r{snap.revision} · {snap.clipCount} clips · {snap.totalDurationSec.toFixed(1)}s
                  </span>
                </div>

                <div className="flex items-center gap-3">
                  <span
                    className={`font-mono tabular-nums ${
                      isIdentical ? 'text-emerald-400' : 'text-amber-300'
                    }`}
                  >
                    {diff.summary}
                  </span>
                  <button
                    type="button"
                    disabled={isIdentical}
                    onClick={() => {
                      onUpdateProject(() => JSON.parse(JSON.stringify(snap.state)));
                      seekToFlicks(0);
                      setEditorNotice(`Restored snapshot "${snap.label}".`);
                    }}
                    aria-label={`Restore snapshot ${snap.label}`}
                    className="inline-flex items-center gap-1 px-2.5 py-1 text-xs font-medium text-slate-200 bg-[#0B0E14] border border-[#1E2636] rounded-md hover:border-amber-400/60 disabled:opacity-40 transition-colors whitespace-nowrap shrink-0"
                  >
                    <RotateCcw className="w-3 h-3" aria-hidden="true" />
                    Restore
                  </button>
                </div>
              </div>
            );
          })}
        </div>
      </section>
    </div>
  );
}

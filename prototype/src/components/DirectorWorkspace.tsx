import { useEffect, useMemo, useRef, useState } from 'react';
import {
  CAMERA_RIG_CATALOG,
  evaluateSceneCamerasBaseline,
} from '../engine/directorSim';
import { applyCameraRigToClip } from '../engine/timelineStore';
import {
  CameraCandidateEvaluation,
  CameraRigId,
  ProjectState,
  TimelineClip,
} from '../engine/types';
import { compileCinemaShotPacket } from '../engine/studioOps';
import { renderProjectFrame } from '../utils/canvasRenderer';
import { AlertTriangle, Box, Camera, Check, Copy, Loader2, Sparkles } from 'lucide-react';

interface DirectorWorkspaceProps {
  project: ProjectState;
  imageCache: Map<string, HTMLImageElement>;
  onUpdateProject: (updater: (prev: ProjectState) => ProjectState) => void;
  onOpenSoundstage: (sceneIndex: number) => void;
}

interface CameraTileCanvasProps {
  project: ProjectState;
  clip: TimelineClip;
  rigId: CameraRigId;
  scrubProgress: number;
  imageCache: Map<string, HTMLImageElement>;
}

function CameraTileCanvas({
  project,
  clip,
  rigId,
  scrubProgress,
  imageCache,
}: CameraTileCanvasProps) {
  const ref = useRef<HTMLCanvasElement | null>(null);

  useEffect(() => {
    if (ref.current) {
      renderProjectFrame(ref.current, imageCache, project, 0, {
        overrideClip: clip,
        overrideCameraRig: rigId,
        overrideProgress01: scrubProgress,
        compactMonitorMode: true,
      });
    }
  }, [project, clip, rigId, scrubProgress, imageCache]);

  return (
    <canvas
      ref={ref}
      className="w-full aspect-video rounded-md bg-[#07090E] block"
    />
  );
}

export function DirectorWorkspace({
  project,
  imageCache,
  onUpdateProject,
  onOpenSoundstage,
}: DirectorWorkspaceProps) {
  const [selectedSceneIdx, setSelectedSceneIdx] = useState<number>(0);
  const [focusedRig, setFocusedRig] = useState<CameraRigId | null>(null);
  const [scrubProgress, setScrubProgress] = useState<number>(0.45);
  const [aiOverrides, setAiOverrides] = useState<
    Record<string, { score: number; rationale: string }>
  >({});
  const [directorSummary, setDirectorSummary] = useState<string | null>(null);
  const [isEvaluating, setIsEvaluating] = useState<boolean>(false);
  const [evalError, setEvalError] = useState<string | null>(null);
  const [appliedMessage, setAppliedMessage] = useState<string | null>(null);
  const [copiedPacket, setCopiedPacket] = useState<boolean>(false);

  const safeIdx = Math.max(0, Math.min(project.clips.length - 1, selectedSceneIdx));
  const activeClip = project.clips[safeIdx];
  const prevClip = safeIdx > 0 ? project.clips[safeIdx - 1] : undefined;
  const nextClip =
    safeIdx < project.clips.length - 1 ? project.clips[safeIdx + 1] : undefined;

  const baselineEvaluations = useMemo(() => {
    if (!activeClip) return [];
    return evaluateSceneCamerasBaseline(activeClip, prevClip, nextClip);
  }, [activeClip, prevClip, nextClip]);

  const evaluations: CameraCandidateEvaluation[] = useMemo(() => {
    return baselineEvaluations
      .map((ev) => {
        const override = aiOverrides[`${activeClip?.id}_${ev.rigId}`];
        if (!override) return ev;
        return {
          ...ev,
          overallScore: override.score,
          rationale: override.rationale,
        };
      })
      .sort((a, b) => b.overallScore - a.overallScore);
  }, [baselineEvaluations, aiOverrides, activeClip?.id]);

  const activeEvaluation =
    evaluations.find((e) => e.rigId === (focusedRig ?? evaluations[0]?.rigId)) ??
    evaluations[0];

  const motionPacket = useMemo(() => {
    if (!activeClip || !activeEvaluation) return null;
    return compileCinemaShotPacket(
      activeClip,
      activeEvaluation.rigId,
      project.aspectRatio
    );
  }, [activeClip, activeEvaluation, project.aspectRatio]);

  const handleRunAiCritique = async () => {
    if (!activeClip) return;
    setIsEvaluating(true);
    setEvalError(null);
    setAppliedMessage(null);

    try {
      const resp = await fetch('/api/director/evaluate', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          sceneTitle: activeClip.title,
          narration: activeClip.narration,
          visualPrompt: activeClip.visualPrompt,
          prevCameraRig: prevClip?.cameraRig,
          nextCameraRig: nextClip?.cameraRig,
        }),
      });
      const data = await resp.json();
      if (!resp.ok) {
        throw new Error(data.error || 'AI ShotBench critique failed.');
      }

      const nextMap: Record<string, { score: number; rationale: string }> = {
        ...aiOverrides,
      };
      if (Array.isArray(data.evaluations)) {
        for (const item of data.evaluations) {
          if (item.rigId && typeof item.overallScore === 'number') {
            nextMap[`${activeClip.id}_${item.rigId}`] = {
              score: Math.min(99, Math.max(55, Math.round(item.overallScore))),
              rationale: String(item.rationale || ''),
            };
          }
        }
      }
      setAiOverrides(nextMap);
      if (data.recommendedRigId) {
        setFocusedRig(data.recommendedRigId as CameraRigId);
      }
      setDirectorSummary(String(data.directorSummary || 'Completed 6-camera ShotBench critique.'));
    } catch (err) {
      setEvalError(err instanceof Error ? err.message : 'Unable to evaluate cameras.');
    } finally {
      setIsEvaluating(false);
    }
  };

  const handleApplyCameraRig = (evalItem: CameraCandidateEvaluation) => {
    if (!activeClip) return;
    onUpdateProject((prev) =>
      applyCameraRigToClip(
        prev,
        activeClip.id,
        evalItem.rigId,
        evalItem.overallScore,
        evalItem.rationale
      )
    );
    setAppliedMessage(
      `Locked "${evalItem.label}" onto ${activeClip.title} (Revision r${
        project.videoRevision + 1
      }).`
    );
  };

  if (!activeClip) return null;

  return (
    <div className="max-w-[1400px] mx-auto px-6 py-8 space-y-8">
      <div className="flex flex-col lg:flex-row lg:items-end justify-between gap-6 pb-6 border-b border-[#1E2636]">
        <div className="space-y-2 max-w-2xl">
          <p className="text-xs font-medium text-slate-400">
            AI Direction Guidance &amp; 6-Camera Blocking Simulator
          </p>
          <h1 className="font-display text-2xl sm:text-3xl font-semibold text-slate-100 tracking-tight [text-wrap:balance]">
            Multi-Angle Cinematography Monitor
          </h1>
          <p className="text-sm text-slate-400">
            Simulate 6 focal lengths and camera trajectories on any beat before rendering video, checking 180° screen continuity and ShotBench framing rules.
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-3">
          <div>
            <label htmlFor="director-scene-select" className="sr-only">
              Select Scene to Direct
            </label>
            <select
              id="director-scene-select"
              value={safeIdx}
              onChange={(e) => {
                setSelectedSceneIdx(Number(e.target.value));
                setFocusedRig(null);
                setAppliedMessage(null);
              }}
              className="px-3.5 py-2 text-xs font-medium text-slate-100 bg-[#121721] border border-[#1E2636] rounded-lg focus:outline-none focus:border-amber-400"
            >
              {project.clips.map((c, idx) => (
                <option key={c.id} value={idx}>
                  {c.title} (Current: {c.cameraRig})
                </option>
              ))}
            </select>
          </div>

          <button
            type="button"
            onClick={() => onOpenSoundstage(safeIdx)}
            className="inline-flex items-center gap-2 px-4 py-2 text-xs font-semibold text-slate-100 bg-[#121721] border border-amber-400/50 rounded-lg hover:bg-amber-500/10 transition-colors whitespace-nowrap shrink-0"
          >
            <Box className="w-3.5 h-3.5 text-amber-400" aria-hidden="true" />
            Launch 3D Soundstage
          </button>

          <button
            type="button"
            disabled={isEvaluating}
            onClick={handleRunAiCritique}
            className="inline-flex items-center gap-2 px-4 py-2 text-xs font-semibold text-slate-950 bg-amber-400 rounded-lg hover:bg-amber-300 disabled:opacity-60 transition-colors whitespace-nowrap shrink-0"
          >
            {isEvaluating ? (
              <>
                <Loader2 className="w-3.5 h-3.5 animate-spin" aria-hidden="true" />
                Scoring 6 Angles...
              </>
            ) : (
              <>
                <Sparkles className="w-3.5 h-3.5" aria-hidden="true" />
                Run AI ShotBench Critique
              </>
            )}
          </button>
        </div>
      </div>

      {evalError && (
        <p role="alert" className="text-xs text-red-400">
          {evalError}
        </p>
      )}
      {directorSummary && (
        <p role="status" className="text-sm text-amber-200 bg-[#121721] border border-[#1E2636] rounded-lg px-4 py-3">
          Director Note: {directorSummary}
        </p>
      )}

      <div className="grid grid-cols-1 lg:grid-cols-12 gap-8 items-start">
        {/* 6-Up Virtual Camera Monitor Grid */}
        <div className="lg:col-span-8 space-y-4">
          <div className="flex flex-wrap items-center justify-between gap-4 bg-[#121721] border border-[#1E2636] rounded-xl px-4 py-3">
            <span className="text-xs font-medium text-slate-300">
              Camera Trajectory Scrub (Start → End Keyframe)
            </span>
            <div className="flex items-center gap-3 w-full sm:w-64">
              <label htmlFor="camera-trajectory-slider" className="sr-only">
                Camera Trajectory Progress
              </label>
              <input
                id="camera-trajectory-slider"
                type="range"
                min={0}
                max={100}
                value={Math.round(scrubProgress * 100)}
                onChange={(e) => setScrubProgress(Number(e.target.value) / 100)}
                className="flex-1 accent-amber-400"
              />
              <span className="text-xs font-mono tabular-nums text-slate-300">
                {Math.round(scrubProgress * 100)}%
              </span>
            </div>
          </div>

          <div className="grid grid-cols-1 sm:grid-cols-2 xl:grid-cols-3 gap-4">
            {evaluations.map((ev, rankIdx) => {
              const isSelectedForInspect = activeEvaluation?.rigId === ev.rigId;
              const isAppliedOnClip = activeClip.cameraRig === ev.rigId;

              return (
                <div
                  key={ev.rigId}
                  className={`bg-[#121721] rounded-xl p-3.5 border transition-colors space-y-3 ${
                    isSelectedForInspect
                      ? 'border-amber-400'
                      : 'border-[#1E2636] hover:border-slate-700'
                  }`}
                >
                  <button
                    type="button"
                    onClick={() => setFocusedRig(ev.rigId)}
                    className="w-full text-left space-y-2.5 focus:outline-none"
                  >
                    <CameraTileCanvas
                      project={project}
                      clip={activeClip}
                      rigId={ev.rigId}
                      scrubProgress={scrubProgress}
                      imageCache={imageCache}
                    />

                    <div className="space-y-1">
                      <div className="flex items-center justify-between gap-2">
                        <span className="text-xs font-semibold text-slate-100 truncate">
                          {rankIdx === 0 ? `Recommended · ${ev.label}` : ev.label}
                        </span>
                        <span className="text-xs font-mono tabular-nums font-semibold text-amber-300 shrink-0">
                          {ev.overallScore}/100
                        </span>
                      </div>
                      <div className="flex items-center gap-1.5 text-[11px] text-slate-400 font-mono tabular-nums">
                        <span>{ev.focalLengthMm}mm</span>
                        <span aria-hidden="true">·</span>
                        <span className={ev.continuityOk ? 'text-emerald-400' : 'text-amber-400'}>
                          {ev.continuityOk ? '180° Axis Clear' : '180° Axis Warning'}
                        </span>
                      </div>
                    </div>
                  </button>

                  <button
                    type="button"
                    onClick={() => handleApplyCameraRig(ev)}
                    className={`w-full inline-flex items-center justify-center gap-1.5 px-3 py-1.5 text-xs font-medium rounded-lg border transition-colors whitespace-nowrap ${
                      isAppliedOnClip
                        ? 'bg-emerald-950/50 border-emerald-700/60 text-emerald-300'
                        : 'bg-[#0B0E14] border-[#1E2636] text-slate-200 hover:border-amber-400/60'
                    }`}
                  >
                    {isAppliedOnClip ? (
                      <>
                        <Check className="w-3.5 h-3.5" aria-hidden="true" />
                        Active on Timeline
                      </>
                    ) : (
                      <>
                        <Camera className="w-3.5 h-3.5" aria-hidden="true" />
                        Apply Camera to Scene
                      </>
                    )}
                  </button>
                </div>
              );
            })}
          </div>
        </div>

        {/* Right: 8-Dimension ShotBench Inspector & 180-Degree Continuity */}
        <aside className="lg:col-span-4 bg-[#121721] border border-[#1E2636] rounded-xl p-6 space-y-5">
          {activeEvaluation && (
            <>
              <div className="space-y-1.5 pb-4 border-b border-[#1E2636]">
                <p className="text-xs text-slate-400">ShotBench Cinematography Breakdown</p>
                <h2 className="font-display text-lg font-semibold text-slate-100">
                  {activeEvaluation.label}
                </h2>
                <p className="text-xs text-slate-300 leading-relaxed">
                  {activeEvaluation.rationale}
                </p>
              </div>

              {!activeEvaluation.continuityOk && activeEvaluation.continuityWarning && (
                <div className="flex items-start gap-2.5 p-3 rounded-lg bg-amber-950/30 border border-amber-700/40 text-xs text-amber-200">
                  <AlertTriangle className="w-4 h-4 shrink-0 mt-0.5 text-amber-400" aria-hidden="true" />
                  <span>{activeEvaluation.continuityWarning}</span>
                </div>
              )}

              <div className="space-y-2.5">
                {activeEvaluation.dimensions.map((dim) => (
                  <div key={dim.dimension} className="space-y-1">
                    <div className="flex items-center justify-between text-xs">
                      <span className="text-slate-300">{dim.dimension}</span>
                      <span className="font-mono tabular-nums text-slate-200">{dim.score}</span>
                    </div>
                    <div className="h-1.5 rounded-full bg-[#0B0E14] overflow-hidden">
                      <div
                        className="h-full bg-amber-400 rounded-full"
                        style={{ width: `${dim.score}%` }}
                      />
                    </div>
                  </div>
                ))}
              </div>

              <div className="pt-4 border-t border-[#1E2636] space-y-2 text-xs text-slate-400">
                <p className="font-medium text-slate-300">Adjacent Cut Continuity Context</p>
                <p>
                  Prev ({prevClip ? prevClip.title : 'Start of Film'}):{' '}
                  <span className="font-mono text-slate-200">
                    {prevClip ? CAMERA_RIG_CATALOG[prevClip.cameraRig].label : 'None'}
                  </span>
                </p>
                <p>
                  Next ({nextClip ? nextClip.title : 'End of Film'}):{' '}
                  <span className="font-mono text-slate-200">
                    {nextClip ? CAMERA_RIG_CATALOG[nextClip.cameraRig].label : 'None'}
                  </span>
                </p>
              </div>

              {motionPacket && (
                <div className="pt-4 border-t border-[#1E2636] space-y-2.5">
                  <div className="flex items-center justify-between gap-2">
                    <span className="text-xs font-medium text-slate-200">
                      Cinema I2V Motion Prompt Packet
                    </span>
                    <button
                      type="button"
                      onClick={() => {
                        navigator.clipboard?.writeText(motionPacket.compiledPrompt);
                        setCopiedPacket(true);
                        setTimeout(() => setCopiedPacket(false), 1800);
                      }}
                      className="inline-flex items-center gap-1 px-2.5 py-1 text-[11px] font-medium text-slate-200 bg-[#0B0E14] border border-[#1E2636] rounded-md hover:border-amber-400/60 transition-colors whitespace-nowrap shrink-0"
                    >
                      <Copy className="w-3 h-3" aria-hidden="true" />
                      {copiedPacket ? 'Copied' : 'Copy Motion Prompt'}
                    </button>
                  </div>
                  <p className="text-[11px] font-mono text-amber-300">
                    {motionPacket.motionTrajectory} · {motionPacket.aspectRatio}
                  </p>
                  <p className="text-[11px] font-mono text-slate-300 bg-[#0B0E14] border border-[#1E2636] rounded-lg p-3 leading-relaxed">
                    {motionPacket.compiledPrompt}
                  </p>
                </div>
              )}

              {appliedMessage && (
                <p role="status" className="text-xs text-emerald-400">
                  {appliedMessage}
                </p>
              )}
            </>
          )}
        </aside>
      </div>
    </div>
  );
}

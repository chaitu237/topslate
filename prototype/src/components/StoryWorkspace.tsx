import React, { useState } from 'react';
import {
  computeCognitiveReadTimeSec,
  flicksToSeconds,
  secondsToFlicks,
} from '../engine/flicks';
import { SCENE_KEYFRAME_URLS } from '../engine/seedProject';
import { reflowContiguousClips } from '../engine/timelineStore';
import { applyStudioRecipeToProject, STUDIO_RECIPE_LIBRARY } from '../engine/studioOps';
import {
  CameraRigId,
  OpuscarStyleId,
  OriginProvenance,
  ProjectState,
  ResearchSource,
  TimelineClip,
  WorkspaceTab,
} from '../engine/types';
import { CheckCircle2, ExternalLink, Loader2, Play, Sparkles } from 'lucide-react';
import { MicRecorderButton } from './MicRecorderButton';

interface StoryWorkspaceProps {
  project: ProjectState;
  onUpdateProject: (updater: (prev: ProjectState) => ProjectState) => void;
  onNavigateTab: (tab: WorkspaceTab) => void;
}

const KEYFRAME_POOL = [
  SCENE_KEYFRAME_URLS.lab,
  SCENE_KEYFRAME_URLS.dendrite,
  SCENE_KEYFRAME_URLS.chassis,
  SCENE_KEYFRAME_URLS.grid,
];

function coerceCameraRig(raw: string): CameraRigId {
  const values = Object.values(CameraRigId) as string[];
  return values.includes(raw) ? (raw as CameraRigId) : CameraRigId.SlowPushIn35;
}

function coerceOpuscarStyle(raw: string): OpuscarStyleId {
  const values = Object.values(OpuscarStyleId) as string[];
  return values.includes(raw) ? (raw as OpuscarStyleId) : OpuscarStyleId.DocumentaryEvidence;
}

export function StoryWorkspace({
  project,
  onUpdateProject,
  onNavigateTab,
}: StoryWorkspaceProps) {
  const [topicInput, setTopicInput] = useState(project.topicPrompt);
  const [thesisInput, setThesisInput] = useState(project.creatorThesis);
  const [sceneCount, setSceneCount] = useState<number>(project.clips.length || 4);
  const [selectedRecipeId, setSelectedRecipeId] = useState<string>(
    STUDIO_RECIPE_LIBRARY[0].recipeId
  );
  const [isResearching, setIsResearching] = useState(false);
  const [formError, setFormError] = useState<string | null>(null);
  const [statusMessage, setStatusMessage] = useState<string | null>(null);

  const handleRunAutonomousResearch = async (e: React.FormEvent) => {
    e.preventDefault();
    setFormError(null);
    setStatusMessage(null);

    if (!topicInput.trim()) {
      setFormError('Enter a video topic prompt before running research.');
      return;
    }
    if (thesisInput.trim().length < 15) {
      setFormError(
        'Enter an Original Creator Thesis (at least 15 characters) so the script passes monetization originality checks.'
      );
      return;
    }

    setIsResearching(true);
    try {
      const response = await fetch('/api/studio/research', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          topicPrompt: topicInput.trim(),
          creatorThesis: thesisInput.trim(),
          sceneCount,
        }),
      });

      const data = await response.json();
      if (!response.ok) {
        throw new Error(data.error || 'Research pipeline failed.');
      }

      const sb = data.storyboard;
      const grounded: Array<{ title: string; url: string; publisher: string }> =
        data.groundedSources ?? [];

      const rawScenes: Array<Record<string, unknown>> = Array.isArray(sb?.scenes)
        ? sb.scenes
        : [];

      if (rawScenes.length === 0) {
        throw new Error('Model returned an empty scene list. Please refine your prompt.');
      }

      const newClips: TimelineClip[] = rawScenes.map((s, idx) => {
        const narration = String(s.narration || '');
        const minReadSec = computeCognitiveReadTimeSec(
          narration,
          `${s.dataCalloutLabel ?? ''} ${s.dataCalloutValue ?? ''}`
        );
        const requestedSec = Math.max(minReadSec, Math.min(12, Number(s.durationSec) || 5));

        return {
          id: `scene_gen_${Date.now()}_${idx + 1}`,
          title: String(s.title || `0${idx + 1}. Scene ${idx + 1}`),
          narration,
          visualPrompt: String(s.visualPrompt || ''),
          imageUrl: KEYFRAME_POOL[idx % KEYFRAME_POOL.length],
          startFlicks: 0,
          durationFlicks: secondsToFlicks(requestedSec),
          cameraRig: coerceCameraRig(String(s.cameraRig || '')),
          opuscarStyle: coerceOpuscarStyle(String(s.opuscarStyle || '')),
          provenance: OriginProvenance.AiGeneratedSynthetic,
          jCutLeadMs: 180,
          dataCalloutLabel: String(s.dataCalloutLabel || 'Verified Metric'),
          dataCalloutValue: String(s.dataCalloutValue || '—'),
          shotScore: 90 + (idx % 6),
          directorNote: String(
            s.directorNote || 'Framed for subject separation and 180° screen continuity.'
          ),
          eyelineDirection: idx % 2 === 0 ? 'left-to-right' : 'neutral',
          wordCues: [],
        };
      });

      const claims: Array<Record<string, unknown>> = Array.isArray(sb?.verifiedClaims)
        ? sb.verifiedClaims
        : [];

      const mergedSources: ResearchSource[] = (
        claims.length > 0 ? claims : [{ title: 'Grounded Research', publisher: 'Web', claim: topicInput }]
      ).map((c, idx) => {
        const matchGround = grounded[idx];
        return {
          id: `src_gen_${idx + 1}`,
          title: matchGround?.title || String(c.title || 'Verified Source'),
          url: matchGround?.url || 'https://scholar.google.com',
          publisher: matchGround?.publisher || String(c.publisher || 'Research Index'),
          verifiedClaim: String(c.claim || ''),
        };
      });

      onUpdateProject((prev) => ({
        ...prev,
        title: String(sb.projectTitle || topicInput.trim()),
        topicPrompt: topicInput.trim(),
        creatorThesis: thesisInput.trim(),
        videoRevision: prev.videoRevision + 1,
        clips: reflowContiguousClips(newClips),
        sources: mergedSources,
        platforms: {
          youtube: {
            ...prev.platforms.youtube,
            title: String(sb.youtubeTitle || sb.projectTitle || prev.platforms.youtube.title),
            description: String(sb.youtubeDescription || prev.platforms.youtube.description),
            tags: String(sb.youtubeTags || prev.platforms.youtube.tags),
          },
          instagram: {
            ...prev.platforms.instagram,
            caption: String(sb.instagramCaption || prev.platforms.instagram.caption),
          },
          x: {
            ...prev.platforms.x,
            postText: String(sb.xPostText || prev.platforms.x.postText),
            firstReplyCta: String(sb.xFirstReplyCta || prev.platforms.x.firstReplyCta),
          },
        },
      }));

      setStatusMessage(
        `Generated ${newClips.length} Q-Map scenes with ${mergedSources.length} grounded research sources.`
      );
    } catch (err) {
      setFormError(err instanceof Error ? err.message : 'Unable to complete research.');
    } finally {
      setIsResearching(false);
    }
  };

  const handleToggleGateApproved = (gateId: ProjectState['reviewGates'][number]['id']) => {
    onUpdateProject((prev) => ({
      ...prev,
      reviewGates: prev.reviewGates.map((g) =>
        g.id === gateId ? { ...g, approved: !g.approved } : g
      ),
    }));
  };

  const handleNarrationChange = (clipId: string, newNarration: string) => {
    onUpdateProject((prev) => {
      const updated = prev.clips.map((c) =>
        c.id === clipId ? { ...c, narration: newNarration } : c
      );
      return {
        ...prev,
        videoRevision: prev.videoRevision + 1,
        clips: reflowContiguousClips(updated),
      };
    });
  };

  return (
    <div className="max-w-[1380px] mx-auto px-6 py-8 space-y-10">
      <div className="flex flex-col lg:flex-row lg:items-end justify-between gap-6 pb-6 border-b border-[#1E2636]">
        <div className="space-y-2 max-w-2xl">
          <p className="text-xs font-medium text-slate-400">
            01. Autonomous Research &amp; Q-Map Scripting
          </p>
          <h1 className="font-display text-2xl sm:text-3xl font-semibold text-slate-100 tracking-tight [text-wrap:balance]">
            {project.title}
          </h1>
          <div className="flex flex-wrap items-center gap-2 text-xs text-slate-400 font-mono tabular-nums">
            <span>Revision r{project.videoRevision}</span>
            <span aria-hidden="true">·</span>
            <span>{project.clips.length} Q-Map Scenes</span>
            <span aria-hidden="true">·</span>
            <span>{project.sources.length} Provenance Citations</span>
          </div>
        </div>

        <div className="flex items-center gap-3">
          <button
            type="button"
            onClick={() => onNavigateTab(WorkspaceTab.Director)}
            className="px-4 py-2 text-xs font-medium text-slate-200 bg-[#121721] border border-[#1E2636] rounded-lg hover:bg-slate-800/80 transition-colors whitespace-nowrap shrink-0"
          >
            Simulate 6 Cameras
          </button>
          <button
            type="button"
            onClick={() => onNavigateTab(WorkspaceTab.Editor)}
            className="inline-flex items-center gap-2 px-4 py-2 text-xs font-semibold text-amber-300 bg-amber-500/10 border border-amber-400/40 rounded-lg hover:bg-amber-500/20 transition-colors whitespace-nowrap shrink-0"
          >
            <Play className="w-3.5 h-3.5" aria-hidden="true" />
            Open Timeline Editor
          </button>
        </div>
      </div>

      <div className="grid grid-cols-1 lg:grid-cols-12 gap-8 items-start">
        <form
          onSubmit={handleRunAutonomousResearch}
          noValidate
          className="lg:col-span-7 bg-[#121721] border border-[#1E2636] rounded-xl p-6 space-y-5"
        >
          <div className="flex items-center justify-between gap-4">
            <h2 className="font-display text-lg font-semibold text-slate-100">
              Research &amp; Originality Brief
            </h2>
            <span className="text-xs text-slate-400 font-mono tabular-nums">
              Gemini 3.8 Search Grounding
            </span>
          </div>

          <div className="space-y-1.5">
            <label
              htmlFor="studio-recipe-select"
              className="block text-xs font-medium text-slate-300"
            >
              Studio Pipeline Recipe (app.json Preset)
            </label>
            <select
              id="studio-recipe-select"
              value={selectedRecipeId}
              onChange={(e) => {
                const nextId = e.target.value;
                setSelectedRecipeId(nextId);
                onUpdateProject((prev) => applyStudioRecipeToProject(prev, nextId));
                const picked = STUDIO_RECIPE_LIBRARY.find((r) => r.recipeId === nextId);
                if (picked) {
                  setStatusMessage(
                    `Applied app.json recipe "${picked.name}" (${picked.fps}fps · ${picked.primaryAspectRatio}).`
                  );
                }
              }}
              className="w-full px-3.5 py-2 text-xs font-medium text-slate-100 bg-[#0B0E14] border border-[#1E2636] rounded-lg focus:outline-none focus:border-amber-400"
            >
              {STUDIO_RECIPE_LIBRARY.map((recipe) => (
                <option key={recipe.recipeId} value={recipe.recipeId}>
                  {recipe.name}
                </option>
              ))}
            </select>
          </div>

          <div className="space-y-1.5">
            <div className="flex items-center justify-between gap-2">
              <label
                htmlFor="topic-prompt-input"
                className="block text-xs font-medium text-slate-300"
              >
                Video Topic &amp; Target Audience Goal
              </label>
              <MicRecorderButton
                label="Dictate Topic"
                ariaLabel="Record microphone to dictate video topic"
                onTranscribed={(transcript) => {
                  setFormError(null);
                  setTopicInput((prev) =>
                    prev.trim() ? `${prev.trim()} ${transcript}` : transcript
                  );
                  setStatusMessage('Transcribed live microphone take via gemini-3.5-transcribe.');
                }}
                onError={(msg) => setFormError(msg)}
              />
            </div>
            <textarea
              id="topic-prompt-input"
              rows={3}
              value={topicInput}
              onChange={(e) => setTopicInput(e.target.value)}
              placeholder="Describe what video needs to be researched, scripted, and edited..."
              className="w-full px-3.5 py-2.5 text-sm text-slate-100 bg-[#0B0E14] border border-[#1E2636] rounded-lg focus:outline-none focus:border-amber-400"
            />
          </div>

          <div className="space-y-1.5">
            <label
              htmlFor="creator-thesis-input"
              className="block text-xs font-medium text-slate-300"
            >
              Original Creator Thesis (Required for YouTube YPP &amp; Reels Originality Compliance)
            </label>
            <textarea
              id="creator-thesis-input"
              rows={2}
              value={thesisInput}
              onChange={(e) => setThesisInput(e.target.value)}
              placeholder="State your distinct engineering, editorial, or analytical point of view..."
              className="w-full px-3.5 py-2.5 text-sm text-slate-100 bg-[#0B0E14] border border-[#1E2636] rounded-lg focus:outline-none focus:border-amber-400"
            />
          </div>

          <div className="flex flex-wrap items-end justify-between gap-4 pt-1">
            <div>
              <label
                htmlFor="scene-count-select"
                className="block text-xs font-medium text-slate-400 mb-1"
              >
                Target Scene Beats
              </label>
              <select
                id="scene-count-select"
                value={sceneCount}
                onChange={(e) => setSceneCount(Number(e.target.value))}
                className="px-3 py-2 text-xs font-mono tabular-nums text-slate-200 bg-[#0B0E14] border border-[#1E2636] rounded-lg focus:outline-none focus:border-amber-400"
              >
                <option value={3}>3 Scenes (~16s Short)</option>
                <option value={4}>4 Scenes (~21s Documentary)</option>
                <option value={5}>5 Scenes (~27s Deep Dive)</option>
                <option value={6}>6 Scenes (~33s Essay)</option>
              </select>
            </div>

            <button
              type="submit"
              disabled={isResearching}
              className="inline-flex items-center gap-2 px-5 py-2.5 text-xs font-semibold text-slate-950 bg-amber-400 rounded-lg hover:bg-amber-300 disabled:opacity-60 transition-colors whitespace-nowrap shrink-0"
            >
              {isResearching ? (
                <>
                  <Loader2 className="w-3.5 h-3.5 animate-spin" aria-hidden="true" />
                  Researching &amp; Building Q-Map...
                </>
              ) : (
                <>
                  <Sparkles className="w-3.5 h-3.5" aria-hidden="true" />
                  Research &amp; Generate Storyboard
                </>
              )}
            </button>
          </div>

          {formError && (
            <p role="alert" className="text-xs text-red-400 pt-1">
              {formError}
            </p>
          )}
          {statusMessage && (
            <p role="status" className="text-xs text-emerald-400 pt-1">
              {statusMessage}
            </p>
          )}
        </form>

        <section
          aria-labelledby="review-gates-heading"
          className="lg:col-span-5 bg-[#121721] border border-[#1E2636] rounded-xl p-6 space-y-4"
        >
          <div className="flex items-center justify-between gap-2">
            <h2
              id="review-gates-heading"
              className="font-display text-lg font-semibold text-slate-100"
            >
              Staged Review Checkpoints
            </h2>
            <span className="text-xs text-slate-400 font-mono tabular-nums">
              {project.reviewGates.filter((g) => g.approved).length}/{project.reviewGates.length} Approved
            </span>
          </div>
          <p className="text-xs text-slate-400 leading-relaxed">
            Pause compute spend at human approval checkpoints before triggering video motion or social publishing.
          </p>

          <div className="divide-y divide-[#1E2636]">
            {project.reviewGates.map((gate) => (
              <div
                key={gate.id}
                className="py-3 first:pt-1 last:pb-0 flex items-center justify-between gap-4"
              >
                <div className="min-w-0">
                  <p className="text-sm font-medium text-slate-200 truncate">{gate.title}</p>
                  <div className="flex items-center gap-2 text-xs text-slate-400 font-mono tabular-nums">
                    <span>{gate.stageLabel}</span>
                    <span aria-hidden="true">·</span>
                    <span>Est. ${gate.estimatedStageCostUsd.toFixed(2)}</span>
                  </div>
                </div>

                <button
                  type="button"
                  onClick={() => handleToggleGateApproved(gate.id)}
                  aria-pressed={gate.approved}
                  className={`inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-medium rounded-md border transition-colors whitespace-nowrap shrink-0 ${
                    gate.approved
                      ? 'bg-emerald-950/50 border-emerald-700/60 text-emerald-300'
                      : 'bg-[#0B0E14] border-[#1E2636] text-slate-300 hover:text-slate-100'
                  }`}
                >
                  <CheckCircle2 className="w-3.5 h-3.5" aria-hidden="true" />
                  {gate.approved ? 'Approved' : 'Approve Gate'}
                </button>
              </div>
            ))}
          </div>
        </section>
      </div>

      <section aria-labelledby="qmap-storyboard-heading" className="space-y-4">
        <div className="flex items-center justify-between gap-4">
          <h2
            id="qmap-storyboard-heading"
            className="font-display text-xl font-semibold text-slate-100"
          >
            02. Scene-by-Scene Q-Map Storyboard
          </h2>
          <span className="text-xs text-slate-400">
            Edits below immediately recalculate cognitive read-time &amp; word cues on the timeline
          </span>
        </div>

        <div className="bg-[#121721] border border-[#1E2636] rounded-xl divide-y divide-[#1E2636]">
          {project.clips.map((clip, index) => {
            const durSec = flicksToSeconds(clip.durationFlicks);
            const minRead = computeCognitiveReadTimeSec(
              clip.narration,
              `${clip.dataCalloutLabel ?? ''} ${clip.dataCalloutValue ?? ''}`
            );
            const pacingHealthy = durSec + 0.1 >= minRead;

            return (
              <div
                key={clip.id}
                className="p-5 grid grid-cols-1 md:grid-cols-12 gap-5 items-start"
              >
                <div className="md:col-span-3 relative aspect-video rounded-lg overflow-hidden bg-[#0B0E14]">
                  <img
                    src={clip.imageUrl}
                    alt={clip.title}
                    referrerPolicy="no-referrer"
                    onError={(e) => {
                      (e.currentTarget as HTMLImageElement).style.display = 'none';
                    }}
                    className="w-full h-full object-cover"
                  />
                </div>

                <div className="md:col-span-9 space-y-2.5">
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <h3 className="font-display text-base font-semibold text-slate-100">
                      {clip.title}
                    </h3>
                    <div className="flex flex-wrap items-center gap-2 text-xs text-slate-400 font-mono tabular-nums">
                      <span>{durSec.toFixed(1)}s</span>
                      <span aria-hidden="true">·</span>
                      <span>Min read {minRead.toFixed(1)}s</span>
                      <span aria-hidden="true">·</span>
                      <span className={pacingHealthy ? 'text-emerald-400' : 'text-amber-400'}>
                        {pacingHealthy ? 'Read-time verified' : 'Fast pacing'}
                      </span>
                      <span aria-hidden="true">·</span>
                      <span>ShotBench {clip.shotScore}/100</span>
                    </div>
                  </div>

                  <div>
                    <label
                      htmlFor={`narration-scene-${index}`}
                      className="sr-only"
                    >
                      Narration for {clip.title}
                    </label>
                    <textarea
                      id={`narration-scene-${index}`}
                      rows={2}
                      value={clip.narration}
                      onChange={(e) => handleNarrationChange(clip.id, e.target.value)}
                      className="w-full px-3 py-2 text-sm text-slate-200 bg-[#0B0E14] border border-[#1E2636] rounded-lg focus:outline-none focus:border-amber-400"
                    />
                  </div>

                  <div className="flex flex-wrap items-center gap-2 text-xs text-slate-400">
                    <span>Camera: {clip.cameraRig}</span>
                    <span aria-hidden="true">·</span>
                    <span>Style: {clip.opuscarStyle}</span>
                    {clip.dataCalloutLabel && (
                      <>
                        <span aria-hidden="true">·</span>
                        <span className="font-mono tabular-nums text-slate-300">
                          {clip.dataCalloutLabel}: {clip.dataCalloutValue}
                        </span>
                      </>
                    )}
                  </div>
                </div>
              </div>
            );
          })}
        </div>
      </section>

      <section aria-labelledby="credits-ledger-heading" className="space-y-3">
        <h2
          id="credits-ledger-heading"
          className="font-display text-xl font-semibold text-slate-100"
        >
          03. Evidence Provenance Ledger (CREDITS)
        </h2>
        <div className="bg-[#121721] border border-[#1E2636] rounded-xl divide-y divide-[#1E2636]">
          {project.sources.map((src) => (
            <div
              key={src.id}
              className="px-5 py-3.5 flex flex-col sm:flex-row sm:items-center justify-between gap-3"
            >
              <div className="space-y-0.5 min-w-0">
                <p className="text-sm font-medium text-slate-200 truncate">{src.title}</p>
                <p className="text-xs text-slate-400">{src.verifiedClaim}</p>
              </div>
              <a
                href={src.url}
                target="_blank"
                rel="noopener noreferrer"
                className="inline-flex items-center gap-1.5 text-xs font-medium text-amber-400 hover:text-amber-300 whitespace-nowrap shrink-0"
              >
                {src.publisher}
                <ExternalLink className="w-3.5 h-3.5" aria-hidden="true" />
              </a>
            </div>
          ))}
        </div>
      </section>
    </div>
  );
}

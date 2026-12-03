import { useEffect, useMemo, useState } from 'react';
import {
  applyVideoSpecToProject,
  createInitialTreadleRunState,
  DEFAULT_APP_RECIPE,
  parseVideoSpecMd,
  reconcileTreadleStateWithSpec,
  serializeProjectToVideoSpecMd,
  setVideoSpecApprovalInMarkdown,
  stepTreadleSchedulerTick,
  TreadleNodeStatus,
  TreadleSchedulerRunState,
  validateAppRecipeJson,
} from '../engine/treadleScheduler';
import { ProjectState } from '../engine/types';
import {
  AlertTriangle,
  CheckCircle2,
  Clock,
  Download,
  FileCode2,
  PauseCircle,
  Play,
  RefreshCw,
  RotateCcw,
  Save,
} from 'lucide-react';

interface TreadleSchedulerPanelProps {
  project: ProjectState;
  onUpdateProject: (updater: (prev: ProjectState) => ProjectState) => void;
}

type SpecFileKey =
  | 'video.spec.md'
  | 'app.json'
  | 'specs/schemas/app.schema.json'
  | 'specs/templates/video.spec.md'
  | 'specs/model-radar.json'
  | 'specs/schemas/model-radar.schema.json'
  | 'specs/opuscraft-foundational.yaml'
  | 'specs/ARCHITECTURE_BLUEPRINT.md'
  | 'specs/examples/documentary-shorts.app.json'
  | 'specs/examples/cinema-product-spot.app.json'
  | 'specs/examples/rapid-daily-short.app.json'
  | 'crates/opuscraft-scheduler/src/dag.rs'
  | 'crates/opuscraft-scheduler/src/store.rs';

const SPEC_FILE_TABS: Array<{ key: SpecFileKey; shortLabel: string }> = [
  { key: 'video.spec.md', shortLabel: 'video.spec.md (Active Source of Truth)' },
  { key: 'app.json', shortLabel: 'app.json (Canonical Studio Recipe)' },
  { key: 'specs/schemas/app.schema.json', shortLabel: 'app.schema.json (Recipe JSON Schema)' },
  { key: 'specs/templates/video.spec.md', shortLabel: 'video.spec.md (RFC Brief Template)' },
  { key: 'specs/model-radar.json', shortLabel: 'model-radar.json (7D Auto-Discovery Catalog)' },
  { key: 'specs/schemas/model-radar.schema.json', shortLabel: 'model-radar.schema.json (7D Schema)' },
  { key: 'specs/opuscraft-foundational.yaml', shortLabel: 'opuscraft-foundational.yaml' },
  { key: 'specs/ARCHITECTURE_BLUEPRINT.md', shortLabel: 'ARCHITECTURE_BLUEPRINT.md (6-Pillar Plan)' },
  { key: 'specs/examples/documentary-shorts.app.json', shortLabel: 'documentary-shorts.app.json' },
  { key: 'specs/examples/cinema-product-spot.app.json', shortLabel: 'cinema-product-spot.app.json' },
  { key: 'specs/examples/rapid-daily-short.app.json', shortLabel: 'rapid-daily-short.app.json' },
  { key: 'crates/opuscraft-scheduler/src/dag.rs', shortLabel: 'Rust dag.rs (Treadle Workflow)' },
  { key: 'crates/opuscraft-scheduler/src/store.rs', shortLabel: 'Rust store.rs (StateStore & SQLite)' },
];

function formatStatusLabel(status: TreadleNodeStatus): {
  text: string;
  toneClass: string;
} {
  switch (status) {
    case 'completed':
      return { text: 'Completed', toneClass: 'text-emerald-400' };
    case 'suspended_human_approval':
      return { text: 'Suspended · Awaiting Gate', toneClass: 'text-amber-400' };
    case 'invalidated_by_spec_edit':
      return { text: 'Invalidated by Spec Edit', toneClass: 'text-amber-300' };
    case 'running':
      return { text: 'Running', toneClass: 'text-sky-400' };
    case 'failed':
      return { text: 'Failed', toneClass: 'text-red-400' };
    default:
      return { text: 'Pending', toneClass: 'text-slate-400' };
  }
}

export function TreadleSchedulerPanel({
  project,
  onUpdateProject,
}: TreadleSchedulerPanelProps) {
  const initialSpecText = useMemo(
    () => serializeProjectToVideoSpecMd(project, { approved: false }),
    // eslint-disable-next-line react-hooks/exhaustive-deps
    []
  );

  const [videoSpecText, setVideoSpecText] = useState<string>(initialSpecText);
  const [bundleFiles, setBundleFiles] = useState<Record<string, string>>({
    'video.spec.md': initialSpecText,
    'specs/examples/documentary-shorts.app.json': JSON.stringify(DEFAULT_APP_RECIPE, null, 2),
  });
  const [selectedFile, setSelectedFile] = useState<SpecFileKey>('video.spec.md');
  const [statusNotice, setStatusNotice] = useState<string | null>(null);
  const [isSavingSpec, setIsSavingSpec] = useState<boolean>(false);

  const parsedSpec = useMemo(() => parseVideoSpecMd(videoSpecText), [videoSpecText]);

  const [dagRun, setDagRun] = useState<TreadleSchedulerRunState>(() =>
    createInitialTreadleRunState(parseVideoSpecMd(initialSpecText))
  );

  // Load canonical on-disk YAML/JSON/Rust specification bundle from Express backend
  useEffect(() => {
    let cancelled = false;
    fetch('/api/specs/bundle')
      .then((r) => (r.ok ? r.json() : null))
      .then((data) => {
        if (cancelled || !data?.files) return;
        setBundleFiles(data.files as Record<string, string>);
        if (typeof data.videoSpecMd === 'string' && data.videoSpecMd.trim()) {
          setVideoSpecText(data.videoSpecMd);
          const diskParsed = parseVideoSpecMd(data.videoSpecMd);
          if (diskParsed.valid) {
            setDagRun((prev) => reconcileTreadleStateWithSpec(prev, diskParsed));
          }
        }
      })
      .catch(() => {
        // Keep local fallback seamlessly if offline
      });

    return () => {
      cancelled = true;
    };
  }, []);

  // Reconcile Treadle DAG whenever `video.spec.md` content digest changes
  const reconciledRun = useMemo(
    () => reconcileTreadleStateWithSpec(dagRun, parsedSpec),
    [dagRun, parsedSpec]
  );

  const appRecipeValidation = useMemo(() => {
    const rawAppJson =
      bundleFiles['app.json'] ??
      bundleFiles['specs/examples/documentary-shorts.app.json'] ??
      JSON.stringify(DEFAULT_APP_RECIPE, null, 2);
    return validateAppRecipeJson(rawAppJson);
  }, [bundleFiles]);

  const persistVideoSpecToDisk = async (nextContent: string) => {
    setIsSavingSpec(true);
    try {
      const resp = await fetch('/api/specs/video-spec', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ content: nextContent }),
      });
      if (!resp.ok) {
        const errData = await resp.json().catch(() => ({}));
        throw new Error(errData.error || 'Failed to save video.spec.md');
      }
      setBundleFiles((prev) => ({ ...prev, 'video.spec.md': nextContent }));
    } catch {
      // Local state still updated deterministically
    } finally {
      setIsSavingSpec(false);
    }
  };

  const handleAdvanceTick = () => {
    setStatusNotice(null);
    if (!parsedSpec.valid) {
      setStatusNotice(parsedSpec.error ?? 'Fix validation errors in video.spec.md first.');
      return;
    }

    const res = stepTreadleSchedulerTick(reconciledRun, parsedSpec);
    setDagRun(res.nextState);

    if (res.outcome === 'suspended_human_approval') {
      setStatusNotice(
        'Pipeline halted at 03. Human Approval — sign off the gate in video.spec.md to unlock GPU Render.'
      );
    } else if (res.outcome === 'completed') {
      onUpdateProject((prev) => ({
        ...prev,
        platforms: {
          youtube: { ...prev.platforms.youtube, publishedStatus: 'published' },
          instagram: { ...prev.platforms.instagram, publishedStatus: 'published' },
          x: { ...prev.platforms.x, publishedStatus: 'published' },
        },
      }));
      setStatusNotice(
        `Completed all 5 Treadle lifecycle stages and dispatched ${res.nextState.publishReceipts.length} C2PA-signed platform containers.`
      );
    }
  };

  const handleToggleHumanApproval = async () => {
    const nextApproved = parsedSpec.approvalStatus !== 'approved';
    const updatedMd = setVideoSpecApprovalInMarkdown(
      videoSpecText,
      nextApproved,
      'producer@opuscraft.studio'
    );
    setVideoSpecText(updatedMd);
    await persistVideoSpecToDisk(updatedMd);
    setStatusNotice(
      nextApproved
        ? `Signed off human_approval in video.spec.md (digest ${parsedSpec.contentDigest.slice(0, 8)} preserved). Click "Step DAG Tick" to run Render.`
        : 'Reset human_approval.status to pending in video.spec.md.'
    );
  };

  const handleSyncSpecToTimeline = async () => {
    if (!parsedSpec.valid) {
      setStatusNotice(parsedSpec.error ?? 'Cannot sync invalid video.spec.md.');
      return;
    }
    await persistVideoSpecToDisk(videoSpecText);
    onUpdateProject((prev) => applyVideoSpecToProject(prev, parsedSpec));
    setStatusNotice(
      `Synced "${parsedSpec.title}" (${parsedSpec.scenes.length} Q-Map scenes) from video.spec.md into the Studio timeline.`
    );
  };

  const handleResetDagRun = () => {
    setDagRun(createInitialTreadleRunState(parsedSpec));
    setStatusNotice('Reset Treadle DAG run state back to Stage 01 (Cron Trigger).');
  };

  const handleDownloadActiveSpec = () => {
    const content =
      selectedFile === 'video.spec.md'
        ? videoSpecText
        : bundleFiles[selectedFile] ?? '';
    const blob = new Blob([content], { type: 'text/plain;charset=utf-8' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = selectedFile.split('/').pop() || 'spec.txt';
    a.click();
    URL.revokeObjectURL(url);
  };

  const activeViewerContent =
    selectedFile === 'video.spec.md'
      ? videoSpecText
      : bundleFiles[selectedFile] ?? 'Loading specification from disk...';

  return (
    <div className="space-y-8">
      {/* Top Row: Treadle 5-Stage Production Lifecycle DAG */}
      <div className="grid grid-cols-1 lg:grid-cols-12 gap-8 items-start">
        <section
          aria-labelledby="treadle-dag-heading"
          className="lg:col-span-7 bg-[#121721] border border-[#1E2636] rounded-xl p-6 space-y-5"
        >
          <div className="flex flex-wrap items-start justify-between gap-4 pb-4 border-b border-[#1E2636]">
            <div className="space-y-1">
              <h2
                id="treadle-dag-heading"
                className="font-display text-lg font-semibold text-slate-100"
              >
                Treadle Autonomous Lifecycle Scheduler (Rust DAG)
              </h2>
              <div className="flex flex-wrap items-center gap-2 text-xs text-slate-400 font-mono tabular-nums">
                <span>Source of Truth: ./video.spec.md</span>
                <span aria-hidden="true">·</span>
                <span>Digest: {parsedSpec.contentDigest.slice(0, 12)}</span>
                <span aria-hidden="true">·</span>
                <span>Cron: {parsedSpec.cron || '—'}</span>
              </div>
            </div>

            <div className="flex flex-wrap items-center gap-2 shrink-0">
              <button
                type="button"
                onClick={handleAdvanceTick}
                className="inline-flex items-center gap-1.5 px-4 py-2 text-xs font-semibold text-slate-950 bg-amber-400 rounded-lg hover:bg-amber-300 transition-colors whitespace-nowrap shrink-0"
              >
                <Play className="w-3.5 h-3.5" aria-hidden="true" />
                Step DAG Tick
              </button>

              <button
                type="button"
                onClick={handleToggleHumanApproval}
                className="inline-flex items-center gap-1.5 px-3.5 py-2 text-xs font-medium text-slate-200 bg-[#0B0E14] border border-[#1E2636] rounded-lg hover:border-amber-400/60 transition-colors whitespace-nowrap shrink-0"
              >
                <CheckCircle2 className="w-3.5 h-3.5 text-emerald-400" aria-hidden="true" />
                {parsedSpec.approvalStatus === 'approved'
                  ? 'Approved (Revoke)'
                  : 'Approve Human Gate'}
              </button>

              <button
                type="button"
                onClick={handleResetDagRun}
                aria-label="Reset Treadle DAG run"
                className="p-2 text-slate-300 bg-[#0B0E14] border border-[#1E2636] rounded-lg hover:border-slate-600 transition-colors"
              >
                <RotateCcw className="w-3.5 h-3.5" aria-hidden="true" />
              </button>
            </div>
          </div>

          {statusNotice && (
            <p role="status" className="text-xs text-amber-300 leading-relaxed">
              {statusNotice}
            </p>
          )}

          {/* 5-Stage Topological Pipeline List */}
          <div className="divide-y divide-[#1E2636]">
            {reconciledRun.stages.map((stage) => {
              const badge = formatStatusLabel(stage.status);
              return (
                <div
                  key={stage.id}
                  className="py-3.5 first:pt-0 last:pb-0 flex flex-col sm:flex-row sm:items-center justify-between gap-2"
                >
                  <div className="space-y-0.5 min-w-0">
                    <div className="flex items-center gap-2">
                      {stage.status === 'completed' ? (
                        <CheckCircle2
                          className="w-4 h-4 text-emerald-400 shrink-0"
                          aria-hidden="true"
                        />
                      ) : stage.status === 'suspended_human_approval' ? (
                        <PauseCircle
                          className="w-4 h-4 text-amber-400 shrink-0"
                          aria-hidden="true"
                        />
                      ) : stage.status === 'invalidated_by_spec_edit' ? (
                        <AlertTriangle
                          className="w-4 h-4 text-amber-300 shrink-0"
                          aria-hidden="true"
                        />
                      ) : (
                        <Clock
                          className="w-4 h-4 text-slate-500 shrink-0"
                          aria-hidden="true"
                        />
                      )}
                      <span className="text-sm font-semibold text-slate-100">
                        {stage.label}
                      </span>
                      <span className="text-xs font-mono text-slate-500 truncate">
                        · {stage.rustExecutor}
                      </span>
                    </div>
                    <p className="text-xs text-slate-400 pl-6">{stage.detail}</p>
                  </div>

                  <span
                    className={`text-xs font-mono tabular-nums whitespace-nowrap shrink-0 pl-6 sm:pl-0 ${badge.toneClass}`}
                  >
                    {badge.text}
                  </span>
                </div>
              );
            })}
          </div>

          {/* Audit & Receipt Ledger */}
          <div className="pt-4 border-t border-[#1E2636] space-y-2">
            <div className="flex items-center justify-between text-xs text-slate-400 font-mono tabular-nums">
              <span>Treadle Checkpoint Audit Trail</span>
              <span>
                Receipts: {reconciledRun.publishReceipts.length} · Recipe Schema:{' '}
                {appRecipeValidation.valid ? 'Valid (5 Stages)' : 'Invalid'}
              </span>
            </div>
            <pre className="p-3 rounded-lg bg-[#0B0E14] text-[11px] font-mono text-slate-300 overflow-x-auto max-h-36">
              {reconciledRun.auditLog.slice(0, 6).join('\n')}
            </pre>
          </div>
        </section>

        {/* Right Column: Live `video.spec.md` & Foundational YAML/JSON Schema Inspector */}
        <section
          aria-labelledby="foundational-specs-heading"
          className="lg:col-span-5 bg-[#121721] border border-[#1E2636] rounded-xl p-6 space-y-4"
        >
          <div className="flex items-start justify-between gap-3">
            <div className="space-y-1">
              <h2
                id="foundational-specs-heading"
                className="font-display text-lg font-semibold text-slate-100"
              >
                Foundational Specs &amp; Source of Truth
              </h2>
              <p className="text-xs text-slate-400">
                Edit <code className="font-mono text-slate-200">video.spec.md</code> directly or inspect YAML, JSON Schemas, and Rust core modules.
              </p>
            </div>

            <button
              type="button"
              onClick={handleDownloadActiveSpec}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-medium text-slate-200 bg-[#0B0E14] border border-[#1E2636] rounded-lg hover:border-slate-600 transition-colors whitespace-nowrap shrink-0"
            >
              <Download className="w-3.5 h-3.5" aria-hidden="true" />
              Download
            </button>
          </div>

          <div className="space-y-1.5">
            <label htmlFor="spec-file-selector" className="sr-only">
              Select specification artifact
            </label>
            <select
              id="spec-file-selector"
              value={selectedFile}
              onChange={(e) => setSelectedFile(e.target.value as SpecFileKey)}
              className="w-full px-3 py-2 text-xs font-mono text-slate-100 bg-[#0B0E14] border border-[#1E2636] rounded-lg focus:outline-none focus:border-amber-400"
            >
              {SPEC_FILE_TABS.map((item) => (
                <option key={item.key} value={item.key}>
                  {item.shortLabel} — {item.key}
                </option>
              ))}
            </select>
          </div>

          {selectedFile === 'video.spec.md' ? (
            <div className="space-y-3">
              <div className="flex items-center justify-between text-xs font-mono tabular-nums">
                <span className={parsedSpec.valid ? 'text-emerald-400' : 'text-red-400'}>
                  {parsedSpec.valid
                    ? `Valid RFC (${parsedSpec.scenes.length} beats · ${parsedSpec.approvalStatus})`
                    : parsedSpec.error}
                </span>
                <span className="text-slate-400">
                  SHA/FNV {parsedSpec.contentDigest.slice(0, 10)}
                </span>
              </div>

              <label htmlFor="video-spec-editor" className="sr-only">
                video.spec.md Source of Truth Editor
              </label>
              <textarea
                id="video-spec-editor"
                rows={15}
                value={videoSpecText}
                onChange={(e) => setVideoSpecText(e.target.value)}
                className="w-full p-3.5 text-xs font-mono text-slate-200 bg-[#0B0E14] border border-[#1E2636] rounded-lg focus:outline-none focus:border-amber-400"
              />

              <div className="flex flex-wrap items-center justify-between gap-2">
                <button
                  type="button"
                  disabled={!parsedSpec.valid || isSavingSpec}
                  onClick={() => void persistVideoSpecToDisk(videoSpecText)}
                  className="inline-flex items-center gap-1.5 px-3.5 py-2 text-xs font-medium text-slate-200 bg-[#0B0E14] border border-[#1E2636] rounded-lg hover:border-slate-600 disabled:opacity-50 transition-colors whitespace-nowrap"
                >
                  <Save className="w-3.5 h-3.5" aria-hidden="true" />
                  {isSavingSpec ? 'Saving...' : 'Save video.spec.md'}
                </button>

                <button
                  type="button"
                  disabled={!parsedSpec.valid}
                  onClick={() => void handleSyncSpecToTimeline()}
                  className="inline-flex items-center gap-1.5 px-3.5 py-2 text-xs font-semibold text-amber-300 bg-amber-500/12 border border-amber-400/40 rounded-lg hover:bg-amber-500/20 disabled:opacity-50 transition-colors whitespace-nowrap"
                >
                  <RefreshCw className="w-3.5 h-3.5" aria-hidden="true" />
                  Sync Spec → Studio Timeline
                </button>
              </div>
            </div>
          ) : (
            <div className="space-y-2">
              <div className="flex items-center gap-1.5 text-xs font-mono text-slate-400">
                <FileCode2 className="w-3.5 h-3.5" aria-hidden="true" />
                <span>{selectedFile}</span>
              </div>
              <pre className="p-3.5 rounded-lg bg-[#0B0E14] text-xs font-mono text-slate-200 overflow-x-auto max-h-[380px]">
                {activeViewerContent}
              </pre>
            </div>
          )}
        </section>
      </div>
    </div>
  );
}

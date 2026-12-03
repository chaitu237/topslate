import { useState } from 'react';
import { evaluatePublishingCompliance } from '../engine/timelineStore';
import {
  McpCommandResult,
  OpuscarStyleId,
  ProjectState,
} from '../engine/types';
import {
  AGENT_CONFIG_SNIPPETS,
  cloneExternalWorkflow,
  executeMcpToolCall,
  SAMPLE_N8N_WORKFLOW_JSON,
} from '../engine/workflowCloner';
import { TreadleSchedulerPanel } from './TreadleSchedulerPanel';
import { SwarmAndCraftPanel } from './SwarmAndCraftPanel';
import {
  AlertTriangle,
  CheckCircle2,
  Copy,
  GitBranch,
  Layers,
  Play,
  Send,
  ShieldCheck,
  Sparkles,
  Terminal,
  Workflow,
} from 'lucide-react';

interface AutomateWorkspaceProps {
  project: ProjectState;
  onUpdateProject: (updater: (prev: ProjectState) => ProjectState) => void;
}

type AutomateSection = 'treadle' | 'swarm' | 'craft' | 'publishing' | 'workflows' | 'mcp';

export function AutomateWorkspace({
  project,
  onUpdateProject,
}: AutomateWorkspaceProps) {
  const [activeSection, setActiveSection] = useState<AutomateSection>('treadle');

  // Workflow Cloner state
  const [workflowJson, setWorkflowJson] = useState<string>(SAMPLE_N8N_WORKFLOW_JSON);
  const [clonedResult, setClonedResult] = useState(() =>
    cloneExternalWorkflow(SAMPLE_N8N_WORKFLOW_JSON)
  );
  const [dryRunLogs, setDryRunLogs] = useState<string[]>([]);

  // MCP Agent Bridge state
  const [selectedAgentKey, setSelectedAgentKey] =
    useState<keyof typeof AGENT_CONFIG_SNIPPETS>('claude_code');
  const [copiedAgent, setCopiedAgent] = useState<boolean>(false);
  const [mcpToolName, setMcpToolName] = useState<string>('director.simulate_6cam');
  const [simulateStaleRev, setSimulateStaleRev] = useState<boolean>(false);
  const [mcpHistory, setMcpHistory] = useState<McpCommandResult[]>([]);

  // Publishing feedback
  const [publishNotice, setPublishNotice] = useState<string | null>(null);

  const compliance = evaluatePublishingCompliance(project);
  const unapprovedGates = project.reviewGates.filter(
    (g) => g.requiredBeforePublish && !g.approved
  );

  const handleQueuePlatformPublish = (platform: 'youtube' | 'instagram' | 'x' | 'all') => {
    setPublishNotice(null);
    if (unapprovedGates.length > 0) {
      setPublishNotice(
        `Approve remaining Staged Review Gate (${unapprovedGates[0].title}) or click "Approve All & Queue" below.`
      );
      return;
    }

    onUpdateProject((prev) => ({
      ...prev,
      platforms: {
        youtube:
          platform === 'youtube' || platform === 'all'
            ? { ...prev.platforms.youtube, publishedStatus: 'queued' }
            : prev.platforms.youtube,
        instagram:
          platform === 'instagram' || platform === 'all'
            ? { ...prev.platforms.instagram, publishedStatus: 'queued' }
            : prev.platforms.instagram,
        x:
          platform === 'x' || platform === 'all'
            ? { ...prev.platforms.x, publishedStatus: 'queued' }
            : prev.platforms.x,
      },
    }));

    setPublishNotice(
      platform === 'all'
        ? 'Queued C2PA-signed renders across YouTube, Instagram Reels, and X with Singleflight OAuth protection.'
        : `Queued ${platform.toUpperCase()} upload container with C2PA 2.4 provenance manifest.`
    );
  };

  const handleApproveAllAndQueue = () => {
    onUpdateProject((prev) => ({
      ...prev,
      reviewGates: prev.reviewGates.map((g) => ({ ...g, approved: true })),
      platforms: {
        youtube: { ...prev.platforms.youtube, publishedStatus: 'queued' },
        instagram: { ...prev.platforms.instagram, publishedStatus: 'queued' },
        x: { ...prev.platforms.x, publishedStatus: 'queued' },
      },
    }));
    setPublishNotice(
      'Approved Gate 4 and queued multi-platform uploads across YouTube, Instagram Reels, and X.'
    );
  };

  const handleCloneWorkflow = () => {
    const res = cloneExternalWorkflow(workflowJson);
    setClonedResult(res);
    setDryRunLogs([]);
  };

  const handleDryRunWorkflow = () => {
    if (!clonedResult.valid) return;
    const logs = clonedResult.nodes.map(
      (n, idx) =>
        `[Step ${idx + 1}/${clonedResult.nodes.length}] ${n.label} -> ${
          n.nativeRustExecutor
        } (${n.estimatedLatencyMs}ms)${
          n.scrubbedSecrets.length > 0 ? ` · Bound ${n.scrubbedSecrets.join(', ')}` : ''
        }`
    );
    setDryRunLogs(logs);
  };

  const handleRunMcpTool = () => {
    const baseRev = simulateStaleRev
      ? Math.max(0, project.videoRevision - 1)
      : project.videoRevision;

    const args: Record<string, unknown> = { base_revision: baseRev };
    if (mcpToolName === 'director.simulate_6cam') {
      args.clip_index = 0;
      args.auto_apply = true;
    } else if (mcpToolName === 'timeline.split_at_sec') {
      args.timestamp_sec = 2.6;
    } else if (mcpToolName === 'mograph.apply_opuscar_style') {
      args.style_id = OpuscarStyleId.BlueprintTechnical;
    }

    const { nextProject, result } = executeMcpToolCall(project, mcpToolName, args);
    if (result.ok && nextProject !== project) {
      onUpdateProject(() => nextProject);
    }
    setMcpHistory((prev) => [result, ...prev.slice(0, 5)]);
  };

  const handleCopySnippet = async () => {
    const text = AGENT_CONFIG_SNIPPETS[selectedAgentKey].snippet;
    try {
      await navigator.clipboard.writeText(text);
      setCopiedAgent(true);
      window.setTimeout(() => setCopiedAgent(false), 1800);
    } catch {
      setCopiedAgent(false);
    }
  };

  return (
    <div className="max-w-[1400px] mx-auto px-6 py-8 space-y-8">
      <div className="space-y-4 pb-6 border-b border-[#1E2636]">
        <div className="space-y-1.5">
          <p className="text-xs font-medium text-slate-400">
            Multi-Platform Distribution, Workflow Cloner &amp; Universal MCP Spine
          </p>
          <h1 className="font-display text-2xl sm:text-3xl font-semibold text-slate-100 tracking-tight [text-wrap:balance]">
            Publishing, Connectors &amp; Agent Bridge
          </h1>
        </div>

        <div
          role="tablist"
          aria-label="Automation Sections"
          className="inline-flex flex-wrap items-center gap-1 p-1 bg-[#121721] border border-[#1E2636] rounded-lg"
        >
          <button
            type="button"
            role="tab"
            aria-selected={activeSection === 'treadle'}
            onClick={() => setActiveSection('treadle')}
            className={`inline-flex items-center gap-1.5 px-3.5 py-1.5 text-xs font-medium rounded-md transition-colors whitespace-nowrap shrink-0 ${
              activeSection === 'treadle'
                ? 'bg-slate-800 text-slate-100'
                : 'text-slate-400 hover:text-slate-200'
            }`}
          >
            <GitBranch className="w-3.5 h-3.5" aria-hidden="true" />
            Treadle DAG &amp; Specs
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={activeSection === 'swarm'}
            onClick={() => setActiveSection('swarm')}
            className={`inline-flex items-center gap-1.5 px-3.5 py-1.5 text-xs font-medium rounded-md transition-colors whitespace-nowrap shrink-0 ${
              activeSection === 'swarm'
                ? 'bg-slate-800 text-slate-100'
                : 'text-slate-400 hover:text-slate-200'
            }`}
          >
            <Sparkles className="w-3.5 h-3.5" aria-hidden="true" />
            Swarm &amp; Monetize
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={activeSection === 'craft'}
            onClick={() => setActiveSection('craft')}
            className={`inline-flex items-center gap-1.5 px-3.5 py-1.5 text-xs font-medium rounded-md transition-colors whitespace-nowrap shrink-0 ${
              activeSection === 'craft'
                ? 'bg-slate-800 text-slate-100'
                : 'text-slate-400 hover:text-slate-200'
            }`}
          >
            <Layers className="w-3.5 h-3.5" aria-hidden="true" />
            ArtCraft &amp; Remotion
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={activeSection === 'publishing'}
            onClick={() => setActiveSection('publishing')}
            className={`inline-flex items-center gap-1.5 px-3.5 py-1.5 text-xs font-medium rounded-md transition-colors whitespace-nowrap shrink-0 ${
              activeSection === 'publishing'
                ? 'bg-slate-800 text-slate-100'
                : 'text-slate-400 hover:text-slate-200'
            }`}
          >
            <Send className="w-3.5 h-3.5" aria-hidden="true" />
            Social Publishing
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={activeSection === 'workflows'}
            onClick={() => setActiveSection('workflows')}
            className={`inline-flex items-center gap-1.5 px-3.5 py-1.5 text-xs font-medium rounded-md transition-colors whitespace-nowrap shrink-0 ${
              activeSection === 'workflows'
                ? 'bg-slate-800 text-slate-100'
                : 'text-slate-400 hover:text-slate-200'
            }`}
          >
            <Workflow className="w-3.5 h-3.5" aria-hidden="true" />
            n8n / Zapier Cloner
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={activeSection === 'mcp'}
            onClick={() => setActiveSection('mcp')}
            className={`inline-flex items-center gap-1.5 px-3.5 py-1.5 text-xs font-medium rounded-md transition-colors whitespace-nowrap shrink-0 ${
              activeSection === 'mcp'
                ? 'bg-slate-800 text-slate-100'
                : 'text-slate-400 hover:text-slate-200'
            }`}
          >
            <Terminal className="w-3.5 h-3.5" aria-hidden="true" />
            MCP Coding Agents
          </button>
        </div>
      </div>

      {/* SECTION 0: TREADLE LIFECYCLE DAG & VIDEO.SPEC.MD SOURCE OF TRUTH */}
      {activeSection === 'treadle' && (
        <TreadleSchedulerPanel project={project} onUpdateProject={onUpdateProject} />
      )}

      {/* SECTION 0B: 6-AGENT SWARM FANOUT & MONETIZATION OS */}
      {activeSection === 'swarm' && (
        <SwarmAndCraftPanel
          mode="swarm"
          project={project}
          onUpdateProject={onUpdateProject}
        />
      )}

      {/* SECTION 0C: ARTCRAFT SUITE & REMOTION / CLAUDE CODE SKILLS */}
      {activeSection === 'craft' && (
        <SwarmAndCraftPanel
          mode="craft"
          project={project}
          onUpdateProject={onUpdateProject}
        />
      )}

      {/* SECTION 1: MULTI-PLATFORM PUBLISHING & SGI/C2PA COMPLIANCE */}
      {activeSection === 'publishing' && (
        <div className="space-y-6">
          <div className="bg-[#121721] border border-[#1E2636] rounded-xl p-5 flex flex-col lg:flex-row lg:items-center justify-between gap-4">
            <div className="space-y-1">
              <div className="flex items-center gap-2 text-sm font-semibold text-slate-100">
                <ShieldCheck className="w-4 h-4 text-emerald-400" aria-hidden="true" />
                <span>2026 Synthetic Media Lineage (SGI) &amp; C2PA 2.4 Pre-Flight Audit</span>
              </div>
              <div className="flex flex-wrap items-center gap-2 text-xs text-slate-400 font-mono tabular-nums">
                <span>
                  Synthetic Clips: {compliance.syntheticClipCount} · Exempt Clips:{' '}
                  {compliance.exemptClipCount}
                </span>
                <span aria-hidden="true">·</span>
                <span>
                  YouTube containsSyntheticMedia:{' '}
                  {compliance.requiresSyntheticDisclosure ? 'true' : 'false (Exempt)'}
                </span>
                <span aria-hidden="true">·</span>
                <span
                  className={
                    compliance.shortsDurationCompliant ? 'text-emerald-400' : 'text-amber-400'
                  }
                >
                  Duration {compliance.totalDurationSec}s (&lt;180s Cap)
                </span>
              </div>
            </div>

            <div className="flex flex-wrap items-center gap-2.5 shrink-0">
              {unapprovedGates.length > 0 ? (
                <button
                  type="button"
                  onClick={handleApproveAllAndQueue}
                  className="px-4 py-2 text-xs font-semibold text-slate-950 bg-amber-400 rounded-lg hover:bg-amber-300 transition-colors whitespace-nowrap"
                >
                  Approve Gate 4 &amp; Queue All Platforms
                </button>
              ) : (
                <button
                  type="button"
                  onClick={() => handleQueuePlatformPublish('all')}
                  className="px-4 py-2 text-xs font-semibold text-slate-950 bg-amber-400 rounded-lg hover:bg-amber-300 transition-colors whitespace-nowrap"
                >
                  Publish / Schedule All 3 Platforms
                </button>
              )}
            </div>
          </div>

          {publishNotice && (
            <p role="status" className="text-xs text-emerald-400">
              {publishNotice}
            </p>
          )}

          <div className="grid grid-cols-1 lg:grid-cols-3 gap-6">
            {/* YouTube Data API v3 Card */}
            <div className="bg-[#121721] border border-[#1E2636] rounded-xl p-5 flex flex-col justify-between space-y-4">
              <div className="space-y-3">
                <div className="flex items-center justify-between">
                  <h2 className="font-display text-base font-semibold text-slate-100">
                    YouTube / Shorts
                  </h2>
                  <span className="text-xs font-mono text-slate-400">
                    Status: {project.platforms.youtube.publishedStatus}
                  </span>
                </div>

                <div>
                  <label
                    htmlFor="yt-title-input"
                    className="block text-xs font-medium text-slate-400 mb-1"
                  >
                    SEO Title
                  </label>
                  <input
                    id="yt-title-input"
                    type="text"
                    value={project.platforms.youtube.title}
                    onChange={(e) =>
                      onUpdateProject((p) => ({
                        ...p,
                        platforms: {
                          ...p.platforms,
                          youtube: { ...p.platforms.youtube, title: e.target.value },
                        },
                      }))
                    }
                    className="w-full px-3 py-2 text-xs text-slate-100 bg-[#0B0E14] border border-[#1E2636] rounded-lg"
                  />
                </div>

                <div>
                  <label
                    htmlFor="yt-desc-input"
                    className="block text-xs font-medium text-slate-400 mb-1"
                  >
                    Description &amp; Chapters
                  </label>
                  <textarea
                    id="yt-desc-input"
                    rows={4}
                    value={project.platforms.youtube.description}
                    onChange={(e) =>
                      onUpdateProject((p) => ({
                        ...p,
                        platforms: {
                          ...p.platforms,
                          youtube: { ...p.platforms.youtube, description: e.target.value },
                        },
                      }))
                    }
                    className="w-full px-3 py-2 text-xs text-slate-200 bg-[#0B0E14] border border-[#1E2636] rounded-lg"
                  />
                </div>

                <div>
                  <label
                    htmlFor="yt-schedule-input"
                    className="block text-xs font-medium text-slate-400 mb-1"
                  >
                    Scheduled Publish Window (publishAt)
                  </label>
                  <input
                    id="yt-schedule-input"
                    type="datetime-local"
                    value={project.platforms.youtube.scheduledIso}
                    onChange={(e) =>
                      onUpdateProject((p) => ({
                        ...p,
                        platforms: {
                          ...p.platforms,
                          youtube: { ...p.platforms.youtube, scheduledIso: e.target.value },
                        },
                      }))
                    }
                    className="w-full px-3 py-2 text-xs font-mono text-slate-200 bg-[#0B0E14] border border-[#1E2636] rounded-lg"
                  />
                </div>
              </div>

              <button
                type="button"
                onClick={() => handleQueuePlatformPublish('youtube')}
                className="w-full px-3 py-2 text-xs font-medium text-slate-100 bg-[#0B0E14] border border-[#1E2636] rounded-lg hover:border-amber-400/60 transition-colors"
              >
                Queue YouTube Resumable Upload
              </button>
            </div>

            {/* Instagram Reels Graph API Card */}
            <div className="bg-[#121721] border border-[#1E2636] rounded-xl p-5 flex flex-col justify-between space-y-4">
              <div className="space-y-3">
                <div className="flex items-center justify-between">
                  <h2 className="font-display text-base font-semibold text-slate-100">
                    Instagram Reels
                  </h2>
                  <span className="text-xs font-mono text-slate-400">
                    Status: {project.platforms.instagram.publishedStatus}
                  </span>
                </div>

                <div>
                  <label
                    htmlFor="ig-caption-input"
                    className="block text-xs font-medium text-slate-400 mb-1"
                  >
                    Reels Caption &amp; Tags
                  </label>
                  <textarea
                    id="ig-caption-input"
                    rows={6}
                    value={project.platforms.instagram.caption}
                    onChange={(e) =>
                      onUpdateProject((p) => ({
                        ...p,
                        platforms: {
                          ...p.platforms,
                          instagram: { ...p.platforms.instagram, caption: e.target.value },
                        },
                      }))
                    }
                    className="w-full px-3 py-2 text-xs text-slate-200 bg-[#0B0E14] border border-[#1E2636] rounded-lg"
                  />
                </div>

                <label className="inline-flex items-center gap-2 text-xs text-slate-300 cursor-pointer">
                  <input
                    type="checkbox"
                    checked={project.platforms.instagram.shareToFeed}
                    onChange={(e) =>
                      onUpdateProject((p) => ({
                        ...p,
                        platforms: {
                          ...p.platforms,
                          instagram: {
                            ...p.platforms.instagram,
                            shareToFeed: e.target.checked,
                          },
                        },
                      }))
                    }
                    className="accent-amber-400"
                  />
                  Share 9:16 Reel to main profile grid
                </label>
              </div>

              <button
                type="button"
                onClick={() => handleQueuePlatformPublish('instagram')}
                className="w-full px-3 py-2 text-xs font-medium text-slate-100 bg-[#0B0E14] border border-[#1E2636] rounded-lg hover:border-amber-400/60 transition-colors"
              >
                Queue Reels Media Container
              </button>
            </div>

            {/* X API v2 Chunked Media + Auto-Reply Card */}
            <div className="bg-[#121721] border border-[#1E2636] rounded-xl p-5 flex flex-col justify-between space-y-4">
              <div className="space-y-3">
                <div className="flex items-center justify-between">
                  <h2 className="font-display text-base font-semibold text-slate-100">
                    X Video + Thread CTA
                  </h2>
                  <span className="text-xs font-mono text-slate-400">
                    Status: {project.platforms.x.publishedStatus}
                  </span>
                </div>

                <div>
                  <label
                    htmlFor="x-post-input"
                    className="block text-xs font-medium text-slate-400 mb-1"
                  >
                    Primary Video Post
                  </label>
                  <textarea
                    id="x-post-input"
                    rows={4}
                    value={project.platforms.x.postText}
                    onChange={(e) =>
                      onUpdateProject((p) => ({
                        ...p,
                        platforms: {
                          ...p.platforms,
                          x: { ...p.platforms.x, postText: e.target.value },
                        },
                      }))
                    }
                    className="w-full px-3 py-2 text-xs text-slate-200 bg-[#0B0E14] border border-[#1E2636] rounded-lg"
                  />
                </div>

                <div>
                  <label
                    htmlFor="x-reply-input"
                    className="block text-xs font-medium text-slate-400 mb-1"
                  >
                    Auto-First-Reply Source / Link Plug
                  </label>
                  <textarea
                    id="x-reply-input"
                    rows={2}
                    value={project.platforms.x.firstReplyCta}
                    onChange={(e) =>
                      onUpdateProject((p) => ({
                        ...p,
                        platforms: {
                          ...p.platforms,
                          x: { ...p.platforms.x, firstReplyCta: e.target.value },
                        },
                      }))
                    }
                    className="w-full px-3 py-2 text-xs text-slate-200 bg-[#0B0E14] border border-[#1E2636] rounded-lg"
                  />
                </div>
              </div>

              <button
                type="button"
                onClick={() => handleQueuePlatformPublish('x')}
                className="w-full px-3 py-2 text-xs font-medium text-slate-100 bg-[#0B0E14] border border-[#1E2636] rounded-lg hover:border-amber-400/60 transition-colors"
              >
                Queue X Chunked Video + Reply
              </button>
            </div>
          </div>
        </div>
      )}

      {/* SECTION 2: 1-CLICK N8N / ZAPIER WORKFLOW CLONER */}
      {activeSection === 'workflows' && (
        <div className="grid grid-cols-1 lg:grid-cols-12 gap-8 items-start">
          <div className="lg:col-span-6 bg-[#121721] border border-[#1E2636] rounded-xl p-6 space-y-4">
            <div className="flex items-center justify-between gap-2">
              <h2 className="font-display text-lg font-semibold text-slate-100">
                Import Foreign Workflow JSON (n8n / Zapier)
              </h2>
              <button
                type="button"
                onClick={() => {
                  setWorkflowJson(SAMPLE_N8N_WORKFLOW_JSON);
                  setClonedResult(cloneExternalWorkflow(SAMPLE_N8N_WORKFLOW_JSON));
                }}
                className="text-xs text-amber-400 hover:text-amber-300"
              >
                Reset Sample n8n Flow
              </button>
            </div>

            <label htmlFor="workflow-json-textarea" className="sr-only">
              n8n or Zapier Workflow JSON
            </label>
            <textarea
              id="workflow-json-textarea"
              rows={14}
              value={workflowJson}
              onChange={(e) => setWorkflowJson(e.target.value)}
              className="w-full p-3.5 text-xs font-mono text-slate-200 bg-[#0B0E14] border border-[#1E2636] rounded-lg focus:outline-none focus:border-amber-400"
            />

            <div className="flex items-center justify-between gap-3">
              <button
                type="button"
                onClick={handleCloneWorkflow}
                className="px-4 py-2 text-xs font-semibold text-slate-950 bg-amber-400 rounded-lg hover:bg-amber-300 transition-colors"
              >
                Scrub Secrets &amp; Transpile to Native DAG
              </button>

              {clonedResult.valid && (
                <button
                  type="button"
                  onClick={handleDryRunWorkflow}
                  className="inline-flex items-center gap-1.5 px-4 py-2 text-xs font-medium text-slate-200 bg-[#0B0E14] border border-[#1E2636] rounded-lg hover:border-slate-600 transition-colors"
                >
                  <Play className="w-3.5 h-3.5" aria-hidden="true" />
                  Dry-Run Cloned DAG
                </button>
              )}
            </div>
          </div>

          <div className="lg:col-span-6 bg-[#121721] border border-[#1E2636] rounded-xl p-6 space-y-4">
            <div className="flex flex-wrap items-center justify-between gap-2 pb-3 border-b border-[#1E2636]">
              <div>
                <h2 className="font-display text-lg font-semibold text-slate-100">
                  {clonedResult.workflowName}
                </h2>
                <p className="text-xs text-slate-400 font-mono tabular-nums">
                  Source: {clonedResult.sourcePlatform.toUpperCase()} · Scrubbed{' '}
                  {clonedResult.scrubbedCount} raw credentials into OS Keyring
                </p>
              </div>
              {clonedResult.valid ? (
                <span className="inline-flex items-center gap-1 text-xs text-emerald-400">
                  <CheckCircle2 className="w-4 h-4" aria-hidden="true" />
                  Acyclic DAG Verified
                </span>
              ) : (
                <span className="inline-flex items-center gap-1 text-xs text-red-400">
                  <AlertTriangle className="w-4 h-4" aria-hidden="true" />
                  Validation Error
                </span>
              )}
            </div>

            {clonedResult.error && (
              <p role="alert" className="text-xs text-red-400">
                {clonedResult.error}
              </p>
            )}

            <div className="divide-y divide-[#1E2636]">
              {clonedResult.nodes.map((node, index) => (
                <div key={node.id} className="py-3 space-y-1">
                  <div className="flex items-center justify-between gap-2">
                    <span className="text-sm font-medium text-slate-200">
                      0{index + 1}. {node.label}
                    </span>
                    <span className="text-xs font-mono tabular-nums text-slate-400">
                      ~{node.estimatedLatencyMs}ms
                    </span>
                  </div>
                  <p className="text-xs font-mono text-amber-300/90">
                    {node.originalType} → {node.nativeRustExecutor}
                  </p>
                  {node.scrubbedSecrets.length > 0 && (
                    <p className="text-[11px] font-mono text-emerald-400">
                      Vault Handles: {node.scrubbedSecrets.join(', ')}
                    </p>
                  )}
                </div>
              ))}
            </div>

            {dryRunLogs.length > 0 && (
              <div className="pt-3 border-t border-[#1E2636] space-y-1.5">
                <p className="text-xs font-semibold text-slate-300">DAG Execution Trace</p>
                <pre className="p-3 rounded-lg bg-[#0B0E14] text-[11px] font-mono text-emerald-300 overflow-x-auto">
                  {dryRunLogs.join('\n')}
                </pre>
              </div>
            )}
          </div>
        </div>
      )}

      {/* SECTION 3: UNIVERSAL MCP & CODING AGENTS HUB */}
      {activeSection === 'mcp' && (
        <div className="grid grid-cols-1 lg:grid-cols-12 gap-8 items-start">
          {/* Coding Agent Config Selector */}
          <div className="lg:col-span-6 bg-[#121721] border border-[#1E2636] rounded-xl p-6 space-y-4">
            <div className="space-y-1">
              <h2 className="font-display text-lg font-semibold text-slate-100">
                External Coding-Agent Connectors (MCP + ACP)
              </h2>
              <p className="text-xs text-slate-400">
                Connect Claude Code, Codex, Antigravity, Grok Build, Cursor, or OpenCode directly to the Unified Command Registry.
              </p>
            </div>

            <div className="flex flex-wrap gap-1.5">
              {(
                Object.keys(AGENT_CONFIG_SNIPPETS) as Array<keyof typeof AGENT_CONFIG_SNIPPETS>
              ).map((key) => (
                <button
                  key={key}
                  type="button"
                  onClick={() => setSelectedAgentKey(key)}
                  className={`px-3 py-1.5 text-xs font-medium rounded-md border transition-colors whitespace-nowrap ${
                    selectedAgentKey === key
                      ? 'bg-amber-500/15 border-amber-400 text-amber-200'
                      : 'bg-[#0B0E14] border-[#1E2636] text-slate-300 hover:text-slate-100'
                  }`}
                >
                  {AGENT_CONFIG_SNIPPETS[key].label}
                </button>
              ))}
            </div>

            <div className="space-y-2">
              <div className="flex items-center justify-between text-xs text-slate-400 font-mono">
                <span>{AGENT_CONFIG_SNIPPETS[selectedAgentKey].configFile}</span>
                <button
                  type="button"
                  onClick={handleCopySnippet}
                  className="inline-flex items-center gap-1 text-amber-400 hover:text-amber-300"
                >
                  <Copy className="w-3.5 h-3.5" aria-hidden="true" />
                  {copiedAgent ? 'Copied' : 'Copy Config'}
                </button>
              </div>
              <pre className="p-4 rounded-lg bg-[#0B0E14] border border-[#1E2636] text-xs font-mono text-slate-200 overflow-x-auto">
                {AGENT_CONFIG_SNIPPETS[selectedAgentKey].snippet}
              </pre>
            </div>
          </div>

          {/* Live MCP Tool Playground with Optimistic Concurrency */}
          <div className="lg:col-span-6 bg-[#121721] border border-[#1E2636] rounded-xl p-6 space-y-4">
            <div className="flex items-center justify-between gap-2">
              <h2 className="font-display text-lg font-semibold text-slate-100">
                Live MCP Tool Dispatch Simulator
              </h2>
              <span className="text-xs font-mono tabular-nums text-slate-400">
                Active videoRevision: r{project.videoRevision}
              </span>
            </div>

            <div className="space-y-3">
              <div>
                <label
                  htmlFor="mcp-tool-select"
                  className="block text-xs font-medium text-slate-300 mb-1"
                >
                  Select Registered MCP Tool
                </label>
                <select
                  id="mcp-tool-select"
                  value={mcpToolName}
                  onChange={(e) => setMcpToolName(e.target.value)}
                  className="w-full px-3 py-2 text-xs font-mono text-slate-100 bg-[#0B0E14] border border-[#1E2636] rounded-lg"
                >
                  <option value="director.simulate_6cam">
                    director.simulate_6cam (Scores &amp; locks top camera on Scene 1)
                  </option>
                  <option value="timeline.split_at_sec">
                    timeline.split_at_sec (Splits timeline at 2.60s)
                  </option>
                  <option value="mograph.apply_opuscar_style">
                    mograph.apply_opuscar_style (Applies Blueprint Technical shader)
                  </option>
                  <option value="context.get_signal">
                    context.get_signal (Reads active revision, clips &amp; SGI state)
                  </option>
                </select>
              </div>

              <label className="inline-flex items-center gap-2 text-xs text-slate-300 cursor-pointer">
                <input
                  type="checkbox"
                  checked={simulateStaleRev}
                  onChange={(e) => setSimulateStaleRev(e.target.checked)}
                  className="accent-amber-400"
                />
                Simulate stale agent base_revision (Tests Optimistic Concurrency Lock)
              </label>

              <div>
                <button
                  type="button"
                  onClick={handleRunMcpTool}
                  className="px-4 py-2 text-xs font-semibold text-slate-950 bg-amber-400 rounded-lg hover:bg-amber-300 transition-colors"
                >
                  Dispatch MCP JSON-RPC Call
                </button>
              </div>
            </div>

            <div className="pt-3 border-t border-[#1E2636] space-y-2.5">
              <p className="text-xs font-medium text-slate-400">MCP Execution Log</p>
              {mcpHistory.length === 0 ? (
                <p className="text-xs text-slate-500">
                  Dispatch a tool call above to mutate or inspect the live studio timeline.
                </p>
              ) : (
                <div className="divide-y divide-[#1E2636]">
                  {mcpHistory.map((entry, idx) => (
                    <div key={`${entry.toolName}_${idx}`} className="py-2.5 space-y-1">
                      <div className="flex items-center justify-between text-xs font-mono tabular-nums">
                        <span className={entry.ok ? 'text-emerald-400' : 'text-red-400'}>
                          {entry.ok ? 'OK' : 'CONFLICT'} · {entry.toolName}
                        </span>
                        <span className="text-slate-400">
                          r{entry.previousRevision} → r{entry.newRevision}
                        </span>
                      </div>
                      <p className="text-xs text-slate-300">
                        {entry.conflictError ?? entry.summary}
                      </p>
                    </div>
                  ))}
                </div>
              )}
            </div>
          </div>
        </div>
      )}
    </div>
  );
}

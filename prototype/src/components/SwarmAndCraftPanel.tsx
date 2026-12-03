import { useMemo, useState } from 'react';
import {
  buildArtCraftSuiteBridge,
  exportBeatsJsonContract,
  exportClaudeVideoSkillMd,
  exportRemotionCompositionTsx,
} from '../engine/motionSkillsAndCraft';
import {
  evaluateRetentionAndMonetization,
  runAutonomousSwarmFanout,
  SwarmAgentReport,
  SwarmEnrichmentOverrides,
} from '../engine/swarmOrchestrator';
import { ProjectState } from '../engine/types';
import { Check, Copy, Download, Layers, Loader2, Sparkles, Terminal } from 'lucide-react';

interface SwarmAndCraftPanelProps {
  mode: 'swarm' | 'craft';
  project: ProjectState;
  onUpdateProject: (updater: (prev: ProjectState) => ProjectState) => void;
}

function downloadTextAsset(content: string, filename: string, mime = 'text/plain;charset=utf-8') {
  const blob = new Blob([content], { type: mime });
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = filename;
  document.body.appendChild(a);
  a.click();
  document.body.removeChild(a);
  URL.revokeObjectURL(url);
}

export function SwarmAndCraftPanel({
  mode,
  project,
  onUpdateProject,
}: SwarmAndCraftPanelProps) {
  const [isRunningSwarm, setIsRunningSwarm] = useState<boolean>(false);
  const [swarmStatusMsg, setSwarmStatusMsg] = useState<string | null>(null);
  const [agentReports, setAgentReports] = useState<SwarmAgentReport[]>([]);
  const [copiedId, setCopiedId] = useState<string | null>(null);
  const [activeCodePreview, setActiveCodePreview] = useState<'remotion' | 'beats' | 'skill'>(
    'remotion'
  );

  const retentionAudit = useMemo(
    () => evaluateRetentionAndMonetization(project),
    [project]
  );

  const artCraftApps = useMemo(() => buildArtCraftSuiteBridge(project), [project]);

  const codePreviewContent = useMemo(() => {
    if (activeCodePreview === 'remotion') {
      return exportRemotionCompositionTsx(project);
    }
    if (activeCodePreview === 'beats') {
      return JSON.stringify(exportBeatsJsonContract(project), null, 2);
    }
    return exportClaudeVideoSkillMd(project);
  }, [activeCodePreview, project]);

  const handleCopyText = async (id: string, text: string) => {
    try {
      await navigator.clipboard.writeText(text);
      setCopiedId(id);
      window.setTimeout(() => setCopiedId(null), 1600);
    } catch {
      setCopiedId(null);
    }
  };

  const handleRunSwarm = async () => {
    setIsRunningSwarm(true);
    setSwarmStatusMsg(null);

    let enrichment: SwarmEnrichmentOverrides = {};
    let usedLiveGemini = false;

    try {
      const controller = new AbortController();
      const timer = window.setTimeout(() => controller.abort(), 4000);
      const firstScene = project.clips[0]?.narration ?? '';
      const lastScene = project.clips[project.clips.length - 1]?.narration ?? '';
      const resp = await fetch('/api/swarm/execute', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        signal: controller.signal,
        body: JSON.stringify({
          title: project.title,
          topicPrompt: project.topicPrompt,
          creatorThesis: project.creatorThesis,
          firstSceneNarration: firstScene,
          lastSceneNarration: lastScene,
        }),
      });
      window.clearTimeout(timer);
      if (resp.ok) {
        const data = await resp.json();
        if (data?.enrichment) {
          enrichment = data.enrichment as SwarmEnrichmentOverrides;
          usedLiveGemini = true;
        }
      }
    } catch {
      // Offline, slow network, or unconfigured key: deterministic local Swarm engine executes cleanly
    }

    const result = runAutonomousSwarmFanout(project, enrichment);
    onUpdateProject(() => result.nextProject);
    setAgentReports(result.agentReports);
    setIsRunningSwarm(false);
    setSwarmStatusMsg(
      `6-Agent Swarm completed (${
        usedLiveGemini ? 'Gemini 3.8 Flash + Local Engine' : 'Deterministic Studio Engine'
      }): Retention Score ${result.beforeAudit.overallRetentionScore} → ${
        result.afterAudit.overallRetentionScore
      }/100 · Timeline updated to r${result.nextProject.videoRevision}.`
    );
  };

  if (mode === 'swarm') {
    const monetization = project.monetization;

    return (
      <div className="space-y-8">
        {/* Top Retention & Swarm Fanout Header Card (Single-Elevation) */}
        <div className="bg-[#121721] border border-[#1E2636] rounded-xl p-6 space-y-5">
          <div className="flex flex-col lg:flex-row lg:items-center justify-between gap-4 pb-5 border-b border-[#1E2636]">
            <div className="space-y-1 max-w-2xl">
              <h2 className="font-display text-lg font-semibold text-slate-100">
                6-Agent Autonomous Production &amp; Monetization Swarm (/swarm)
              </h2>
              <p className="text-xs text-slate-400">
                Coordinates 6 specialized domain bots in parallel: 0–3s VVSA Stop-Scroll Hook, Beats.json Pacing, EffectCraft/Remotion Spring Motion, FilmCraft LUT Grading, SoundCraft EBU R128 Foley, and Companion Playbook + 50/50 Partner Monetization.
              </p>
            </div>

            <button
              type="button"
              disabled={isRunningSwarm}
              onClick={() => void handleRunSwarm()}
              className="inline-flex items-center justify-center gap-2 px-4 py-2.5 text-xs font-semibold text-slate-950 bg-amber-400 rounded-lg hover:bg-amber-300 disabled:opacity-60 transition-colors whitespace-nowrap shrink-0"
            >
              {isRunningSwarm ? (
                <>
                  <Loader2 className="w-4 h-4 animate-spin" aria-hidden="true" />
                  Running 6-Agent Swarm...
                </>
              ) : (
                <>
                  <Sparkles className="w-4 h-4" aria-hidden="true" />
                  Run 6-Agent Swarm Fanout
                </>
              )}
            </button>
          </div>

          {/* Quantitative Retention & YPP Readiness Strip (Hairline-Divided, No Inner Card Boxes) */}
          <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-6 lg:gap-0 lg:divide-x lg:divide-[#1E2636]">
            <div className="lg:pr-6 space-y-1">
              <p className="text-xs text-slate-400">VVSA 0–3s Hook Score</p>
              <p className="font-mono tabular-nums text-2xl font-semibold text-slate-100">
                {retentionAudit.vvsaHookScore}/100
              </p>
              <p className="text-xs text-slate-400 leading-relaxed">
                {retentionAudit.hookDiagnosis}
              </p>
            </div>

            <div className="lg:px-6 space-y-1">
              <p className="text-xs text-slate-400">Seamless Loop Closure</p>
              <p className="font-mono tabular-nums text-2xl font-semibold text-slate-100">
                {retentionAudit.seamlessLoopScore}/100
              </p>
              <p className="text-xs text-slate-400 leading-relaxed">
                {retentionAudit.loopDiagnosis}
              </p>
            </div>

            <div className="lg:px-6 space-y-1">
              <p className="text-xs text-slate-400">Cut &amp; Cognitive Pacing</p>
              <p className="font-mono tabular-nums text-2xl font-semibold text-slate-100">
                {retentionAudit.cutsPerMinute} cuts/m
              </p>
              <p className="text-xs text-slate-400 font-mono tabular-nums">
                {retentionAudit.wordsPerMinute} words/min · {project.clips.length} beats
              </p>
            </div>

            <div className="lg:pl-6 space-y-1">
              <p className="text-xs text-slate-400">YPP Monetization Readiness</p>
              <p className="font-mono tabular-nums text-2xl font-semibold text-emerald-400">
                {retentionAudit.yppComplianceScore}/100
              </p>
              <p className="text-xs text-slate-400 leading-relaxed">
                Original thesis + citations + programmatic motion
              </p>
            </div>
          </div>

          {swarmStatusMsg && (
            <p
              role="status"
              className="pt-4 border-t border-[#1E2636] text-xs text-emerald-400 font-mono tabular-nums"
            >
              {swarmStatusMsg}
            </p>
          )}
        </div>

        {/* 6 Domain Agent Reports (Top-Level Single-Elevation Grid) */}
        {agentReports.length > 0 && (
          <section className="space-y-3">
            <h3 className="font-display text-base font-semibold text-slate-100">
              Swarm Execution Ledger (6 Specialized Agents)
            </h3>
            <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
              {agentReports.map((rep) => (
                <div
                  key={rep.agentId}
                  className="p-4 rounded-xl bg-[#121721] border border-[#1E2636] space-y-2"
                >
                  <div className="flex items-center justify-between gap-2 text-xs">
                    <span className="font-semibold text-slate-100">{rep.agentTitle}</span>
                    <span className="text-emerald-400 font-mono">Completed</span>
                  </div>
                  <p className="text-xs text-slate-300 leading-relaxed">{rep.actionTaken}</p>
                  <p className="text-[11px] font-mono tabular-nums text-amber-300">
                    {rep.measurableLift}
                  </p>
                </div>
              ))}
            </div>
          </section>
        )}

        {/* Closed-Loop Monetization, Lead-Magnet & Creator JV Kit */}
        <div className="grid grid-cols-1 lg:grid-cols-12 gap-6 items-stretch">
          <div className="lg:col-span-6 bg-[#121721] border border-[#1E2636] rounded-xl p-6 space-y-4">
            <div className="flex items-center justify-between gap-3 pb-3 border-b border-[#1E2636]">
              <div>
                <h3 className="font-display text-base font-semibold text-slate-100">
                  Companion Digital Playbook &amp; Pre-YPP Funnel
                </h3>
                <p className="text-xs text-slate-400">
                  Monetize from view #1 before AdSense thresholds via automated companion guides and partner links.
                </p>
              </div>
              {monetization && (
                <button
                  type="button"
                  onClick={() =>
                    downloadTextAsset(
                      `# ${monetization.leadMagnetTitle}\n\n${monetization.leadMagnetOutline
                        .map((c) => `- ${c}`)
                        .join('\n')}\n\n## YouTube Description Block\n${
                        monetization.affiliateDescBlock
                      }\n`,
                      `${project.projectId}_monetization_playbook.md`,
                      'text/markdown;charset=utf-8'
                    )
                  }
                  className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-medium text-slate-200 bg-[#0B0E14] border border-[#1E2636] rounded-lg hover:border-slate-600 transition-colors whitespace-nowrap shrink-0"
                >
                  <Download className="w-3.5 h-3.5" aria-hidden="true" />
                  Export Playbook (.md)
                </button>
              )}
            </div>

            {monetization ? (
              <div className="space-y-4 text-xs">
                <div className="space-y-2">
                  <p className="font-semibold text-slate-100">{monetization.leadMagnetTitle}</p>
                  <ul className="space-y-1.5 text-slate-300">
                    {monetization.leadMagnetOutline.map((item, i) => (
                      <li key={i}>{item}</li>
                    ))}
                  </ul>
                </div>

                <div className="pt-3 border-t border-[#1E2636] space-y-1.5">
                  <span className="text-slate-400">
                    Injected YouTube Affiliate &amp; Lead-Magnet Block
                  </span>
                  <pre className="p-3 rounded-lg bg-[#0B0E14] text-[11px] font-mono text-slate-200 whitespace-pre-wrap">
                    {monetization.affiliateDescBlock}
                  </pre>
                </div>
              </div>
            ) : (
              <p className="text-xs text-slate-400 py-4">
                Click &ldquo;Run 6-Agent Swarm Fanout&rdquo; above to compile the Companion Playbook outline, Pre-YPP affiliate description block, and 50/50 Creator Partner pitch for this video.
              </p>
            )}
          </div>

          <div className="lg:col-span-6 bg-[#121721] border border-[#1E2636] rounded-xl p-6 space-y-4">
            <div className="flex items-center justify-between gap-3 pb-3 border-b border-[#1E2636]">
              <div>
                <h3 className="font-display text-base font-semibold text-slate-100">
                  Creator 50/50 Joint-Venture &amp; X Organic Distribution
                </h3>
                <p className="text-xs text-slate-400">
                  Value-first B2B creator partnership outreach paired with organic X thread hooks.
                </p>
              </div>
              {monetization && (
                <button
                  type="button"
                  onClick={() =>
                    void handleCopyText(
                      'jv_pitch',
                      `Subject: ${monetization.partnerPitchSubject}\n\n${monetization.partnerPitchBody}`
                    )
                  }
                  className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-medium text-amber-300 bg-[#0B0E14] border border-[#1E2636] rounded-lg hover:border-amber-400/50 transition-colors whitespace-nowrap shrink-0"
                >
                  {copiedId === 'jv_pitch' ? (
                    <>
                      <Check className="w-3.5 h-3.5" aria-hidden="true" />
                      Copied Pitch
                    </>
                  ) : (
                    <>
                      <Copy className="w-3.5 h-3.5" aria-hidden="true" />
                      Copy JV Pitch
                    </>
                  )}
                </button>
              )}
            </div>

            {monetization ? (
              <div className="space-y-4 text-xs">
                <div className="space-y-1.5">
                  <p className="text-slate-400 font-mono">
                    Subject: {monetization.partnerPitchSubject}
                  </p>
                  <p className="text-slate-200 leading-relaxed">{monetization.partnerPitchBody}</p>
                </div>
                <div className="pt-3 border-t border-[#1E2636] space-y-1.5">
                  <span className="text-slate-400">Synced X Organic Thread Hook</span>
                  <pre className="p-3 rounded-lg bg-[#0B0E14] text-[11px] font-mono text-slate-200 whitespace-pre-wrap">
                    {monetization.xOrganicThreadHook}
                  </pre>
                </div>
              </div>
            ) : (
              <p className="text-xs text-slate-400 py-4">
                Run the 6-Agent Swarm above to generate tailored creator JV outreach copy and organic X thread starters from your active project thesis.
              </p>
            )}
          </div>
        </div>
      </div>
    );
  }

  // mode === 'craft' -> ArtCraft 6-App Suite Bridge + Remotion TSX / Claude Skill Exporter
  return (
    <div className="space-y-8">
      {/* ArtCraft Native Rust Ecosystem Bridge (Single-Elevation Grid) */}
      <section className="space-y-4">
        <div className="space-y-1">
          <h2 className="font-display text-lg font-semibold text-slate-100 inline-flex items-center gap-2">
            <Layers className="w-4 h-4 text-amber-400" aria-hidden="true" />
            ArtCraft Creative Suite CLI &amp; MCP Bridge (FilmCraft · SoundCraft · EffectCraft)
          </h2>
          <p className="text-xs text-slate-400">
            Every timeline cut, LUFS target, Color LUT, and spring motion layer maps cleanly to native Rust CLI and stdio MCP commands synchronized to revision r{project.videoRevision}.
          </p>
        </div>

        <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
          {artCraftApps.map((app) => (
            <div
              key={app.appId}
              className="p-5 rounded-xl bg-[#121721] border border-[#1E2636] flex flex-col justify-between space-y-3"
            >
              <div className="space-y-1.5">
                <div className="flex items-center justify-between gap-2">
                  <span className="text-sm font-semibold text-slate-100">{app.name}</span>
                  <span className="text-[11px] font-mono text-slate-400">
                    {app.adobeEquivalent}
                  </span>
                </div>
                <p className="text-xs text-slate-400 leading-relaxed">{app.roleSummary}</p>
              </div>

              <div className="space-y-2 pt-3 border-t border-[#1E2636]">
                <pre className="p-2.5 rounded bg-[#0B0E14] text-[11px] font-mono text-amber-300 overflow-x-auto">
                  {app.cliCommand}
                </pre>
                <div className="flex items-center justify-between gap-2 text-[11px] font-mono text-slate-400">
                  <span className="truncate">{app.mcpServerCmd}</span>
                  <button
                    type="button"
                    onClick={() =>
                      void handleCopyText(app.appId, `${app.cliCommand}\n# MCP: ${app.mcpServerCmd}`)
                    }
                    className="inline-flex items-center gap-1 text-slate-200 hover:text-amber-300 whitespace-nowrap shrink-0"
                  >
                    {copiedId === app.appId ? (
                      <>
                        <Check className="w-3 h-3" aria-hidden="true" />
                        Copied
                      </>
                    ) : (
                      <>
                        <Copy className="w-3 h-3" aria-hidden="true" />
                        Copy CLI
                      </>
                    )}
                  </button>
                </div>
              </div>
            </div>
          ))}
        </div>
      </section>

      {/* Programmatic Remotion TSX, beats.json & Claude Code Video Skill Pack */}
      <div className="bg-[#121721] border border-[#1E2636] rounded-xl p-6 space-y-4">
        <div className="flex flex-col lg:flex-row lg:items-center justify-between gap-4 pb-3 border-b border-[#1E2636]">
          <div className="space-y-1">
            <h3 className="font-display text-base font-semibold text-slate-100 inline-flex items-center gap-2">
              <Terminal className="w-4 h-4 text-amber-400" aria-hidden="true" />
              Programmatic Remotion TSX, Beats.json &amp; Claude Code Skill Pack
            </h3>
            <p className="text-xs text-slate-400">
              Export ready-to-render React spring compositions, word-exact beats.json contracts, and agent SKILL.md definitions.
            </p>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <div className="flex items-center p-0.5 bg-[#0B0E14] border border-[#1E2636] rounded-lg">
              <button
                type="button"
                onClick={() => setActiveCodePreview('remotion')}
                className={`px-3 py-1.5 text-xs font-medium rounded-md transition-colors whitespace-nowrap ${
                  activeCodePreview === 'remotion'
                    ? 'bg-slate-800 text-slate-100'
                    : 'text-slate-400 hover:text-slate-200'
                }`}
              >
                OpusCraftComposition.tsx
              </button>
              <button
                type="button"
                onClick={() => setActiveCodePreview('beats')}
                className={`px-3 py-1.5 text-xs font-medium rounded-md transition-colors whitespace-nowrap ${
                  activeCodePreview === 'beats'
                    ? 'bg-slate-800 text-slate-100'
                    : 'text-slate-400 hover:text-slate-200'
                }`}
              >
                beats.json
              </button>
              <button
                type="button"
                onClick={() => setActiveCodePreview('skill')}
                className={`px-3 py-1.5 text-xs font-medium rounded-md transition-colors whitespace-nowrap ${
                  activeCodePreview === 'skill'
                    ? 'bg-slate-800 text-slate-100'
                    : 'text-slate-400 hover:text-slate-200'
                }`}
              >
                SKILL.md
              </button>
            </div>

            <button
              type="button"
              onClick={() => {
                const filename =
                  activeCodePreview === 'remotion'
                    ? `${project.projectId}_Remotion.tsx`
                    : activeCodePreview === 'beats'
                    ? 'beats.json'
                    : 'SKILL.md';
                downloadTextAsset(codePreviewContent, filename);
              }}
              className="inline-flex items-center gap-1.5 px-3.5 py-1.5 text-xs font-semibold text-slate-950 bg-amber-400 rounded-lg hover:bg-amber-300 transition-colors whitespace-nowrap shrink-0"
            >
              <Download className="w-3.5 h-3.5" aria-hidden="true" />
              Download Active File
            </button>
          </div>
        </div>

        <pre className="p-4 rounded-lg bg-[#0B0E14] border border-[#1E2636] text-xs font-mono text-slate-200 overflow-x-auto max-h-[360px]">
          {codePreviewContent}
        </pre>
      </div>
    </div>
  );
}

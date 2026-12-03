import {
  CameraRigId,
  ClonedWorkflowResult,
  McpCommandResult,
  OpuscarStyleId,
  ProjectState,
  TranspiledDagNode,
} from './types';
import {
  applyCameraRigToClip,
  applySplitAtFlicks,
  applyStyleToClip,
  evaluatePublishingCompliance,
  getTotalDurationFlicks,
} from './timelineStore';
import { evaluateSceneCamerasBaseline } from './directorSim';
import { flicksToSeconds, secondsToFlicks } from './flicks';

export const SAMPLE_N8N_WORKFLOW_JSON = JSON.stringify(
  {
    name: 'Daily Tech Brief -> OpusCraft Render -> Social Publish',
    nodes: [
      {
        id: 'n1',
        name: 'Morning Cron Trigger',
        type: 'n8n-nodes-base.scheduleTrigger',
        parameters: { rule: '0 8 * * *' },
      },
      {
        id: 'n2',
        name: 'Fetch Research Feed',
        type: 'n8n-nodes-base.httpRequest',
        parameters: {
          url: 'https://api.exa.ai/search',
          headerParameters: {
            Authorization: 'Bearer sk-live-exa-99481029384',
          },
        },
      },
      {
        id: 'n3',
        name: 'OpusCraft Storyboard & Q-Map Render',
        type: '@langchain/n8n-agent',
        parameters: {
          model: 'gemini-3.8-flash',
          apiKey: 'AIzaSyFakeLeakedKeyInSharedJson123',
        },
      },
      {
        id: 'n4',
        name: 'Human Editorial Approval Gate',
        type: 'n8n-nodes-base.wait',
        parameters: { resume: 'webhook' },
      },
      {
        id: 'n5',
        name: 'Publish YouTube + Reels + X via Postiz',
        type: 'n8n-nodes-base.postiz',
        parameters: {
          platforms: ['youtube', 'instagram', 'x'],
          postizToken: 'pz_secret_88271625',
        },
      },
    ],
    connections: {
      'Morning Cron Trigger': { main: [[{ node: 'Fetch Research Feed' }]] },
      'Fetch Research Feed': { main: [[{ node: 'OpusCraft Storyboard & Q-Map Render' }]] },
      'OpusCraft Storyboard & Q-Map Render': { main: [[{ node: 'Human Editorial Approval Gate' }]] },
      'Human Editorial Approval Gate': { main: [[{ node: 'Publish YouTube + Reels + X via Postiz' }]] },
    },
  },
  null,
  2
);

const SECRET_KEY_REGEX = /(authorization|api[_-]?key|token|secret|password|bearer)/i;

function scrubParametersForSecrets(
  obj: unknown,
  nodeSlug: string,
  found: string[]
): void {
  if (!obj || typeof obj !== 'object') return;
  for (const [k, v] of Object.entries(obj as Record<string, unknown>)) {
    if (typeof v === 'string' && (SECRET_KEY_REGEX.test(k) || /^Bearer\s+\S+/i.test(v))) {
      const handle = `secret://keyring_${nodeSlug}_${k.toLowerCase().replace(/[^a-z0-9]/g, '_')}`;
      found.push(handle);
    } else if (typeof v === 'object' && v !== null) {
      scrubParametersForSecrets(v, nodeSlug, found);
    }
  }
}

function mapNativeRustExecutor(foreignType: string): { executor: string; latencyMs: number } {
  const lower = foreignType.toLowerCase();
  if (lower.includes('schedule') || lower.includes('cron') || lower.includes('webhook')) {
    return { executor: 'tokio_cron_axum::TriggerNode', latencyMs: 2 };
  }
  if (lower.includes('http') || lower.includes('webhook') || lower.includes('fetch')) {
    return { executor: 'reqwest_retry::HttpConnector (Keyring TLS)', latencyMs: 140 };
  }
  if (lower.includes('if') || lower.includes('switch') || lower.includes('filter')) {
    return { executor: 'rust_logic_graph::ReteRuleEval', latencyMs: 1 };
  }
  if (lower.includes('wait') || lower.includes('approval')) {
    return { executor: 'treadle::HumanReviewGate (MCP Elicitation)', latencyMs: 15 };
  }
  if (lower.includes('agent') || lower.includes('langchain') || lower.includes('openai') || lower.includes('gemini')) {
    return { executor: 'rig_core::StudioPipelineOrchestrator', latencyMs: 850 };
  }
  if (lower.includes('code') || lower.includes('function')) {
    return { executor: 'wasmtime_wasi::SandboxedScript (16MB Cap)', latencyMs: 8 };
  }
  return { executor: 'social_publisher::NativeMultiPlatformSink', latencyMs: 320 };
}

function detectDagCycle(nodes: TranspiledDagNode[]): boolean {
  const byId = new Map(nodes.map((n) => [n.id, n]));
  const visiting = new Set<string>();
  const visited = new Set<string>();

  const dfs = (id: string): boolean => {
    if (visiting.has(id)) return true;
    if (visited.has(id)) return false;
    visiting.add(id);
    const node = byId.get(id);
    if (node) {
      for (const dep of node.dependsOn) {
        if (dfs(dep)) return true;
      }
    }
    visiting.delete(id);
    visited.add(id);
    return false;
  };

  for (const n of nodes) {
    if (dfs(n.id)) return true;
  }
  return false;
}

/**
 * Parses foreign n8n or Zapier workflow JSON, scrubs raw credentials into OS Keyring handles,
 * validates cycle-free DAG topology, and transpiles nodes into native studio executors.
 */
export function cloneExternalWorkflow(rawJson: string): ClonedWorkflowResult {
  if (!rawJson.trim()) {
    return {
      workflowName: 'Untitled',
      sourcePlatform: 'n8n',
      valid: false,
      error: 'Workflow JSON cannot be empty.',
      scrubbedCount: 0,
      hasCycle: false,
      nodes: [],
    };
  }

  let parsed: Record<string, unknown>;
  try {
    parsed = JSON.parse(rawJson) as Record<string, unknown>;
  } catch (err) {
    return {
      workflowName: 'Invalid JSON',
      sourcePlatform: 'n8n',
      valid: false,
      error: `Invalid JSON syntax: ${(err as Error).message}`,
      scrubbedCount: 0,
      hasCycle: false,
      nodes: [],
    };
  }

  // Support both n8n { nodes: [], connections: {} } and Zapier { title, steps: [] }
  const isZapier = Array.isArray(parsed.steps) && !Array.isArray(parsed.nodes);
  const rawNodes = (isZapier ? parsed.steps : parsed.nodes) as Array<Record<string, unknown>> | undefined;

  if (!Array.isArray(rawNodes) || rawNodes.length === 0) {
    return {
      workflowName: String(parsed.name || parsed.title || 'Unnamed Workflow'),
      sourcePlatform: isZapier ? 'zapier' : 'n8n',
      valid: false,
      error: 'Workflow JSON must contain a non-empty "nodes" (n8n) or "steps" (Zapier) array.',
      scrubbedCount: 0,
      hasCycle: false,
      nodes: [],
    };
  }

  const nameToId = new Map<string, string>();
  rawNodes.forEach((n, idx) => {
    const id = String(n.id || `step_${idx + 1}`);
    const name = String(n.name || n.title || id);
    nameToId.set(name, id);
  });

  // Build reverse dependency edges from n8n connections or sequential Zapier steps
  const incomingDeps = new Map<string, string[]>();
  if (!isZapier && parsed.connections && typeof parsed.connections === 'object') {
    for (const [sourceName, targetsObj] of Object.entries(
      parsed.connections as Record<string, Record<string, unknown>>
    )) {
      const sourceId = nameToId.get(sourceName);
      const mainBranches = targetsObj?.main;
      if (sourceId && Array.isArray(mainBranches)) {
        for (const branch of mainBranches) {
          if (Array.isArray(branch)) {
            for (const edge of branch as Array<Record<string, unknown>>) {
              const targetId = nameToId.get(String(edge.node || ''));
              if (targetId) {
                const list = incomingDeps.get(targetId) ?? [];
                if (!list.includes(sourceId)) list.push(sourceId);
                incomingDeps.set(targetId, list);
              }
            }
          }
        }
      }
    }
  }

  let totalScrubbed = 0;
  const transpiledNodes: TranspiledDagNode[] = rawNodes.map((n, idx) => {
    const id = String(n.id || `step_${idx + 1}`);
    const label = String(n.name || n.title || `Step ${idx + 1}`);
    const originalType = String(n.type || n.app || 'custom.step');
    const slug = id.replace(/[^a-zA-Z0-9]/g, '').toLowerCase() || `n${idx}`;

    const scrubbedSecrets: string[] = [];
    scrubParametersForSecrets(n.parameters ?? n.params ?? n, slug, scrubbedSecrets);
    totalScrubbed += scrubbedSecrets.length;

    const { executor, latencyMs } = mapNativeRustExecutor(originalType);
    const dependsOn = isZapier
      ? idx > 0
        ? [String(rawNodes[idx - 1].id || `step_${idx}`)]
        : []
      : incomingDeps.get(id) ?? [];

    return {
      id,
      originalType,
      nativeRustExecutor: executor,
      label,
      scrubbedSecrets,
      dependsOn,
      estimatedLatencyMs: latencyMs,
    };
  });

  const hasCycle = detectDagCycle(transpiledNodes);

  return {
    workflowName: String(parsed.name || parsed.title || 'Cloned Studio Workflow'),
    sourcePlatform: isZapier ? 'zapier' : 'n8n',
    valid: !hasCycle,
    error: hasCycle ? 'Cycle detected in workflow graph; DAG execution requires acyclic edges.' : undefined,
    scrubbedCount: totalScrubbed,
    hasCycle,
    nodes: transpiledNodes,
  };
}

/**
 * Executes an inbound MCP Tool Call against ProjectState using the Unified Command Registry
 * with optimistic base_revision concurrency protection.
 */
export function executeMcpToolCall(
  project: ProjectState,
  toolName: string,
  args: Record<string, unknown>
): { nextProject: ProjectState; result: McpCommandResult } {
  const baseRevision =
    typeof args.base_revision === 'number' ? args.base_revision : project.videoRevision;

  if (baseRevision < project.videoRevision) {
    return {
      nextProject: project,
      result: {
        ok: false,
        toolName,
        previousRevision: project.videoRevision,
        newRevision: project.videoRevision,
        conflictError: `RevisionConflict: Agent sent base_revision=${baseRevision}, but studio timeline is at videoRevision=${project.videoRevision}. Fetch context.get_signal and rebase.`,
        summary: 'Optimistic lock rejected stale agent mutation.',
        payload: { currentRevision: project.videoRevision },
      },
    };
  }

  if (toolName === 'context.get_signal') {
    const compliance = evaluatePublishingCompliance(project);
    return {
      nextProject: project,
      result: {
        ok: true,
        toolName,
        previousRevision: project.videoRevision,
        newRevision: project.videoRevision,
        summary: `Returned active context signal for ${project.clips.length} clips (${compliance.totalDurationSec}s).`,
        payload: {
          videoRevision: project.videoRevision,
          aspectRatio: project.aspectRatio,
          fps: project.fps,
          totalDurationSec: compliance.totalDurationSec,
          clipIds: project.clips.map((c) => ({ id: c.id, title: c.title, cameraRig: c.cameraRig })),
          compliance,
        },
      },
    };
  }

  if (toolName === 'director.simulate_6cam') {
    const clipIndex = typeof args.clip_index === 'number' ? args.clip_index : 0;
    const target = project.clips[Math.max(0, Math.min(project.clips.length - 1, clipIndex))];
    const prev = clipIndex > 0 ? project.clips[clipIndex - 1] : undefined;
    const next = clipIndex < project.clips.length - 1 ? project.clips[clipIndex + 1] : undefined;
    const ranked = evaluateSceneCamerasBaseline(target, prev, next);
    const winner = ranked[0];

    const updated =
      args.auto_apply === true
        ? applyCameraRigToClip(project, target.id, winner.rigId, winner.overallScore, winner.rationale)
        : project;

    return {
      nextProject: updated,
      result: {
        ok: true,
        toolName,
        previousRevision: project.videoRevision,
        newRevision: updated.videoRevision,
        summary: `Simulated 6 virtual cameras on "${target.title}". Top shot: ${winner.label} (${winner.overallScore}/100).`,
        payload: {
          sceneId: target.id,
          recommendedRig: winner.rigId,
          score: winner.overallScore,
          topThree: ranked.slice(0, 3).map((r) => ({ rig: r.rigId, score: r.overallScore })),
        },
      },
    };
  }

  if (toolName === 'timeline.split_at_sec') {
    const atSec = typeof args.timestamp_sec === 'number' ? args.timestamp_sec : 3.0;
    const splitRes = applySplitAtFlicks(project, secondsToFlicks(atSec));
    return {
      nextProject: splitRes.next,
      result: {
        ok: splitRes.splitSucceeded,
        toolName,
        previousRevision: project.videoRevision,
        newRevision: splitRes.next.videoRevision,
        conflictError: splitRes.splitSucceeded ? undefined : splitRes.reason,
        summary: splitRes.splitSucceeded
          ? `Split timeline at ${atSec.toFixed(2)}s into ${splitRes.next.clips.length} contiguous Flicks clips.`
          : `Split skipped: ${splitRes.reason}`,
        payload: {
          clipCount: splitRes.next.clips.length,
          totalDurationSec: flicksToSeconds(getTotalDurationFlicks(splitRes.next)),
        },
      },
    };
  }

  if (toolName === 'mograph.apply_opuscar_style') {
    const style = (args.style_id as OpuscarStyleId) || OpuscarStyleId.BlueprintTechnical;
    let nextProj = project;
    for (const c of project.clips) {
      nextProj = applyStyleToClip(nextProj, c.id, style);
    }
    // Single atomic transaction revision bump
    nextProj = { ...nextProj, videoRevision: project.videoRevision + 1 };
    return {
      nextProject: nextProj,
      result: {
        ok: true,
        toolName,
        previousRevision: project.videoRevision,
        newRevision: nextProj.videoRevision,
        summary: `Applied stateless "${style}" shader invariants across all ${nextProj.clips.length} timeline scenes.`,
        payload: { appliedStyle: style, videoRevision: nextProj.videoRevision },
      },
    };
  }

  return {
    nextProject: project,
    result: {
      ok: false,
      toolName,
      previousRevision: project.videoRevision,
      newRevision: project.videoRevision,
      conflictError: `Unknown MCP tool "${toolName}".`,
      summary: `Tool "${toolName}" is not registered in UnifiedCommandRegistry.`,
      payload: {
        supportedTools: [
          'context.get_signal',
          'director.simulate_6cam',
          'timeline.split_at_sec',
          'mograph.apply_opuscar_style',
        ],
      },
    },
  };
}

export const AGENT_CONFIG_SNIPPETS: Record<
  'claude_code' | 'codex' | 'antigravity' | 'grok_build' | 'cursor' | 'opencode',
  { label: string; configFile: string; snippet: string }
> = {
  claude_code: {
    label: 'Claude Code',
    configFile: '.mcp.json + CLAUDE.md',
    snippet: `{
  "mcpServers": {
    "opuscraft-engine": {
      "command": "opuscraft-cli",
      "args": ["mcp", "serve", "--stdio"]
    }
  }
}`,
  },
  codex: {
    label: 'OpenAI Codex',
    configFile: '~/.codex/config.toml',
    snippet: `[mcp_servers.opuscraft]
command = "opuscraft-cli"
args = ["mcp", "serve", "--stdio", "--sandbox-safe"]`,
  },
  antigravity: {
    label: 'Antigravity',
    configFile: 'agy-mcp-hub.json',
    snippet: `{
  "hubServers": {
    "opuscraft": {
      "transport": "streamable-http",
      "url": "http://127.0.0.1:19789/mcp",
      "capabilities": ["tasks", "elicitation", "lumagrid"]
    }
  }
}`,
  },
  grok_build: {
    label: 'Grok Build',
    configFile: '~/.grok/config.toml',
    snippet: `[mcp.opuscraft]
transport = "stdio"
bin = "opuscraft-cli"
args = ["mcp", "serve", "--acp-bridge"]`,
  },
  cursor: {
    label: 'Cursor',
    configFile: '.cursor/mcp.json',
    snippet: `{
  "mcpServers": {
    "opuscraft-studio": {
      "url": "http://127.0.0.1:19789/mcp"
    }
  }
}`,
  },
  opencode: {
    label: 'OpenCode',
    configFile: 'opencode.json',
    snippet: `{
  "$schema": "https://opencode.ai/config.json",
  "mcp": {
    "opuscraft": {
      "type": "local",
      "command": ["opuscraft-cli", "mcp", "serve", "--stdio"]
    }
  }
}`,
  },
};

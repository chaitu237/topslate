import React, { useEffect, useMemo, useRef, useState } from 'react';
import { flicksToSeconds } from '../engine/flicks';
import {
  runAutonomousSwarmFanout,
  SwarmEnrichmentOverrides,
} from '../engine/swarmOrchestrator';
import { getTotalDurationFlicks } from '../engine/timelineStore';
import { ProjectState } from '../engine/types';
import { Loader2, MessageSquare, RotateCcw, Send, X } from 'lucide-react';

interface StudioChatDrawerProps {
  isOpen: boolean;
  onClose: () => void;
  project: ProjectState;
  onUpdateProject?: (updater: (prev: ProjectState) => ProjectState) => void;
}

interface ChatTurn {
  id: string;
  role: 'user' | 'model';
  text: string;
  model?: string;
}

const CHAT_MODELS: Array<{ id: string; label: string }> = [
  { id: 'gemini-3.8-flash', label: 'Gemini 3.8 Flash · General Studio (Default)' },
  { id: 'gemini-3.1-flash-lite', label: 'Gemini 3.1 Flash-Lite · Fast Low-Latency' },
  { id: 'gemini-4-argon', label: 'Gemini 4 Argon · Complex Interactive' },
  { id: 'gemini-4-carbon', label: 'Gemini 4 Carbon · Deep Reasoning Critique' },
];

const ROLE_PRESETS: Array<{ id: string; label: string }> = [
  { id: 'director', label: 'Principal Film Director & Editor' },
  { id: 'researcher', label: 'Fact-Check & Thesis Producer' },
  { id: 'growth', label: 'YouTube / Reels / X Strategist' },
];

const STARTER_PROMPTS = [
  '/swarm · Run 6-Agent Production & Monetization Fanout',
  'Audit my 4 Q-Map scenes for pacing and 180° camera continuity.',
  'Suggest a sharper opening hook and quantitative callout for Scene 1.',
];

export function StudioChatDrawer({
  isOpen,
  onClose,
  project,
  onUpdateProject,
}: StudioChatDrawerProps) {
  const [selectedModel, setSelectedModel] = useState<string>('gemini-3.8-flash');
  const [rolePreset, setRolePreset] = useState<string>('director');
  const [messages, setMessages] = useState<ChatTurn[]>([
    {
      id: 'welcome_turn',
      role: 'model',
      text: 'Studio Copilot ready. Type /swarm to fan out the 6-agent production & monetization pipeline, or ask about Q-Map cuts, ShotBench framing, Remotion springs, and social hooks.',
      model: 'gemini-3.8-flash',
    },
  ]);
  const [draft, setDraft] = useState<string>('');
  const [isSending, setIsSending] = useState<boolean>(false);
  const [chatError, setChatError] = useState<string | null>(null);

  const threadEndRef = useRef<HTMLDivElement | null>(null);

  const projectContextSummary = useMemo(() => {
    const totalSec = flicksToSeconds(getTotalDurationFlicks(project)).toFixed(1);
    const sceneLines = project.clips
      .map(
        (c, idx) =>
          `${idx + 1}. ${c.title} (${flicksToSeconds(c.durationFlicks).toFixed(1)}s, ${c.cameraRig}, ${c.opuscarStyle}): "${c.narration}"`
      )
      .join('\n');
    return `Title: ${project.title}\nAspect Ratio: ${project.aspectRatio} @ ${project.fps}fps (${totalSec}s total)\nCreator Thesis: ${project.creatorThesis}\nScenes:\n${sceneLines}`;
  }, [project]);

  useEffect(() => {
    if (isOpen) {
      threadEndRef.current?.scrollIntoView({ behavior: 'smooth' });
    }
  }, [messages, isOpen]);

  const sendPrompt = async (promptText: string) => {
    const trimmed = promptText.trim();
    if (!trimmed || isSending) return;

    setChatError(null);
    const userTurn: ChatTurn = {
      id: `user_${Date.now()}`,
      role: 'user',
      text: trimmed,
    };

    const historyPayload = messages
      .filter((m) => m.id !== 'welcome_turn')
      .map((m) => ({ role: m.role, text: m.text }));

    setMessages((prev) => [...prev, userTurn]);
    setDraft('');
    setIsSending(true);

    // Handle /swarm 6-Agent Production & Monetization Fanout directly against live ProjectState
    if (trimmed.toLowerCase().startsWith('/swarm')) {
      try {
        let overrides: SwarmEnrichmentOverrides = {};
        try {
          const controller = new AbortController();
          const timer = window.setTimeout(() => controller.abort(), 4000);
          const resp = await fetch('/api/swarm/execute', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            signal: controller.signal,
            body: JSON.stringify({
              title: project.title,
              topicPrompt: project.topicPrompt,
              creatorThesis: project.creatorThesis,
              firstSceneNarration: project.clips[0]?.narration ?? '',
              lastSceneNarration: project.clips[project.clips.length - 1]?.narration ?? '',
            }),
          });
          window.clearTimeout(timer);
          if (resp.ok) {
            const payload = await resp.json();
            if (payload?.enrichment) {
              overrides = payload.enrichment as SwarmEnrichmentOverrides;
            }
          }
        } catch {
          // Deterministic engine fallback when offline or without key
        }

        const result = runAutonomousSwarmFanout(project, overrides);
        onUpdateProject?.(() => result.nextProject);

        const ledgerText = result.agentReports
          .map((r) => `• ${r.agentTitle}: ${r.measurableLift}`)
          .join('\n');

        setMessages((prev) => [
          ...prev,
          {
            id: `swarm_${Date.now()}`,
            role: 'model',
            text: `Executed 6-Agent /swarm Fanout (Revision r${result.nextProject.videoRevision}):\nRetention Score: ${result.beforeAudit.overallRetentionScore} → ${result.afterAudit.overallRetentionScore}/100\n\n${ledgerText}\n\nCompanion Playbook: "${result.nextProject.monetization?.leadMagnetTitle}"`,
            model: 'opuscraft-6-agent-swarm',
          },
        ]);
      } finally {
        setIsSending(false);
      }
      return;
    }

    try {
      const resp = await fetch('/api/chat/message', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          message: trimmed,
          history: historyPayload,
          model: selectedModel,
          rolePreset,
          projectContext: projectContextSummary,
        }),
      });
      const data = await resp.json();
      if (!resp.ok) {
        throw new Error(data.error || 'Chat request failed.');
      }

      setMessages((prev) => [
        ...prev,
        {
          id: `model_${Date.now()}`,
          role: 'model',
          text: String(data.reply || 'No response text returned.'),
          model: String(data.model || selectedModel),
        },
      ]);
    } catch (err) {
      setChatError(
        err instanceof Error ? err.message : 'Unable to reach Studio Copilot.'
      );
    } finally {
      setIsSending(false);
    }
  };

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    void sendPrompt(draft);
  };

  if (!isOpen) return null;

  return (
    <aside
      aria-label="Studio Copilot Multi-Turn Chat"
      className="fixed inset-y-0 right-0 z-40 w-full max-w-md bg-[#121721] border-l border-[#1E2636] shadow-2xl flex flex-col"
    >
      <div className="px-5 py-4 border-b border-[#1E2636] flex items-center justify-between gap-3">
        <div className="flex items-center gap-2 min-w-0">
          <MessageSquare className="w-4 h-4 text-amber-400 shrink-0" aria-hidden="true" />
          <h2 className="font-display text-base font-semibold text-slate-100 truncate">
            Studio Copilot Chat
          </h2>
        </div>

        <div className="flex items-center gap-1.5 shrink-0">
          <button
            type="button"
            onClick={() => {
              setChatError(null);
              setMessages([
                {
                  id: 'welcome_turn',
                  role: 'model',
                  text: 'Conversation reset. Ask anything about your active timeline, camera blocking, or publishing strategy.',
                  model: selectedModel,
                },
              ]);
            }}
            aria-label="Reset chat conversation"
            className="p-1.5 text-slate-400 hover:text-slate-100 rounded-md hover:bg-[#0B0E14] transition-colors"
          >
            <RotateCcw className="w-4 h-4" aria-hidden="true" />
          </button>
          <button
            type="button"
            onClick={onClose}
            aria-label="Close Studio Copilot Chat"
            className="p-1.5 text-slate-400 hover:text-slate-100 rounded-md hover:bg-[#0B0E14] transition-colors"
          >
            <X className="w-4 h-4" aria-hidden="true" />
          </button>
        </div>
      </div>

      {/* Model & System Instruction Role Controls */}
      <div className="px-5 py-3 bg-[#0B0E14] border-b border-[#1E2636] grid grid-cols-1 sm:grid-cols-2 gap-2.5">
        <div>
          <label htmlFor="copilot-model-select" className="block text-[11px] text-slate-400 mb-1">
            Gemini Reasoning Tier
          </label>
          <select
            id="copilot-model-select"
            value={selectedModel}
            onChange={(e) => setSelectedModel(e.target.value)}
            className="w-full px-2.5 py-1.5 text-xs font-mono text-slate-100 bg-[#121721] border border-[#1E2636] rounded-md focus:outline-none focus:border-amber-400"
          >
            {CHAT_MODELS.map((m) => (
              <option key={m.id} value={m.id}>
                {m.label}
              </option>
            ))}
          </select>
        </div>

        <div>
          <label htmlFor="copilot-role-select" className="block text-[11px] text-slate-400 mb-1">
            System Role Persona
          </label>
          <select
            id="copilot-role-select"
            value={rolePreset}
            onChange={(e) => setRolePreset(e.target.value)}
            className="w-full px-2.5 py-1.5 text-xs text-slate-100 bg-[#121721] border border-[#1E2636] rounded-md focus:outline-none focus:border-amber-400"
          >
            {ROLE_PRESETS.map((r) => (
              <option key={r.id} value={r.id}>
                {r.label}
              </option>
            ))}
          </select>
        </div>
      </div>

      {/* Scrollable Multi-Turn Conversation Thread */}
      <div className="flex-1 overflow-y-auto px-5 py-4 space-y-3">
        {messages.map((turn) => {
          const isUser = turn.role === 'user';
          return (
            <div
              key={turn.id}
              className={`flex flex-col ${isUser ? 'items-end' : 'items-start'}`}
            >
              <div
                className={`max-w-[90%] rounded-xl px-3.5 py-2.5 text-xs leading-relaxed whitespace-pre-wrap ${
                  isUser
                    ? 'bg-amber-400 text-slate-950 font-medium'
                    : 'bg-[#0B0E14] border border-[#1E2636] text-slate-200'
                }`}
              >
                {turn.text}
              </div>
              {turn.model && !isUser && (
                <span className="mt-1 text-[10px] font-mono text-slate-500">
                  {turn.model}
                </span>
              )}
            </div>
          );
        })}

        {isSending && (
          <div className="flex items-center gap-2 text-xs text-slate-400 font-mono">
            <Loader2 className="w-3.5 h-3.5 animate-spin text-amber-400" aria-hidden="true" />
            <span>Thinking with {selectedModel}...</span>
          </div>
        )}

        {chatError && (
          <p
            role="alert"
            className="p-3 rounded-lg bg-red-950/40 border border-red-800/60 text-xs text-red-300"
          >
            {chatError}
          </p>
        )}

        <div ref={threadEndRef} />
      </div>

      {/* Quick Studio Context Starters */}
      <div className="px-5 py-2.5 border-t border-[#1E2636] bg-[#0B0E14]/60 flex flex-wrap gap-1.5">
        {STARTER_PROMPTS.map((prompt) => (
          <button
            key={prompt}
            type="button"
            disabled={isSending}
            onClick={() => void sendPrompt(prompt)}
            className="text-left px-2.5 py-1 text-[11px] text-slate-300 bg-[#121721] border border-[#1E2636] rounded-md hover:border-amber-400/50 transition-colors truncate max-w-full"
          >
            {prompt}
          </button>
        ))}
      </div>

      {/* Message Input Form */}
      <form
        onSubmit={handleSubmit}
        noValidate
        className="p-4 border-t border-[#1E2636] bg-[#121721] flex items-end gap-2"
      >
        <label htmlFor="copilot-chat-input" className="sr-only">
          Message Studio Copilot
        </label>
        <textarea
          id="copilot-chat-input"
          rows={2}
          value={draft}
          onChange={(e) => setDraft(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === 'Enter' && !e.shiftKey) {
              e.preventDefault();
              void sendPrompt(draft);
            }
          }}
          placeholder="Ask about scene cuts, camera lenses, script thesis, or social hooks..."
          className="flex-1 px-3 py-2 text-xs text-slate-100 bg-[#0B0E14] border border-[#1E2636] rounded-lg focus:outline-none focus:border-amber-400 resize-none"
        />
        <button
          type="submit"
          disabled={isSending || !draft.trim()}
          aria-label="Send chat message"
          className="inline-flex items-center justify-center gap-1.5 px-3.5 py-2.5 text-xs font-semibold text-slate-950 bg-amber-400 rounded-lg hover:bg-amber-300 disabled:opacity-50 transition-colors whitespace-nowrap shrink-0"
        >
          <Send className="w-3.5 h-3.5" aria-hidden="true" />
          Send
        </button>
      </form>
    </aside>
  );
}

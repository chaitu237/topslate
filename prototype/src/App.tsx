import { useCallback, useEffect, useState } from 'react';
import { AutomateWorkspace } from './components/AutomateWorkspace';
import { DirectorWorkspace } from './components/DirectorWorkspace';
import { EditorWorkspace } from './components/EditorWorkspace';
import { ExportModal } from './components/ExportModal';
import { GenerativeLabWorkspace } from './components/GenerativeLabWorkspace';
import { ModelsWorkspace } from './components/ModelsWorkspace';
import { Soundstage3DModal } from './components/Soundstage3DModal';
import { StoryWorkspace } from './components/StoryWorkspace';
import { StudioChatDrawer } from './components/StudioChatDrawer';
import { TopNav } from './components/TopNav';
import { INITIAL_MODEL_CATALOG } from './engine/memoryGovernor';
import { createInitialSeedProject, SCENE_KEYFRAME_URLS } from './engine/seedProject';
import {
  HardwareTier,
  ModelCatalogItem,
  ProjectState,
  WorkspaceTab,
} from './engine/types';
import { MessageSquare } from 'lucide-react';

function getInitialWorkspaceFromUrl(): WorkspaceTab {
  if (typeof window === 'undefined') return WorkspaceTab.Editor;
  const params = new URLSearchParams(window.location.search);
  const tabParam = params.get('tab') as WorkspaceTab | null;
  if (tabParam && Object.values(WorkspaceTab).includes(tabParam)) {
    return tabParam;
  }
  if (params.get('autostart') === '1') {
    return WorkspaceTab.Editor;
  }
  return WorkspaceTab.Story;
}

export default function App() {
  const [activeTab, setActiveTab] = useState<WorkspaceTab>(getInitialWorkspaceFromUrl);
  const [history, setHistory] = useState<{
    past: ProjectState[];
    present: ProjectState;
    future: ProjectState[];
  }>(() => ({
    past: [],
    present: createInitialSeedProject(),
    future: [],
  }));

  const [hardwareTier, setHardwareTier] = useState<HardwareTier>(HardwareTier.Tier2Prosumer);
  const [modelCatalog, setModelCatalog] = useState<ModelCatalogItem[]>(INITIAL_MODEL_CATALOG);
  const [isExportOpen, setIsExportOpen] = useState<boolean>(false);
  const [isChatOpen, setIsChatOpen] = useState<boolean>(false);
  const [soundstageSceneIdx, setSoundstageSceneIdx] = useState<number | null>(() => {
    if (typeof window === 'undefined') return null;
    const params = new URLSearchParams(window.location.search);
    return params.get('view') === 'stage3d' ? 0 : null;
  });
  const [imageCache, setImageCache] = useState<Map<string, HTMLImageElement>>(() => new Map());

  // Preload generated documentary scene keyframes for zero-flicker 60fps canvas rendering
  useEffect(() => {
    const urls = Array.from(
      new Set([
        ...Object.values(SCENE_KEYFRAME_URLS),
        ...history.present.clips.map((c) => c.imageUrl),
      ])
    );

    let cancelled = false;
    for (const url of urls) {
      if (!url || imageCache.has(url)) continue;
      const img = new Image();
      img.crossOrigin = 'anonymous';
      img.referrerPolicy = 'no-referrer';
      img.onload = () => {
        if (cancelled) return;
        setImageCache((prev) => {
          const next = new Map(prev);
          next.set(url, img);
          return next;
        });
      };
      img.src = url;
    }

    return () => {
      cancelled = true;
    };
  }, [history.present.clips, imageCache]);

  const handleUpdateProject = useCallback((updater: (prev: ProjectState) => ProjectState) => {
    setHistory((curr) => {
      const nextPresent = updater(curr.present);
      if (nextPresent === curr.present) return curr;
      return {
        past: [...curr.past.slice(-24), curr.present],
        present: nextPresent,
        future: [],
      };
    });
  }, []);

  const handleUndo = useCallback(() => {
    setHistory((curr) => {
      if (curr.past.length === 0) return curr;
      const previous = curr.past[curr.past.length - 1];
      return {
        past: curr.past.slice(0, -1),
        present: previous,
        future: [curr.present, ...curr.future],
      };
    });
  }, []);

  const handleRedo = useCallback(() => {
    setHistory((curr) => {
      if (curr.future.length === 0) return curr;
      const [next, ...rest] = curr.future;
      return {
        past: [...curr.past, curr.present],
        present: next,
        future: rest,
      };
    });
  }, []);

  const handleToggleInstallModel = useCallback((modelId: string) => {
    setModelCatalog((prev) =>
      prev.map((m) => (m.id === modelId ? { ...m, installed: !m.installed } : m))
    );
  }, []);

  return (
    <div id="studio-top" className="min-h-screen flex flex-col bg-[#0B0E14] text-slate-100">
      <TopNav
        activeTab={activeTab}
        onSelectTab={setActiveTab}
        onOpenExport={() => setIsExportOpen(true)}
      />

      <main className="flex-1">
        {activeTab === WorkspaceTab.Story && (
          <StoryWorkspace
            project={history.present}
            onUpdateProject={handleUpdateProject}
            onNavigateTab={setActiveTab}
          />
        )}

        {activeTab === WorkspaceTab.Editor && (
          <EditorWorkspace
            project={history.present}
            imageCache={imageCache}
            canUndo={history.past.length > 0}
            canRedo={history.future.length > 0}
            onUndo={handleUndo}
            onRedo={handleRedo}
            onUpdateProject={handleUpdateProject}
          />
        )}

        {activeTab === WorkspaceTab.Director && (
          <DirectorWorkspace
            project={history.present}
            imageCache={imageCache}
            onUpdateProject={handleUpdateProject}
            onOpenSoundstage={(sceneIndex) => setSoundstageSceneIdx(sceneIndex)}
          />
        )}

        {activeTab === WorkspaceTab.AiLab && (
          <GenerativeLabWorkspace
            project={history.present}
            onUpdateProject={handleUpdateProject}
            onNavigateTab={setActiveTab}
          />
        )}

        {activeTab === WorkspaceTab.Models && (
          <ModelsWorkspace
            project={history.present}
            hardwareTier={hardwareTier}
            onChangeHardwareTier={setHardwareTier}
            catalog={modelCatalog}
            onToggleInstallModel={handleToggleInstallModel}
          />
        )}

        {activeTab === WorkspaceTab.Automate && (
          <AutomateWorkspace
            project={history.present}
            onUpdateProject={handleUpdateProject}
          />
        )}
      </main>

      <footer className="border-t border-[#1E2636] px-6 py-4 text-xs text-slate-500 flex flex-col sm:flex-row items-center justify-between gap-2">
        <span>OpusCraft Studio · Shared Q-Map &amp; Flicks Non-Linear Video Engine</span>
        <span>C2PA 2.4 Content Credentials &amp; OpenTimelineIO Compatible</span>
      </footer>

      {soundstageSceneIdx === null && !isChatOpen && (
        <button
          type="button"
          onClick={() => setIsChatOpen(true)}
          aria-label="Open Studio Copilot Chat"
          className="fixed bottom-5 right-5 z-30 inline-flex items-center gap-2 px-4 py-2.5 text-xs font-semibold text-slate-950 bg-amber-400 rounded-xl shadow-lg hover:bg-amber-300 transition-colors whitespace-nowrap"
        >
          <MessageSquare className="w-4 h-4" aria-hidden="true" />
          Studio Chat
        </button>
      )}

      <StudioChatDrawer
        isOpen={isChatOpen}
        onClose={() => setIsChatOpen(false)}
        project={history.present}
        onUpdateProject={handleUpdateProject}
      />

      <Soundstage3DModal
        isOpen={soundstageSceneIdx !== null}
        initialSceneIndex={soundstageSceneIdx ?? 0}
        project={history.present}
        onUpdateProject={handleUpdateProject}
        onClose={() => setSoundstageSceneIdx(null)}
      />

      {isExportOpen && (
        <ExportModal
          project={history.present}
          imageCache={imageCache}
          onClose={() => setIsExportOpen(false)}
        />
      )}
    </div>
  );
}

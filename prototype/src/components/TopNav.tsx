import { WorkspaceTab } from '../engine/types';

interface TopNavProps {
  activeTab: WorkspaceTab;
  onSelectTab: (tab: WorkspaceTab) => void;
  onOpenExport: () => void;
}

const NAV_ITEMS: Array<{ id: WorkspaceTab; label: string }> = [
  { id: WorkspaceTab.Story, label: 'Story' },
  { id: WorkspaceTab.Editor, label: 'Editor' },
  { id: WorkspaceTab.Director, label: 'Director' },
  { id: WorkspaceTab.AiLab, label: 'AI Lab' },
  { id: WorkspaceTab.Models, label: 'Models' },
  { id: WorkspaceTab.Automate, label: 'Automate' },
];

export function TopNav({ activeTab, onSelectTab, onOpenExport }: TopNavProps) {
  return (
    <header className="sticky top-0 z-30 flex items-center justify-between gap-3 md:gap-8 px-4 md:px-6 py-3.5 bg-[#0B0E14]/95 backdrop-blur border-b border-[#1E2636]">
      <a
        href="#studio-top"
        onClick={(e) => {
          e.preventDefault();
          onSelectTab(WorkspaceTab.Editor);
        }}
        className="font-display text-base sm:text-lg font-semibold tracking-tight text-slate-100 whitespace-nowrap shrink-0 focus-visible:outline-2 focus-visible:outline-amber-500"
      >
        OpusCraft Studio
      </a>

      <nav
        aria-label="Studio Workspaces"
        className="hidden md:flex items-center gap-7 text-sm font-medium"
      >
        {NAV_ITEMS.map((item) => {
          const isActive = activeTab === item.id;
          return (
            <button
              key={item.id}
              type="button"
              onClick={() => onSelectTab(item.id)}
              aria-current={isActive ? 'page' : undefined}
              className={`py-1 transition-colors whitespace-nowrap shrink-0 border-b-2 focus-visible:outline-2 focus-visible:outline-amber-500 ${
                isActive
                  ? 'border-amber-400 text-slate-100'
                  : 'border-transparent text-slate-400 hover:text-slate-200'
              }`}
            >
              {item.label}
            </button>
          );
        })}
      </nav>

      <div className="flex items-center gap-2 shrink-0">
        <label htmlFor="mobile-workspace-select" className="sr-only">
          Select Workspace
        </label>
        <select
          id="mobile-workspace-select"
          value={activeTab}
          onChange={(e) => onSelectTab(e.target.value as WorkspaceTab)}
          className="md:hidden px-2.5 py-1.5 text-xs font-medium text-slate-200 bg-[#121721] border border-[#1E2636] rounded-lg"
        >
          {NAV_ITEMS.map((item) => (
            <option key={item.id} value={item.id}>
              {item.label}
            </option>
          ))}
        </select>

        <button
          type="button"
          onClick={onOpenExport}
          className="px-3.5 sm:px-4 py-2 text-xs font-semibold text-slate-950 bg-slate-100 rounded-lg hover:bg-white transition-colors whitespace-nowrap shrink-0 focus-visible:outline-2 focus-visible:outline-amber-400"
        >
          Export Video
        </button>
      </div>
    </header>
  );
}

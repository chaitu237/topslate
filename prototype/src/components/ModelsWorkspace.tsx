import { useMemo, useState } from 'react';
import { flicksToSeconds } from '../engine/flicks';
import {
  computeMemoryGovernorBudget,
  estimateFinOpsReceipt,
  HARDWARE_PROFILES,
} from '../engine/memoryGovernor';
import { computeVramStageWaterfall } from '../engine/studioOps';
import { getTotalDurationFlicks } from '../engine/timelineStore';
import { MODEL_RADAR_SPEC, scoreModelsWithRadar7D } from '../engine/treadleScheduler';
import { HardwareTier, ModelCatalogItem, ProjectState } from '../engine/types';
import { Check, Cpu, Download, HardDrive, Radar, Trash2 } from 'lucide-react';

interface ModelsWorkspaceProps {
  project: ProjectState;
  hardwareTier: HardwareTier;
  onChangeHardwareTier: (tier: HardwareTier) => void;
  catalog: ModelCatalogItem[];
  onToggleInstallModel: (modelId: string) => void;
}

type ModalityFilter = 'all' | ModelCatalogItem['modality'];

export function ModelsWorkspace({
  project,
  hardwareTier,
  onChangeHardwareTier,
  catalog,
  onToggleInstallModel,
}: ModelsWorkspaceProps) {
  const [modalityFilter, setModalityFilter] = useState<ModalityFilter>('all');
  const [executionFilter, setExecutionFilter] = useState<'all' | 'local_weights' | 'cloud_api'>(
    'all'
  );
  const [searchQuery, setSearchQuery] = useState<string>('');
  const [modelsView, setModelsView] = useState<'catalog' | 'radar7d'>('radar7d');
  const [radarProfileId, setRadarProfileId] = useState<string>('hybrid_prosumer_16gb');

  const radarRankings = useMemo(
    () => scoreModelsWithRadar7D(radarProfileId, hardwareTier),
    [radarProfileId, hardwareTier]
  );

  const profile = HARDWARE_PROFILES[hardwareTier];
  const budget = useMemo(
    () => computeMemoryGovernorBudget(hardwareTier, catalog),
    [hardwareTier, catalog]
  );

  const stageWaterfall = useMemo(
    () => computeVramStageWaterfall(hardwareTier),
    [hardwareTier]
  );

  const totalSec = flicksToSeconds(getTotalDurationFlicks(project));
  const finOps = useMemo(
    () => estimateFinOpsReceipt(project.clips.length, totalSec, hardwareTier),
    [project.clips.length, totalSec, hardwareTier]
  );

  const hostThreads =
    typeof navigator !== 'undefined' && navigator.hardwareConcurrency
      ? navigator.hardwareConcurrency
      : 8;

  const filteredModels = useMemo(() => {
    return catalog.filter((item) => {
      if (modalityFilter !== 'all' && item.modality !== modalityFilter) return false;
      if (executionFilter !== 'all' && item.execution !== executionFilter) return false;
      if (searchQuery.trim()) {
        const q = searchQuery.toLowerCase();
        return (
          item.name.toLowerCase().includes(q) ||
          item.summary.toLowerCase().includes(q) ||
          item.runtimeBackend.toLowerCase().includes(q)
        );
      }
      return true;
    });
  }, [catalog, modalityFilter, executionFilter, searchQuery]);

  const totalDiskInstalledGb = useMemo(
    () =>
      catalog
        .filter((m) => m.installed && m.execution === 'local_weights')
        .reduce((acc, m) => acc + m.diskSizeGb, 0),
    [catalog]
  );

  return (
    <div className="max-w-[1400px] mx-auto px-6 py-8 space-y-8">
      {/* Header & Hardware Tier Switcher */}
      <div className="flex flex-col lg:flex-row lg:items-end justify-between gap-6 pb-6 border-b border-[#1E2636]">
        <div className="space-y-2 max-w-2xl">
          <p className="text-xs font-medium text-slate-400">
            Hardware-Aware Offline Weights &amp; Multi-Provider Cloud Router
          </p>
          <h1 className="font-display text-2xl sm:text-3xl font-semibold text-slate-100 tracking-tight [text-wrap:balance]">
            Model Manager &amp; Memory Governor
          </h1>
          <div className="flex flex-wrap items-center gap-2 text-xs text-slate-400 font-mono tabular-nums">
            <span>Detected Host Threads: {hostThreads}</span>
            <span aria-hidden="true">·</span>
            <span>Installed Local Weights: {totalDiskInstalledGb.toFixed(1)} GB</span>
            <span aria-hidden="true">·</span>
            <span>Safetensors / GGUF Pickle-Free Policy</span>
          </div>
        </div>

        <div className="w-full lg:w-auto">
          <label
            htmlFor="hardware-tier-select"
            className="block text-xs font-medium text-slate-400 mb-1.5"
          >
            Simulate Target Machine Hardware Profile
          </label>
          <select
            id="hardware-tier-select"
            value={hardwareTier}
            onChange={(e) => onChangeHardwareTier(e.target.value as HardwareTier)}
            className="w-full lg:w-[360px] px-3.5 py-2 text-xs font-medium text-slate-100 bg-[#121721] border border-[#1E2636] rounded-lg focus:outline-none focus:border-amber-400"
          >
            {Object.values(HARDWARE_PROFILES).map((spec) => (
              <option key={spec.tier} value={spec.tier}>
                {spec.label}
              </option>
            ))}
          </select>
        </div>
      </div>

      {/* MemoryGovernor + FinOps Pre-Flight Summary */}
      <div className="grid grid-cols-1 lg:grid-cols-12 gap-6">
        <section
          aria-labelledby="memory-governor-heading"
          className="lg:col-span-8 bg-[#121721] border border-[#1E2636] rounded-xl p-6 space-y-4"
        >
          <div className="flex flex-wrap items-center justify-between gap-2">
            <h2
              id="memory-governor-heading"
              className="font-display text-lg font-semibold text-slate-100"
            >
              Sequential VRAM Lease Budget (85% Hardware Ceiling)
            </h2>
            <span className="text-xs font-mono tabular-nums text-slate-400">
              {profile.gpuBackend}
            </span>
          </div>

          <p className="text-xs text-slate-400 leading-relaxed">{profile.routingSummary}</p>

          <div className="grid grid-cols-2 sm:grid-cols-4 gap-4 pt-2 border-t border-[#1E2636] font-mono tabular-nums">
            <div>
              <p className="text-xs text-slate-400 font-sans">Governor Ceiling</p>
              <p className="text-lg font-semibold text-slate-100 mt-0.5">
                {budget.governorCeilingGb} GB
              </p>
              <p className="text-[11px] text-slate-400">of {budget.physicalVramGb} GB GPU</p>
            </div>

            <div>
              <p className="text-xs text-slate-400 font-sans">Sequential Peak</p>
              <p className="text-lg font-semibold text-emerald-400 mt-0.5">
                {budget.sequentialPeakVramGb} GB
              </p>
              <p className="text-[11px] text-slate-400">Time-sliced lease</p>
            </div>

            <div>
              <p className="text-xs text-slate-400 font-sans">Naive Co-Resident</p>
              <p className="text-lg font-semibold text-slate-300 mt-0.5">
                {budget.naiveSumVramGb} GB
              </p>
              <p className="text-[11px] text-amber-400">Saved {budget.savedVramGb} GB VRAM</p>
            </div>

            <div>
              <p className="text-xs text-slate-400 font-sans">Overflow Routing</p>
              <p className="text-sm font-semibold text-slate-100 mt-1">
                {budget.cloudFallbackTriggered ? 'Auto Cloud-Burst' : '100% Local Ready'}
              </p>
              <p className="text-[11px] text-slate-400">Zero OOM guarantee</p>
            </div>
          </div>

          <div className="pt-3 border-t border-[#1E2636] space-y-2">
            <p className="text-xs font-medium text-slate-300">
              Time-Sliced Stage Lease Waterfall (Unload-Before-Next-Stage)
            </p>
            <div className="grid grid-cols-1 sm:grid-cols-5 gap-2">
              {stageWaterfall.map((stage) => (
                <div
                  key={stage.stageOrder}
                  className="bg-[#0B0E14] border border-[#1E2636] rounded-lg p-2.5 space-y-1 font-mono tabular-nums"
                >
                  <p className="text-[11px] font-sans font-medium text-slate-200 truncate">
                    {stage.stageLabel}
                  </p>
                  <p className="text-[11px] text-slate-400 truncate">{stage.modelName}</p>
                  <div className="flex items-center justify-between text-[11px] pt-0.5">
                    <span className="text-slate-300">{stage.leaseVramGb} GB</span>
                    <span
                      className={stage.fitsCeiling ? 'text-emerald-400' : 'text-amber-400'}
                    >
                      {stage.fitsCeiling ? 'Local' : 'Cloud'}
                    </span>
                  </div>
                </div>
              ))}
            </div>
          </div>
        </section>

        <section
          aria-labelledby="finops-receipt-heading"
          className="lg:col-span-4 bg-[#121721] border border-[#1E2636] rounded-xl p-6 flex flex-col justify-between space-y-4"
        >
          <div className="space-y-1">
            <h2
              id="finops-receipt-heading"
              className="font-display text-lg font-semibold text-slate-100"
            >
              Pre-Flight Compute Receipt
            </h2>
            <p className="text-xs text-slate-400">
              Estimated cost for active {project.clips.length}-scene timeline ({totalSec.toFixed(1)}s)
            </p>
          </div>

          <div className="space-y-2.5 pt-3 border-t border-[#1E2636] text-xs font-mono tabular-nums">
            <div className="flex items-center justify-between">
              <span className="text-slate-400 font-sans">Execution Mode</span>
              <span className="text-slate-200">{finOps.routingMode}</span>
            </div>
            <div className="flex items-center justify-between">
              <span className="text-slate-400 font-sans">Estimated Cloud Spend</span>
              <span className="text-amber-300 font-semibold">
                ${finOps.estimatedCloudUsd.toFixed(2)} USD
              </span>
            </div>
            <div className="flex items-center justify-between">
              <span className="text-slate-400 font-sans">Local GPU Compute Time</span>
              <span className="text-slate-200">~{finOps.estimatedLocalSeconds}s</span>
            </div>
          </div>
        </section>
      </div>

      {/* View Switcher: 7D Auto-Discovery Radar vs Downloadable Catalog */}
      <div className="flex flex-wrap items-center justify-between gap-4 pt-2">
        <div
          role="tablist"
          aria-label="Model Manager Views"
          className="flex items-center p-1 bg-[#121721] border border-[#1E2636] rounded-lg"
        >
          <button
            type="button"
            role="tab"
            aria-selected={modelsView === 'radar7d'}
            onClick={() => setModelsView('radar7d')}
            className={`inline-flex items-center gap-1.5 px-3.5 py-1.5 text-xs font-medium rounded-md transition-colors whitespace-nowrap shrink-0 ${
              modelsView === 'radar7d'
                ? 'bg-slate-800 text-slate-100'
                : 'text-slate-400 hover:text-slate-200'
            }`}
          >
            <Radar className="w-3.5 h-3.5" aria-hidden="true" />
            7D Auto-Discovery Radar (model-radar.json)
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={modelsView === 'catalog'}
            onClick={() => setModelsView('catalog')}
            className={`px-3.5 py-1.5 text-xs font-medium rounded-md transition-colors whitespace-nowrap shrink-0 ${
              modelsView === 'catalog'
                ? 'bg-slate-800 text-slate-100'
                : 'text-slate-400 hover:text-slate-200'
            }`}
          >
            Weights Catalog ({catalog.length})
          </button>
        </div>

        {modelsView === 'radar7d' && (
          <div className="flex items-center gap-2.5">
            <label htmlFor="radar-profile-select" className="text-xs text-slate-400">
              7D Scoring Profile:
            </label>
            <select
              id="radar-profile-select"
              value={radarProfileId}
              onChange={(e) => setRadarProfileId(e.target.value)}
              className="px-3 py-1.5 text-xs font-medium text-slate-100 bg-[#121721] border border-[#1E2636] rounded-lg focus:outline-none focus:border-amber-400"
            >
              {Object.entries(MODEL_RADAR_SPEC.weightProfiles).map(([id, prof]) => (
                <option key={id} value={id}>
                  {prof.label}
                </option>
              ))}
            </select>
          </div>
        )}
      </div>

      {modelsView === 'radar7d' ? (
        <section
          aria-labelledby="radar-7d-heading"
          className="bg-[#121721] border border-[#1E2636] rounded-xl p-6 space-y-4"
        >
          <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-2 pb-3 border-b border-[#1E2636]">
            <div>
              <h2
                id="radar-7d-heading"
                className="font-display text-lg font-semibold text-slate-100"
              >
                Dynamic 7-Dimensional Model Auto-Discovery Matrix
              </h2>
              <p className="text-xs text-slate-400">
                {(
                  MODEL_RADAR_SPEC.weightProfiles as Record<
                    string,
                    { description: string }
                  >
                )[radarProfileId]?.description ?? ''}
              </p>
            </div>
            <span className="text-xs font-mono tabular-nums text-slate-400 whitespace-nowrap">
              {MODEL_RADAR_SPEC.discoverySources.length} Verified Feeds · Schema v
              {MODEL_RADAR_SPEC.schemaVersion}
            </span>
          </div>

          <div className="overflow-x-auto">
            <table className="w-full text-left border-collapse">
              <thead>
                <tr className="border-b border-[#1E2636] text-[11px] font-medium text-slate-400">
                  <th className="py-2.5 pr-4">Model &amp; Format</th>
                  <th className="py-2.5 px-2 text-right">Composite</th>
                  <th className="py-2.5 px-2 text-right">Fidelity</th>
                  <th className="py-2.5 px-2 text-right">Temporal</th>
                  <th className="py-2.5 px-2 text-right">VRAM Fit</th>
                  <th className="py-2.5 px-2 text-right">Speed</th>
                  <th className="py-2.5 px-2 text-right">License</th>
                  <th className="py-2.5 px-2 text-right">Cost</th>
                  <th className="py-2.5 px-2 text-right">Maturity</th>
                  <th className="py-2.5 pl-4 text-right">Routing Status</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-[#1E2636] text-xs font-mono tabular-nums">
                {radarRankings.map((item, idx) => (
                  <tr key={item.id} className="hover:bg-slate-800/30 transition-colors">
                    <td className="py-3 pr-4 font-sans">
                      <p className="font-medium text-slate-100">
                        0{idx + 1}. {item.name}
                      </p>
                      <p className="text-[11px] text-slate-400 font-mono">
                        {item.modality} · {item.format} · {item.license}
                      </p>
                    </td>
                    <td className="py-3 px-2 text-right font-semibold text-amber-300">
                      {item.compositeScore.toFixed(1)}
                    </td>
                    <td className="py-3 px-2 text-right text-slate-300">
                      {item.scores7d.qualityFidelity}
                    </td>
                    <td className="py-3 px-2 text-right text-slate-300">
                      {item.scores7d.temporalPromptAdherence}
                    </td>
                    <td
                      className={`py-3 px-2 text-right ${
                        item.fitsCurrentTier ? 'text-emerald-400' : 'text-amber-400'
                      }`}
                    >
                      {item.hardwareFitScore}
                    </td>
                    <td className="py-3 px-2 text-right text-slate-300">
                      {item.scores7d.latencyThroughput}
                    </td>
                    <td className="py-3 px-2 text-right text-slate-300">
                      {item.scores7d.licenseCommercialSafety}
                    </td>
                    <td className="py-3 px-2 text-right text-slate-300">
                      {item.scores7d.costEfficiency}
                    </td>
                    <td className="py-3 px-2 text-right text-slate-300">
                      {item.scores7d.ecosystemMaturity}
                    </td>
                    <td className="py-3 pl-4 text-right whitespace-nowrap">
                      <span
                        className={
                          item.autoPromoted ? 'text-emerald-400' : 'text-slate-400'
                        }
                      >
                        {item.autoPromoted
                          ? 'Auto-Promoted'
                          : item.fitsCurrentTier
                            ? 'Standby'
                            : 'Cloud Burst'}
                      </span>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </section>
      ) : (
        /* Filter Bar + Model Matrix */
        <section aria-labelledby="model-catalog-heading" className="space-y-4">
          <div className="flex flex-col md:flex-row md:items-center justify-between gap-4">
            <h2
              id="model-catalog-heading"
              className="font-display text-xl font-semibold text-slate-100"
            >
              Downloadable Open-Source Models &amp; Cloud Gateways
            </h2>

          <div className="flex flex-wrap items-center gap-3">
            <div
              role="group"
              aria-label="Filter by execution target"
              className="flex items-center p-0.5 bg-[#121721] border border-[#1E2636] rounded-lg"
            >
              {(
                [
                  ['all', 'All'],
                  ['local_weights', 'Offline Local'],
                  ['cloud_api', 'Cloud APIs'],
                ] as const
              ).map(([val, label]) => (
                <button
                  key={val}
                  type="button"
                  onClick={() => setExecutionFilter(val)}
                  className={`px-3 py-1.5 text-xs font-medium rounded-md transition-colors whitespace-nowrap shrink-0 ${
                    executionFilter === val
                      ? 'bg-slate-800 text-slate-100'
                      : 'text-slate-400 hover:text-slate-200'
                  }`}
                >
                  {label}
                </button>
              ))}
            </div>

            <label htmlFor="modality-filter-select" className="sr-only">
              Filter by modality
            </label>
            <select
              id="modality-filter-select"
              value={modalityFilter}
              onChange={(e) => setModalityFilter(e.target.value as ModalityFilter)}
              className="px-3 py-1.5 text-xs text-slate-200 bg-[#121721] border border-[#1E2636] rounded-lg"
            >
              <option value="all">All Modalities</option>
              <option value="video">Video Motion (I2V / T2V)</option>
              <option value="image">Image &amp; Typography</option>
              <option value="stt">Speech-to-Text (STT)</option>
              <option value="tts">Voice Synthesis (TTS)</option>
              <option value="music_sfx">Music &amp; Foley</option>
              <option value="vfx_3d">Upscaling &amp; 3D VFX</option>
            </select>

            <label htmlFor="model-search-input" className="sr-only">
              Search models
            </label>
            <input
              id="model-search-input"
              type="search"
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              placeholder="Filter models..."
              className="px-3 py-1.5 text-xs text-slate-100 bg-[#121721] border border-[#1E2636] rounded-lg focus:outline-none focus:border-amber-400"
            />
          </div>
        </div>

        {filteredModels.length === 0 ? (
          <div className="bg-[#121721] border border-[#1E2636] rounded-xl p-10 text-center space-y-3">
            <p className="text-sm text-slate-300">No models match the active filter criteria.</p>
            <button
              type="button"
              onClick={() => {
                setModalityFilter('all');
                setExecutionFilter('all');
                setSearchQuery('');
              }}
              className="px-4 py-2 text-xs font-medium text-slate-950 bg-amber-400 rounded-lg hover:bg-amber-300"
            >
              Reset Model Filters
            </button>
          </div>
        ) : (
          <div className="bg-[#121721] border border-[#1E2636] rounded-xl divide-y divide-[#1E2636]">
            {filteredModels.map((model) => {
              const fitsCurrentTier =
                model.execution === 'cloud_api' ||
                model.minVramGb + budget.compositorRingBufferGb <= budget.governorCeilingGb;

              return (
                <div
                  key={model.id}
                  className="p-5 flex flex-col md:flex-row md:items-center justify-between gap-4"
                >
                  <div className="space-y-1.5 min-w-0">
                    <div className="flex flex-wrap items-center gap-2">
                      <h3 className="font-display text-base font-semibold text-slate-100">
                        {model.name}
                      </h3>
                      <span className="text-xs text-slate-400 font-mono tabular-nums">
                        · {model.license} · {model.runtimeBackend}
                      </span>
                    </div>
                    <p className="text-xs text-slate-400">{model.summary}</p>
                    <div className="flex flex-wrap items-center gap-2 text-xs font-mono tabular-nums text-slate-400">
                      {model.execution === 'local_weights' ? (
                        <>
                          <span className="inline-flex items-center gap-1">
                            <Cpu className="w-3.5 h-3.5" aria-hidden="true" />
                            Min {model.minVramGb} GB VRAM
                          </span>
                          <span aria-hidden="true">·</span>
                          <span className="inline-flex items-center gap-1">
                            <HardDrive className="w-3.5 h-3.5" aria-hidden="true" />
                            {model.diskSizeGb} GB Disk
                          </span>
                          <span aria-hidden="true">·</span>
                          <span
                            className={fitsCurrentTier ? 'text-emerald-400' : 'text-amber-400'}
                          >
                            {fitsCurrentTier
                              ? 'Compatible with active tier'
                              : 'Exceeds active tier VRAM (Routes to Cloud)'}
                          </span>
                        </>
                      ) : (
                        <span className="text-emerald-400">
                          Zero local VRAM · Managed server-side proxy
                        </span>
                      )}
                    </div>
                  </div>

                  <div className="shrink-0">
                    {model.execution === 'cloud_api' ? (
                      <span className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-medium text-emerald-300">
                        <Check className="w-3.5 h-3.5" aria-hidden="true" />
                        Connected
                      </span>
                    ) : (
                      <button
                        type="button"
                        onClick={() => onToggleInstallModel(model.id)}
                        aria-label={
                          model.installed ? `Unload ${model.name}` : `Download ${model.name}`
                        }
                        className={`inline-flex items-center gap-1.5 px-3.5 py-2 text-xs font-medium rounded-lg border transition-colors whitespace-nowrap ${
                          model.installed
                            ? 'bg-[#0B0E14] border-[#1E2636] text-slate-300 hover:border-red-800 hover:text-red-300'
                            : 'bg-amber-400 border-amber-400 text-slate-950 font-semibold hover:bg-amber-300'
                        }`}
                      >
                        {model.installed ? (
                          <>
                            <Trash2 className="w-3.5 h-3.5" aria-hidden="true" />
                            Remove Weights
                          </>
                        ) : (
                          <>
                            <Download className="w-3.5 h-3.5" aria-hidden="true" />
                            Download ({model.diskSizeGb} GB)
                          </>
                        )}
                      </button>
                    )}
                  </div>
                </div>
              );
            })}
          </div>
        )}
      </section>
      )}
    </div>
  );
}

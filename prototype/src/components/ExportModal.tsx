import { useState } from 'react';
import { flicksToSeconds } from '../engine/flicks';
import {
  evaluatePublishingCompliance,
  exportOpenTimelineIO,
  getTotalDurationFlicks,
} from '../engine/timelineStore';
import {
  exportBeatsJsonContract,
  exportCmx3600Edl,
  exportPremiereFcpxml,
  exportRemotionCompositionTsx,
} from '../engine/motionSkillsAndCraft';
import {
  exportAudioDescriptionTrackVtt,
  exportCompanionStudyGuideMd,
  exportSrtCaptions,
  exportWebVttCaptions,
} from '../engine/studioOps';
import { ProjectState } from '../engine/types';
import { exportTimelineToWebm } from '../utils/audioEngine';
import { Captions, Code2, Download, FileText, Film, Loader2, X } from 'lucide-react';

interface ExportModalProps {
  project: ProjectState;
  imageCache: Map<string, HTMLImageElement>;
  onClose: () => void;
}

function triggerDownload(blob: Blob, filename: string): void {
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = filename;
  document.body.appendChild(a);
  a.click();
  document.body.removeChild(a);
  URL.revokeObjectURL(url);
}

export function ExportModal({ project, imageCache, onClose }: ExportModalProps) {
  const [isRenderingWebm, setIsRenderingWebm] = useState(false);
  const [renderProgress, setRenderProgress] = useState(0);
  const [exportMessage, setExportMessage] = useState<string | null>(null);

  const totalSec = flicksToSeconds(getTotalDurationFlicks(project));
  const compliance = evaluatePublishingCompliance(project);

  const handleDownloadWebm = async () => {
    setIsRenderingWebm(true);
    setRenderProgress(0);
    setExportMessage(null);

    try {
      const blob = await exportTimelineToWebm(project, imageCache, setRenderProgress);
      triggerDownload(
        blob,
        `${project.projectId}_${project.aspectRatio.replace(':', 'x')}.webm`
      );
      setExportMessage('Rendered and downloaded WebM video master.');
    } catch (err) {
      setExportMessage(
        err instanceof Error ? err.message : 'Browser video export encountered an error.'
      );
    } finally {
      setIsRenderingWebm(false);
    }
  };

  const handleDownloadOtio = () => {
    const otio = exportOpenTimelineIO(project);
    const blob = new Blob([JSON.stringify(otio, null, 2)], {
      type: 'application/json',
    });
    triggerDownload(blob, `${project.projectId}.otio.json`);
    setExportMessage(
      'Downloaded OpenTimelineIO (.otio) file for DaVinci Resolve, FilmCraft & Premiere Pro.'
    );
  };

  const handleDownloadFcpxml = () => {
    const xml = exportPremiereFcpxml(project);
    triggerDownload(
      new Blob([xml], { type: 'application/xml;charset=utf-8' }),
      `${project.projectId}_r${project.videoRevision}.fcpxml`
    );
    setExportMessage('Downloaded Final Cut Pro / Premiere Pro FCPXML v1.10 (.fcpxml).');
  };

  const handleDownloadEdl = () => {
    const edl = exportCmx3600Edl(project);
    triggerDownload(
      new Blob([edl], { type: 'text/plain;charset=utf-8' }),
      `${project.projectId}_r${project.videoRevision}.edl`
    );
    setExportMessage('Downloaded CMX 3600 Edit Decision List (.edl) for Premiere, Avid & Resolve.');
  };

  const handleDownloadRemotionTsx = () => {
    const tsx = exportRemotionCompositionTsx(project);
    triggerDownload(
      new Blob([tsx], { type: 'text/plain;charset=utf-8' }),
      `OpusCraftComposition_${project.projectId}.tsx`
    );
    setExportMessage('Downloaded runnable Remotion React/TSX Composition (.tsx).');
  };

  const handleDownloadBeatsJson = () => {
    const beats = exportBeatsJsonContract(project);
    triggerDownload(
      new Blob([JSON.stringify(beats, null, 2)], { type: 'application/json' }),
      `${project.projectId}.beats.json`
    );
    setExportMessage('Downloaded Claude Code / Remotion micro-pacing beats.json contract.');
  };

  const handleDownloadProjectJson = () => {
    const blob = new Blob([JSON.stringify(project, null, 2)], {
      type: 'application/json',
    });
    triggerDownload(blob, `${project.projectId}_r${project.videoRevision}.opusproj.json`);
    setExportMessage('Downloaded shared Q-Map Timeline JSON state.');
  };

  const handleDownloadWebVtt = () => {
    const vtt = exportWebVttCaptions(project);
    triggerDownload(
      new Blob([vtt], { type: 'text/vtt;charset=utf-8' }),
      `${project.projectId}.vtt`
    );
    setExportMessage('Downloaded W3C WebVTT (.vtt) closed captions.');
  };

  const handleDownloadAudioDescriptions = () => {
    const adVtt = exportAudioDescriptionTrackVtt(project);
    const srt = exportSrtCaptions(project);
    triggerDownload(
      new Blob([adVtt], { type: 'text/vtt;charset=utf-8' }),
      `${project.projectId}.descriptions.vtt`
    );
    setExportMessage(
      `Downloaded WCAG 1.2.5 Audio Descriptions (.vtt, ${srt.split('\n\n').length} cues).`
    );
  };

  const handleDownloadCompanionGuide = () => {
    const md = exportCompanionStudyGuideMd(project);
    triggerDownload(
      new Blob([md], { type: 'text/markdown;charset=utf-8' }),
      `${project.projectId}_companion_brief.md`
    );
    setExportMessage('Downloaded Companion Brief & Verified CREDITS Citations (.md).');
  };

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-labelledby="export-modal-title"
      className="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/75 backdrop-blur-xs"
    >
      <div className="w-full max-w-xl bg-[#121721] border border-[#1E2636] rounded-xl p-6 space-y-5 max-h-[90vh] overflow-y-auto">
        <div className="flex items-center justify-between gap-4 pb-3 border-b border-[#1E2636]">
          <div>
            <h2
              id="export-modal-title"
              className="font-display text-lg font-semibold text-slate-100"
            >
              Export Master &amp; Interchange Package
            </h2>
            <p className="text-xs text-slate-400 font-mono tabular-nums mt-0.5">
              {project.aspectRatio} · {project.fps} fps · {totalSec.toFixed(2)}s · Revision r
              {project.videoRevision}
            </p>
          </div>

          <button
            type="button"
            onClick={onClose}
            aria-label="Close export modal"
            className="p-1.5 text-slate-400 hover:text-slate-100 rounded-lg"
          >
            <X className="w-4 h-4" aria-hidden="true" />
          </button>
        </div>

        <div className="space-y-2.5 text-xs text-slate-300">
          <div className="flex items-center justify-between py-1.5 border-b border-[#1E2636]">
            <span className="text-slate-400">Encoder Pixel Geometry</span>
            <span className="font-mono tabular-nums">
              {project.aspectRatio === '9:16' ? '540×960 (Even YUV)' : '960×540 (Even YUV)'}
            </span>
          </div>
          <div className="flex items-center justify-between py-1.5 border-b border-[#1E2636]">
            <span className="text-slate-400">C2PA 2.4 &amp; SGI Provenance</span>
            <span className="font-mono tabular-nums">
              {compliance.requiresSyntheticDisclosure
                ? 'Synthetic Disclosure Flagged'
                : 'Exempt Camera/Cleanup'}
            </span>
          </div>
          <div className="flex items-center justify-between py-1.5 border-b border-[#1E2636]">
            <span className="text-slate-400">Target Loudness Standard</span>
            <span className="font-mono tabular-nums">{project.audioMix.targetLufs} LUFS</span>
          </div>
        </div>

        <div className="space-y-3">
          <button
            type="button"
            disabled={isRenderingWebm}
            onClick={handleDownloadWebm}
            className="w-full inline-flex items-center justify-center gap-2 px-4 py-2.5 text-xs font-semibold text-slate-950 bg-amber-400 rounded-lg hover:bg-amber-300 disabled:opacity-60 transition-colors whitespace-nowrap"
          >
            {isRenderingWebm ? (
              <>
                <Loader2 className="w-4 h-4 animate-spin" aria-hidden="true" />
                Rendering Stateless Frames ({renderProgress}%)...
              </>
            ) : (
              <>
                <Film className="w-4 h-4" aria-hidden="true" />
                Render &amp; Download Video (.webm)
              </>
            )}
          </button>

          <div className="space-y-2">
            <p className="text-[11px] font-medium text-slate-400">
              Premiere Pro, Resolve, FilmCraft &amp; Remotion Interchange
            </p>
            <div className="grid grid-cols-1 sm:grid-cols-2 gap-2">
              <button
                type="button"
                onClick={handleDownloadFcpxml}
                className="inline-flex items-center justify-center gap-1.5 px-3 py-2 text-xs font-medium text-slate-200 bg-[#0B0E14] border border-[#1E2636] rounded-lg hover:border-slate-600 transition-colors whitespace-nowrap"
              >
                <Download className="w-3.5 h-3.5" aria-hidden="true" />
                Premiere / FCP (.fcpxml)
              </button>

              <button
                type="button"
                onClick={handleDownloadEdl}
                className="inline-flex items-center justify-center gap-1.5 px-3 py-2 text-xs font-medium text-slate-200 bg-[#0B0E14] border border-[#1E2636] rounded-lg hover:border-slate-600 transition-colors whitespace-nowrap"
              >
                <Download className="w-3.5 h-3.5" aria-hidden="true" />
                CMX 3600 List (.edl)
              </button>

              <button
                type="button"
                onClick={handleDownloadOtio}
                className="inline-flex items-center justify-center gap-1.5 px-3 py-2 text-xs font-medium text-slate-200 bg-[#0B0E14] border border-[#1E2636] rounded-lg hover:border-slate-600 transition-colors whitespace-nowrap"
              >
                <Download className="w-3.5 h-3.5" aria-hidden="true" />
                FilmCraft / Resolve (.otio)
              </button>

              <button
                type="button"
                onClick={handleDownloadProjectJson}
                className="inline-flex items-center justify-center gap-1.5 px-3 py-2 text-xs font-medium text-slate-200 bg-[#0B0E14] border border-[#1E2636] rounded-lg hover:border-slate-600 transition-colors whitespace-nowrap"
              >
                <Download className="w-3.5 h-3.5" aria-hidden="true" />
                Q-Map State (.json)
              </button>

              <button
                type="button"
                onClick={handleDownloadRemotionTsx}
                className="inline-flex items-center justify-center gap-1.5 px-3 py-2 text-xs font-medium text-slate-200 bg-[#0B0E14] border border-[#1E2636] rounded-lg hover:border-slate-600 transition-colors whitespace-nowrap"
              >
                <Code2 className="w-3.5 h-3.5" aria-hidden="true" />
                Remotion Component (.tsx)
              </button>

              <button
                type="button"
                onClick={handleDownloadBeatsJson}
                className="inline-flex items-center justify-center gap-1.5 px-3 py-2 text-xs font-medium text-slate-200 bg-[#0B0E14] border border-[#1E2636] rounded-lg hover:border-slate-600 transition-colors whitespace-nowrap"
              >
                <Code2 className="w-3.5 h-3.5" aria-hidden="true" />
                Claude Pacing (beats.json)
              </button>
            </div>
          </div>

          <div className="pt-2 border-t border-[#1E2636] space-y-2">
            <p className="text-[11px] font-medium text-slate-400">
              Accessibility Captions (WCAG 1.2) &amp; Companion Study Packet
            </p>
            <div className="grid grid-cols-1 sm:grid-cols-3 gap-2">
              <button
                type="button"
                onClick={handleDownloadWebVtt}
                className="inline-flex items-center justify-center gap-1.5 px-2.5 py-2 text-xs font-medium text-slate-200 bg-[#0B0E14] border border-[#1E2636] rounded-lg hover:border-slate-600 transition-colors whitespace-nowrap"
              >
                <Captions className="w-3.5 h-3.5" aria-hidden="true" />
                Captions (.vtt)
              </button>
              <button
                type="button"
                onClick={handleDownloadAudioDescriptions}
                className="inline-flex items-center justify-center gap-1.5 px-2.5 py-2 text-xs font-medium text-slate-200 bg-[#0B0E14] border border-[#1E2636] rounded-lg hover:border-slate-600 transition-colors whitespace-nowrap"
              >
                <Captions className="w-3.5 h-3.5" aria-hidden="true" />
                Audio Desc (.vtt)
              </button>
              <button
                type="button"
                onClick={handleDownloadCompanionGuide}
                className="inline-flex items-center justify-center gap-1.5 px-2.5 py-2 text-xs font-medium text-slate-200 bg-[#0B0E14] border border-[#1E2636] rounded-lg hover:border-slate-600 transition-colors whitespace-nowrap"
              >
                <FileText className="w-3.5 h-3.5" aria-hidden="true" />
                Companion (.md)
              </button>
            </div>
          </div>
        </div>

        {exportMessage && (
          <p role="status" className="text-xs text-emerald-400">
            {exportMessage}
          </p>
        )}
      </div>
    </div>
  );
}

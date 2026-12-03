import React, { useState } from 'react';
import { OriginProvenance, ProjectState, WorkspaceTab } from '../engine/types';
import {
  Check,
  Film,
  ImagePlus,
  Loader2,
  Music,
  Sparkles,
  Upload,
  Wand2,
} from 'lucide-react';

interface GenerativeLabWorkspaceProps {
  project: ProjectState;
  onUpdateProject: (updater: (prev: ProjectState) => ProjectState) => void;
  onNavigateTab: (tab: WorkspaceTab) => void;
}

async function readFileAsDataUrl(file: File): Promise<{ base64: string; mimeType: string; previewUrl: string }> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => {
      const dataUrl = String(reader.result || '');
      const comma = dataUrl.indexOf(',');
      resolve({
        base64: comma >= 0 ? dataUrl.slice(comma + 1) : dataUrl,
        mimeType: file.type || 'image/png',
        previewUrl: dataUrl,
      });
    };
    reader.onerror = () => reject(new Error('Could not read uploaded image file.'));
    reader.readAsDataURL(file);
  });
}

export function GenerativeLabWorkspace({
  project,
  onUpdateProject,
  onNavigateTab,
}: GenerativeLabWorkspaceProps) {
  const [targetSceneIdx, setTargetSceneIdx] = useState<number>(0);
  const safeIdx = Math.max(0, Math.min(project.clips.length - 1, targetSceneIdx));
  const activeClip = project.clips[safeIdx];

  // -------------------------------------------------------------------------
  // Bay 01: Image Create & Edit (`gemini-nano-banana-2.1`)
  // -------------------------------------------------------------------------
  const [imgMode, setImgMode] = useState<'create' | 'edit_scene' | 'edit_upload'>('create');
  const [imgPrompt, setImgPrompt] = useState<string>(
    activeClip?.visualPrompt ||
      'Macro cross-section of a solid-state ceramic battery separator under warm tungsten rim lighting, crisp editorial documentary photography'
  );
  const [imgAspectRatio, setImgAspectRatio] = useState<'16:9' | '9:16' | '1:1'>('16:9');
  const [imgSize, setImgSize] = useState<'1K' | '2K' | '4K'>('1K');
  const [uploadedEditImg, setUploadedEditImg] = useState<{
    base64: string;
    mimeType: string;
    previewUrl: string;
    name: string;
  } | null>(null);
  const [isGeneratingImg, setIsGeneratingImg] = useState<boolean>(false);
  const [generatedImgUrl, setGeneratedImgUrl] = useState<string | null>(null);
  const [imgStatus, setImgStatus] = useState<string | null>(null);
  const [imgError, setImgError] = useState<string | null>(null);

  const handleUploadEditSource = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    setImgError(null);
    try {
      const parsed = await readFileAsDataUrl(file);
      setUploadedEditImg({ ...parsed, name: file.name });
      setImgMode('edit_upload');
    } catch (err) {
      setImgError(err instanceof Error ? err.message : 'Failed to load image.');
    } finally {
      e.target.value = '';
    }
  };

  const handleRunImageStudio = async (e: React.FormEvent) => {
    e.preventDefault();
    setImgError(null);
    setImgStatus(null);

    if (!imgPrompt.trim()) {
      setImgError('Enter a text prompt to create or edit an image.');
      return;
    }
    if (imgMode === 'edit_upload' && !uploadedEditImg) {
      setImgError('Upload a reference photo first, or switch to Create / Edit Scene Keyframe.');
      return;
    }

    setIsGeneratingImg(true);
    try {
      const payload: Record<string, unknown> = {
        prompt: imgPrompt.trim(),
        aspectRatio: imgAspectRatio,
        imageSize: imgSize,
      };

      if (imgMode === 'edit_upload' && uploadedEditImg) {
        payload.base64Image = uploadedEditImg.base64;
        payload.mimeType = uploadedEditImg.mimeType;
      } else if (imgMode === 'edit_scene' && activeClip?.imageUrl) {
        if (activeClip.imageUrl.startsWith('data:')) {
          payload.base64Image = activeClip.imageUrl;
        } else {
          payload.localAssetPath = activeClip.imageUrl;
        }
      }

      const resp = await fetch('/api/media/image', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(payload),
      });
      const data = await resp.json();
      if (!resp.ok) {
        throw new Error(data.error || 'Image generation failed.');
      }

      setGeneratedImgUrl(String(data.imageDataUrl));
      setImgStatus(
        `${data.mode === 'edit' ? 'Edited' : 'Created'} ${data.imageSize} (${data.aspectRatio}) frame with gemini-nano-banana-2.1.`
      );
    } catch (err) {
      setImgError(err instanceof Error ? err.message : 'Image studio request failed.');
    } finally {
      setIsGeneratingImg(false);
    }
  };

  const handleApplyGeneratedImageToScene = () => {
    if (!generatedImgUrl || !activeClip) return;
    onUpdateProject((prev) => ({
      ...prev,
      videoRevision: prev.videoRevision + 1,
      clips: prev.clips.map((c) =>
        c.id === activeClip.id
          ? {
              ...c,
              imageUrl: generatedImgUrl,
              provenance: OriginProvenance.AiGeneratedSynthetic,
            }
          : c
      ),
    }));
    setImgStatus(`Applied generated keyframe to "${activeClip.title}" (r${project.videoRevision + 1}).`);
  };

  // -------------------------------------------------------------------------
  // Bay 02: Omni Video & Photo Animator (`gemini-omni-1.2-flash` Interactions API)
  // -------------------------------------------------------------------------
  const [videoMode, setVideoMode] = useState<'text_to_video' | 'animate_upload' | 'animate_scene'>(
    'text_to_video'
  );
  const [videoPrompt, setVideoPrompt] = useState<string>(
    'Slow 35mm cinema dolly push-in across a gleaming solid-state battery assembly line as robotic arms align ceramic wafers, subtle volumetric rim light.'
  );
  const [videoAspectRatio, setVideoAspectRatio] = useState<'16:9' | '9:16'>('16:9');
  const [videoDuration, setVideoDuration] = useState<'5s' | '8s' | '10s'>('5s');
  const [uploadedAnimPhoto, setUploadedAnimPhoto] = useState<{
    base64: string;
    mimeType: string;
    previewUrl: string;
    name: string;
  } | null>(null);
  const [isGeneratingVideo, setIsGeneratingVideo] = useState<boolean>(false);
  const [generatedVideoUrl, setGeneratedVideoUrl] = useState<string | null>(null);
  const [lastInteractionId, setLastInteractionId] = useState<string | null>(null);
  const [followUpEditPrompt, setFollowUpEditPrompt] = useState<string>('');
  const [videoStatus, setVideoStatus] = useState<string | null>(null);
  const [videoError, setVideoError] = useState<string | null>(null);

  const handleUploadAnimatePhoto = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    setVideoError(null);
    try {
      const parsed = await readFileAsDataUrl(file);
      setUploadedAnimPhoto({ ...parsed, name: file.name });
      setVideoMode('animate_upload');
    } catch (err) {
      setVideoError(err instanceof Error ? err.message : 'Failed to read photo.');
    } finally {
      e.target.value = '';
    }
  };

  const runOmniVideoCall = async (opts: { isFollowUp?: boolean }) => {
    setVideoError(null);
    setVideoStatus(null);

    const activePrompt = opts.isFollowUp ? followUpEditPrompt.trim() : videoPrompt.trim();
    if (!activePrompt) {
      setVideoError('Enter a motion or video prompt before generating.');
      return;
    }
    if (!opts.isFollowUp && videoMode === 'animate_upload' && !uploadedAnimPhoto) {
      setVideoError('Upload a photo to animate first, or select Text-to-Video / Scene Keyframe.');
      return;
    }

    setIsGeneratingVideo(true);
    try {
      const payload: Record<string, unknown> = {
        prompt: activePrompt,
        aspectRatio: videoAspectRatio,
        duration: videoDuration,
      };

      if (opts.isFollowUp && lastInteractionId) {
        payload.previousInteractionId = lastInteractionId;
      } else if (videoMode === 'animate_upload' && uploadedAnimPhoto) {
        payload.base64Image = uploadedAnimPhoto.base64;
        payload.mimeType = uploadedAnimPhoto.mimeType;
      } else if (videoMode === 'animate_scene' && activeClip?.imageUrl) {
        if (activeClip.imageUrl.startsWith('data:')) {
          payload.base64Image = activeClip.imageUrl;
        } else {
          payload.localAssetPath = activeClip.imageUrl;
        }
      }

      const resp = await fetch('/api/media/video', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(payload),
      });
      const data = await resp.json();
      if (!resp.ok) {
        throw new Error(data.error || 'Video generation failed.');
      }

      setGeneratedVideoUrl(String(data.videoUrl));
      if (data.interactionId) {
        setLastInteractionId(String(data.interactionId));
      }
      if (opts.isFollowUp) {
        setFollowUpEditPrompt('');
      }
      setVideoStatus(
        `Rendered ${data.duration} (${data.aspectRatio}) clip via gemini-omni-1.2-flash Interactions API.`
      );
    } catch (err) {
      setVideoError(err instanceof Error ? err.message : 'Omni video request failed.');
    } finally {
      setIsGeneratingVideo(false);
    }
  };

  const handleAttachVideoToScene = () => {
    if (!generatedVideoUrl || !activeClip) return;
    onUpdateProject((prev) => ({
      ...prev,
      videoRevision: prev.videoRevision + 1,
      clips: prev.clips.map((c) =>
        c.id === activeClip.id
          ? {
              ...c,
              generatedVideoUrl,
              provenance: OriginProvenance.AiGeneratedSynthetic,
            }
          : c
      ),
    }));
    setVideoStatus(`Attached MP4 clip to "${activeClip.title}" (r${project.videoRevision + 1}).`);
  };

  // -------------------------------------------------------------------------
  // Bay 03: Lyria 3 Score Composer (`lyria-3-clip-preview` / `lyria-3-pro-preview`)
  // -------------------------------------------------------------------------
  const [musicModel, setMusicModel] = useState<'lyria-3-clip-preview' | 'lyria-3-pro-preview'>(
    'lyria-3-clip-preview'
  );
  const [musicPrompt, setMusicPrompt] = useState<string>(
    'Minimalist modern documentary underscore, warm analog cello pulses, muted felt piano arpeggio, subtle electronic sub-bass tension at 96 BPM, instrumental.'
  );
  const [conditionMusicOnScene, setConditionMusicOnScene] = useState<boolean>(true);
  const [isGeneratingMusic, setIsGeneratingMusic] = useState<boolean>(false);
  const [generatedMusicUrl, setGeneratedMusicUrl] = useState<string | null>(
    project.audioMix.customScoreDataUrl ?? null
  );
  const [generatedLyrics, setGeneratedLyrics] = useState<string>('');
  const [musicStatus, setMusicStatus] = useState<string | null>(null);
  const [musicError, setMusicError] = useState<string | null>(null);

  const handleGenerateMusic = async (e: React.FormEvent) => {
    e.preventDefault();
    setMusicError(null);
    setMusicStatus(null);

    if (!musicPrompt.trim()) {
      setMusicError('Enter a soundtrack style or instrumentation prompt.');
      return;
    }

    setIsGeneratingMusic(true);
    try {
      const payload: Record<string, unknown> = {
        prompt: musicPrompt.trim(),
        model: musicModel,
      };

      if (conditionMusicOnScene && activeClip?.imageUrl) {
        if (activeClip.imageUrl.startsWith('data:')) {
          payload.base64Image = activeClip.imageUrl;
        } else {
          payload.localAssetPath = activeClip.imageUrl;
        }
      }

      const resp = await fetch('/api/audio/music', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(payload),
      });
      const data = await resp.json();
      if (!resp.ok) {
        throw new Error(data.error || 'Music generation failed.');
      }

      setGeneratedMusicUrl(String(data.audioDataUrl));
      setGeneratedLyrics(String(data.lyrics || ''));
      setMusicStatus(`Composed soundtrack cue with ${data.model}.`);
    } catch (err) {
      setMusicError(err instanceof Error ? err.message : 'Music generation request failed.');
    } finally {
      setIsGeneratingMusic(false);
    }
  };

  const handleAttachMusicToMixer = () => {
    if (!generatedMusicUrl) return;
    onUpdateProject((prev) => ({
      ...prev,
      videoRevision: prev.videoRevision + 1,
      audioMix: {
        ...prev.audioMix,
        bgmEnabled: true,
        customScoreDataUrl: generatedMusicUrl,
        customScoreTitle:
          musicModel === 'lyria-3-pro-preview' ? 'Lyria 3 Pro Full Score' : 'Lyria 3 30s Cue',
      },
    }));
    setMusicStatus('Attached Lyria 3 score to Timeline LUFS Mixer with -12 dB sidechain ducking.');
  };

  return (
    <div className="max-w-[1400px] mx-auto px-6 py-8 space-y-8">
      {/* Header & Target Scene Binding */}
      <div className="flex flex-col lg:flex-row lg:items-end justify-between gap-6 pb-6 border-b border-[#1E2636]">
        <div className="space-y-2 max-w-2xl">
          <p className="text-xs font-medium text-slate-400">
            Multimodal Synthesis &amp; Asset Post-Production Bay
          </p>
          <h1 className="font-display text-2xl sm:text-3xl font-semibold text-slate-100 tracking-tight [text-wrap:balance]">
            Generative Image, Omni Video &amp; Lyria Score Studio
          </h1>
          <p className="text-sm text-slate-400">
            Create or edit 1K–4K keyframes with Nano Banana 2.1, generate or animate photos into 16:9 and 9:16 video via Omni 1.2 Flash, and compose documentary scores with Lyria 3.
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-3">
          <div>
            <label htmlFor="lab-target-scene" className="sr-only">
              Target Timeline Scene
            </label>
            <select
              id="lab-target-scene"
              value={safeIdx}
              onChange={(e) => setTargetSceneIdx(Number(e.target.value))}
              className="px-3.5 py-2 text-xs font-medium text-slate-100 bg-[#121721] border border-[#1E2636] rounded-lg focus:outline-none focus:border-amber-400"
            >
              {project.clips.map((clip, idx) => (
                <option key={clip.id} value={idx}>
                  Target Scene: {clip.title}
                </option>
              ))}
            </select>
          </div>

          <button
            type="button"
            onClick={() => onNavigateTab(WorkspaceTab.Editor)}
            className="px-4 py-2 text-xs font-semibold text-amber-300 bg-amber-500/10 border border-amber-400/40 rounded-lg hover:bg-amber-500/20 transition-colors whitespace-nowrap shrink-0"
          >
            Return to Timeline Editor
          </button>
        </div>
      </div>

      {/* 3-Column Multimodal Studio Grid */}
      <div className="grid grid-cols-1 lg:grid-cols-3 gap-6 items-start">
        {/* BAY 01: Image Create & Edit (`gemini-nano-banana-2.1`) */}
        <section
          aria-labelledby="lab-image-heading"
          className="bg-[#121721] border border-[#1E2636] rounded-xl p-6 space-y-4"
        >
          <div className="flex items-start justify-between gap-2 pb-3 border-b border-[#1E2636]">
            <div className="space-y-0.5">
              <h2
                id="lab-image-heading"
                className="font-display text-base font-semibold text-slate-100 flex items-center gap-2"
              >
                <ImagePlus className="w-4 h-4 text-amber-400 shrink-0" aria-hidden="true" />
                01. Keyframe Create &amp; Edit
              </h2>
              <p className="text-xs font-mono text-slate-400">gemini-nano-banana-2.1</p>
            </div>
          </div>

          <div
            role="group"
            aria-label="Image Studio Mode"
            className="grid grid-cols-3 gap-1 p-1 bg-[#0B0E14] border border-[#1E2636] rounded-lg"
          >
            <button
              type="button"
              onClick={() => setImgMode('create')}
              className={`px-2 py-1.5 text-[11px] font-medium rounded transition-colors whitespace-nowrap truncate ${
                imgMode === 'create'
                  ? 'bg-slate-800 text-slate-100'
                  : 'text-slate-400 hover:text-slate-200'
              }`}
            >
              Create New
            </button>
            <button
              type="button"
              onClick={() => setImgMode('edit_scene')}
              className={`px-2 py-1.5 text-[11px] font-medium rounded transition-colors whitespace-nowrap truncate ${
                imgMode === 'edit_scene'
                  ? 'bg-slate-800 text-slate-100'
                  : 'text-slate-400 hover:text-slate-200'
              }`}
            >
              Edit Scene
            </button>
            <button
              type="button"
              onClick={() => setImgMode('edit_upload')}
              className={`px-2 py-1.5 text-[11px] font-medium rounded transition-colors whitespace-nowrap truncate ${
                imgMode === 'edit_upload'
                  ? 'bg-slate-800 text-slate-100'
                  : 'text-slate-400 hover:text-slate-200'
              }`}
            >
              Edit Upload
            </button>
          </div>

          {imgMode === 'edit_upload' && (
            <div className="flex items-center justify-between gap-2 p-2.5 rounded-lg bg-[#0B0E14] border border-[#1E2636]">
              <span className="text-xs text-slate-300 truncate">
                {uploadedEditImg ? uploadedEditImg.name : 'No reference image selected'}
              </span>
              <label className="inline-flex items-center gap-1.5 px-2.5 py-1 text-xs font-medium text-slate-200 bg-[#121721] border border-[#1E2636] rounded-md hover:border-amber-400/60 cursor-pointer whitespace-nowrap shrink-0">
                <Upload className="w-3.5 h-3.5" aria-hidden="true" />
                Choose Photo
                <input
                  type="file"
                  accept="image/*"
                  onChange={handleUploadEditSource}
                  className="sr-only"
                />
              </label>
            </div>
          )}

          {imgMode === 'edit_scene' && activeClip && (
            <p className="text-xs text-slate-400">
              Editing active keyframe from <span className="text-slate-200">{activeClip.title}</span>.
            </p>
          )}

          <form onSubmit={handleRunImageStudio} noValidate className="space-y-3">
            <div>
              <label htmlFor="nano-image-prompt" className="block text-xs text-slate-300 mb-1">
                {imgMode === 'create' ? 'Visual Generation Prompt' : 'Image Editing Instruction'}
              </label>
              <textarea
                id="nano-image-prompt"
                rows={3}
                value={imgPrompt}
                onChange={(e) => setImgPrompt(e.target.value)}
                placeholder="Describe the shot lighting, composition, or edit..."
                className="w-full px-3 py-2 text-xs text-slate-100 bg-[#0B0E14] border border-[#1E2636] rounded-lg focus:outline-none focus:border-amber-400"
              />
            </div>

            <div className="grid grid-cols-2 gap-2.5">
              <div>
                <label htmlFor="nano-aspect-select" className="block text-[11px] text-slate-400 mb-1">
                  Aspect Ratio
                </label>
                <select
                  id="nano-aspect-select"
                  value={imgAspectRatio}
                  onChange={(e) => setImgAspectRatio(e.target.value as '16:9' | '9:16' | '1:1')}
                  className="w-full px-2.5 py-1.5 text-xs font-mono text-slate-100 bg-[#0B0E14] border border-[#1E2636] rounded-md"
                >
                  <option value="16:9">16:9 Landscape</option>
                  <option value="9:16">9:16 Vertical</option>
                  <option value="1:1">1:1 Square</option>
                </select>
              </div>
              <div>
                <label htmlFor="nano-size-select" className="block text-[11px] text-slate-400 mb-1">
                  Resolution
                </label>
                <select
                  id="nano-size-select"
                  value={imgSize}
                  onChange={(e) => setImgSize(e.target.value as '1K' | '2K' | '4K')}
                  className="w-full px-2.5 py-1.5 text-xs font-mono text-slate-100 bg-[#0B0E14] border border-[#1E2636] rounded-md"
                >
                  <option value="1K">1K Fast</option>
                  <option value="2K">2K Studio</option>
                  <option value="4K">4K Master</option>
                </select>
              </div>
            </div>

            <button
              type="submit"
              disabled={isGeneratingImg}
              className="w-full inline-flex items-center justify-center gap-2 px-4 py-2 text-xs font-semibold text-slate-950 bg-amber-400 rounded-lg hover:bg-amber-300 disabled:opacity-60 transition-colors whitespace-nowrap"
            >
              {isGeneratingImg ? (
                <>
                  <Loader2 className="w-3.5 h-3.5 animate-spin" aria-hidden="true" />
                  Rendering Nano Banana 2.1...
                </>
              ) : (
                <>
                  <Wand2 className="w-3.5 h-3.5" aria-hidden="true" />
                  {imgMode === 'create' ? 'Generate Keyframe' : 'Apply Prompt Edit'}
                </>
              )}
            </button>
          </form>

          {imgError && (
            <p role="alert" className="text-xs text-red-400">
              {imgError}
            </p>
          )}
          {imgStatus && (
            <p role="status" className="text-xs text-emerald-400">
              {imgStatus}
            </p>
          )}

          <div className="rounded-lg overflow-hidden bg-[#0B0E14] border border-[#1E2636] aspect-video flex items-center justify-center">
            {generatedImgUrl ? (
              <img
                src={generatedImgUrl}
                alt="Generated studio keyframe"
                referrerPolicy="no-referrer"
                className="w-full h-full object-contain"
              />
            ) : uploadedEditImg && imgMode === 'edit_upload' ? (
              <img
                src={uploadedEditImg.previewUrl}
                alt={uploadedEditImg.name}
                referrerPolicy="no-referrer"
                className="w-full h-full object-contain opacity-85"
              />
            ) : activeClip?.imageUrl ? (
              <img
                src={activeClip.imageUrl}
                alt={activeClip.title}
                referrerPolicy="no-referrer"
                className="w-full h-full object-cover opacity-75"
              />
            ) : null}
          </div>

          {generatedImgUrl && (
            <button
              type="button"
              onClick={handleApplyGeneratedImageToScene}
              className="w-full inline-flex items-center justify-center gap-1.5 px-3 py-2 text-xs font-medium text-emerald-300 bg-emerald-950/40 border border-emerald-700/60 rounded-lg hover:bg-emerald-950/70 transition-colors whitespace-nowrap"
            >
              <Check className="w-3.5 h-3.5" aria-hidden="true" />
              Apply Keyframe to {activeClip?.title}
            </button>
          )}
        </section>

        {/* BAY 02: Omni Video from Text & Animate Photo (`gemini-omni-1.2-flash`) */}
        <section
          aria-labelledby="lab-video-heading"
          className="bg-[#121721] border border-[#1E2636] rounded-xl p-6 space-y-4"
        >
          <div className="flex items-start justify-between gap-2 pb-3 border-b border-[#1E2636]">
            <div className="space-y-0.5">
              <h2
                id="lab-video-heading"
                className="font-display text-base font-semibold text-slate-100 flex items-center gap-2"
              >
                <Film className="w-4 h-4 text-amber-400 shrink-0" aria-hidden="true" />
                02. Omni Video &amp; Photo Animator
              </h2>
              <p className="text-xs font-mono text-slate-400">
                gemini-omni-1.2-flash · Interactions API
              </p>
            </div>
          </div>

          <div
            role="group"
            aria-label="Omni Video Mode"
            className="grid grid-cols-3 gap-1 p-1 bg-[#0B0E14] border border-[#1E2636] rounded-lg"
          >
            <button
              type="button"
              onClick={() => setVideoMode('text_to_video')}
              className={`px-2 py-1.5 text-[11px] font-medium rounded transition-colors whitespace-nowrap truncate ${
                videoMode === 'text_to_video'
                  ? 'bg-slate-800 text-slate-100'
                  : 'text-slate-400 hover:text-slate-200'
              }`}
            >
              Text to Video
            </button>
            <button
              type="button"
              onClick={() => setVideoMode('animate_upload')}
              className={`px-2 py-1.5 text-[11px] font-medium rounded transition-colors whitespace-nowrap truncate ${
                videoMode === 'animate_upload'
                  ? 'bg-slate-800 text-slate-100'
                  : 'text-slate-400 hover:text-slate-200'
              }`}
            >
              Animate Photo
            </button>
            <button
              type="button"
              onClick={() => setVideoMode('animate_scene')}
              className={`px-2 py-1.5 text-[11px] font-medium rounded transition-colors whitespace-nowrap truncate ${
                videoMode === 'animate_scene'
                  ? 'bg-slate-800 text-slate-100'
                  : 'text-slate-400 hover:text-slate-200'
              }`}
            >
              Animate Scene
            </button>
          </div>

          {videoMode === 'animate_upload' && (
            <div className="flex items-center justify-between gap-2 p-2.5 rounded-lg bg-[#0B0E14] border border-[#1E2636]">
              <span className="text-xs text-slate-300 truncate">
                {uploadedAnimPhoto ? uploadedAnimPhoto.name : 'Upload starting photo frame'}
              </span>
              <label className="inline-flex items-center gap-1.5 px-2.5 py-1 text-xs font-medium text-slate-200 bg-[#121721] border border-[#1E2636] rounded-md hover:border-amber-400/60 cursor-pointer whitespace-nowrap shrink-0">
                <Upload className="w-3.5 h-3.5" aria-hidden="true" />
                Upload Photo
                <input
                  type="file"
                  accept="image/*"
                  onChange={handleUploadAnimatePhoto}
                  className="sr-only"
                />
              </label>
            </div>
          )}

          <div className="space-y-3">
            <div>
              <label htmlFor="omni-video-prompt" className="block text-xs text-slate-300 mb-1">
                {videoMode === 'text_to_video'
                  ? 'Text-to-Video Scene & Camera Prompt'
                  : 'Photo Animation Motion Prompt'}
              </label>
              <textarea
                id="omni-video-prompt"
                rows={3}
                value={videoPrompt}
                onChange={(e) => setVideoPrompt(e.target.value)}
                placeholder="Describe camera trajectory, subject motion, and atmosphere..."
                className="w-full px-3 py-2 text-xs text-slate-100 bg-[#0B0E14] border border-[#1E2636] rounded-lg focus:outline-none focus:border-amber-400"
              />
            </div>

            <div className="grid grid-cols-2 gap-2.5">
              <div>
                <label htmlFor="omni-aspect-select" className="block text-[11px] text-slate-400 mb-1">
                  Video Aspect Ratio
                </label>
                <select
                  id="omni-aspect-select"
                  value={videoAspectRatio}
                  onChange={(e) => setVideoAspectRatio(e.target.value as '16:9' | '9:16')}
                  className="w-full px-2.5 py-1.5 text-xs font-mono text-slate-100 bg-[#0B0E14] border border-[#1E2636] rounded-md"
                >
                  <option value="16:9">16:9 Landscape</option>
                  <option value="9:16">9:16 Vertical Reels/Shorts</option>
                </select>
              </div>
              <div>
                <label htmlFor="omni-duration-select" className="block text-[11px] text-slate-400 mb-1">
                  Clip Duration
                </label>
                <select
                  id="omni-duration-select"
                  value={videoDuration}
                  onChange={(e) => setVideoDuration(e.target.value as '5s' | '8s' | '10s')}
                  className="w-full px-2.5 py-1.5 text-xs font-mono text-slate-100 bg-[#0B0E14] border border-[#1E2636] rounded-md"
                >
                  <option value="5s">5 Seconds</option>
                  <option value="8s">8 Seconds</option>
                  <option value="10s">10 Seconds</option>
                </select>
              </div>
            </div>

            <button
              type="button"
              disabled={isGeneratingVideo}
              onClick={() => void runOmniVideoCall({ isFollowUp: false })}
              className="w-full inline-flex items-center justify-center gap-2 px-4 py-2 text-xs font-semibold text-slate-950 bg-amber-400 rounded-lg hover:bg-amber-300 disabled:opacity-60 transition-colors whitespace-nowrap"
            >
              {isGeneratingVideo ? (
                <>
                  <Loader2 className="w-3.5 h-3.5 animate-spin" aria-hidden="true" />
                  Synthesizing Omni 1.2 Video...
                </>
              ) : (
                <>
                  <Sparkles className="w-3.5 h-3.5" aria-hidden="true" />
                  {videoMode === 'text_to_video'
                    ? 'Generate Video from Text'
                    : 'Animate Photo into Video'}
                </>
              )}
            </button>
          </div>

          {videoError && (
            <p role="alert" className="text-xs text-red-400">
              {videoError}
            </p>
          )}
          {videoStatus && (
            <p role="status" className="text-xs text-emerald-400">
              {videoStatus}
            </p>
          )}

          <div className="rounded-lg overflow-hidden bg-[#0B0E14] border border-[#1E2636] aspect-video flex items-center justify-center">
            {generatedVideoUrl ? (
              <video
                src={generatedVideoUrl}
                controls
                playsInline
                className="w-full h-full object-contain"
              />
            ) : uploadedAnimPhoto && videoMode === 'animate_upload' ? (
              <img
                src={uploadedAnimPhoto.previewUrl}
                alt={uploadedAnimPhoto.name}
                referrerPolicy="no-referrer"
                className="w-full h-full object-contain opacity-85"
              />
            ) : (
              <p className="text-xs text-slate-500 px-4 text-center">
                Rendered 720p MP4 clip previews here ({videoAspectRatio}).
              </p>
            )}
          </div>

          {lastInteractionId && (
            <div className="pt-2 border-t border-[#1E2636] space-y-2">
              <label htmlFor="omni-followup-input" className="block text-[11px] text-slate-400">
                Multi-Turn Video Edit / Extend (Interaction {lastInteractionId.slice(0, 8)})
              </label>
              <div className="flex gap-2">
                <input
                  id="omni-followup-input"
                  type="text"
                  value={followUpEditPrompt}
                  onChange={(e) => setFollowUpEditPrompt(e.target.value)}
                  placeholder="Continue camera pan or adjust lighting..."
                  className="flex-1 px-2.5 py-1.5 text-xs text-slate-100 bg-[#0B0E14] border border-[#1E2636] rounded-md"
                />
                <button
                  type="button"
                  disabled={isGeneratingVideo || !followUpEditPrompt.trim()}
                  onClick={() => void runOmniVideoCall({ isFollowUp: true })}
                  className="px-3 py-1.5 text-xs font-medium text-amber-300 bg-amber-500/10 border border-amber-400/40 rounded-md hover:bg-amber-500/20 disabled:opacity-50 whitespace-nowrap shrink-0"
                >
                  Refine
                </button>
              </div>
            </div>
          )}

          {generatedVideoUrl && (
            <button
              type="button"
              onClick={handleAttachVideoToScene}
              className="w-full inline-flex items-center justify-center gap-1.5 px-3 py-2 text-xs font-medium text-emerald-300 bg-emerald-950/40 border border-emerald-700/60 rounded-lg hover:bg-emerald-950/70 transition-colors whitespace-nowrap"
            >
              <Check className="w-3.5 h-3.5" aria-hidden="true" />
              Attach Clip Video to {activeClip?.title}
            </button>
          )}
        </section>

        {/* BAY 03: Lyria 3 Score Composer (`lyria-3-clip-preview` / `lyria-3-pro-preview`) */}
        <section
          aria-labelledby="lab-music-heading"
          className="bg-[#121721] border border-[#1E2636] rounded-xl p-6 space-y-4"
        >
          <div className="flex items-start justify-between gap-2 pb-3 border-b border-[#1E2636]">
            <div className="space-y-0.5">
              <h2
                id="lab-music-heading"
                className="font-display text-base font-semibold text-slate-100 flex items-center gap-2"
              >
                <Music className="w-4 h-4 text-amber-400 shrink-0" aria-hidden="true" />
                03. Lyria 3 Score Composer
              </h2>
              <p className="text-xs font-mono text-slate-400">
                lyria-3-clip-preview · lyria-3-pro-preview
              </p>
            </div>
          </div>

          <form onSubmit={handleGenerateMusic} noValidate className="space-y-3">
            <div>
              <label htmlFor="lyria-model-select" className="block text-[11px] text-slate-400 mb-1">
                Soundtrack Duration &amp; Model
              </label>
              <select
                id="lyria-model-select"
                value={musicModel}
                onChange={(e) =>
                  setMusicModel(
                    e.target.value as 'lyria-3-clip-preview' | 'lyria-3-pro-preview'
                  )
                }
                className="w-full px-3 py-2 text-xs font-mono text-slate-100 bg-[#0B0E14] border border-[#1E2636] rounded-lg"
              >
                <option value="lyria-3-clip-preview">
                  lyria-3-clip-preview (30s Cue / Shorts Underscore)
                </option>
                <option value="lyria-3-pro-preview">
                  lyria-3-pro-preview (Full-Length Documentary Score)
                </option>
              </select>
            </div>

            <div>
              <label htmlFor="lyria-music-prompt" className="block text-xs text-slate-300 mb-1">
                Instrumentation, Tempo &amp; Mood Prompt
              </label>
              <textarea
                id="lyria-music-prompt"
                rows={4}
                value={musicPrompt}
                onChange={(e) => setMusicPrompt(e.target.value)}
                placeholder="Describe instruments, tempo, emotional arc, or vocals..."
                className="w-full px-3 py-2 text-xs text-slate-100 bg-[#0B0E14] border border-[#1E2636] rounded-lg focus:outline-none focus:border-amber-400"
              />
            </div>

            <label className="inline-flex items-center gap-2 text-xs text-slate-300 cursor-pointer">
              <input
                type="checkbox"
                checked={conditionMusicOnScene}
                onChange={(e) => setConditionMusicOnScene(e.target.checked)}
                className="accent-amber-400"
              />
              Condition score mood on {activeClip?.title || 'active scene'} keyframe
            </label>

            <button
              type="submit"
              disabled={isGeneratingMusic}
              className="w-full inline-flex items-center justify-center gap-2 px-4 py-2 text-xs font-semibold text-slate-950 bg-amber-400 rounded-lg hover:bg-amber-300 disabled:opacity-60 transition-colors whitespace-nowrap"
            >
              {isGeneratingMusic ? (
                <>
                  <Loader2 className="w-3.5 h-3.5 animate-spin" aria-hidden="true" />
                  Composing with {musicModel}...
                </>
              ) : (
                <>
                  <Music className="w-3.5 h-3.5" aria-hidden="true" />
                  Compose Soundtrack
                </>
              )}
            </button>
          </form>

          {musicError && (
            <p role="alert" className="text-xs text-red-400">
              {musicError}
            </p>
          )}
          {musicStatus && (
            <p role="status" className="text-xs text-emerald-400">
              {musicStatus}
            </p>
          )}

          <div className="p-4 rounded-lg bg-[#0B0E14] border border-[#1E2636] space-y-3">
            {generatedMusicUrl ? (
              <>
                <audio controls src={generatedMusicUrl} className="w-full h-9" />
                {generatedLyrics && (
                  <pre className="text-[11px] font-mono text-slate-300 whitespace-pre-wrap max-h-28 overflow-y-auto">
                    {generatedLyrics}
                  </pre>
                )}
              </>
            ) : (
              <p className="text-xs text-slate-500 text-center py-4">
                Encoded MP3 soundtrack &amp; cue notes stream here for instant playback.
              </p>
            )}
          </div>

          {generatedMusicUrl && (
            <button
              type="button"
              onClick={handleAttachMusicToMixer}
              className="w-full inline-flex items-center justify-center gap-1.5 px-3 py-2 text-xs font-medium text-emerald-300 bg-emerald-950/40 border border-emerald-700/60 rounded-lg hover:bg-emerald-950/70 transition-colors whitespace-nowrap"
            >
              <Check className="w-3.5 h-3.5" aria-hidden="true" />
              Attach Score to Timeline LUFS Mixer
            </button>
          )}
        </section>
      </div>
    </div>
  );
}

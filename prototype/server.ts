import 'dotenv/config';
import express from 'express';
import fs from 'fs/promises';
import path from 'path';
import { fileURLToPath } from 'url';
import { GoogleGenAI, ThinkingLevel, Type } from '@google/genai';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);

function getGenAIClient(): GoogleGenAI {
  const apiKey = process.env.GEMINI_API_KEY;
  if (!apiKey) {
    throw new Error(
      'GEMINI_API_KEY is not configured. Please attach an API key in the Settings > Secrets panel.'
    );
  }
  return new GoogleGenAI({
    apiKey,
    httpOptions: {
      headers: {
        'User-Agent': 'aistudio-build',
      },
    },
  });
}

function formatGeminiError(err: unknown): { status: number; message: string } {
  const raw = err instanceof Error ? err.message : String(err);
  if (raw.includes('403') || raw.includes('PERMISSION_DENIED') || raw.includes('API_KEY_INVALID')) {
    return {
      status: 403,
      message:
        'Invalid or unauthorized Gemini API key. Please check your key in the Settings > Secrets panel.',
    };
  }
  if (raw.includes('429') || raw.includes('RESOURCE_EXHAUSTED')) {
    return {
      status: 429,
      message:
        'Gemini API quota reached (429). You can upgrade or attach a billing-enabled key in Settings > Secrets.',
    };
  }
  return {
    status: 500,
    message: raw || 'Unexpected Gemini API error.',
  };
}

async function resolveImageBase64Payload(input: {
  base64Image?: string;
  mimeType?: string;
  localAssetPath?: string;
}): Promise<{ data: string; mimeType: string } | null> {
  if (input.base64Image && input.base64Image.trim()) {
    const raw = input.base64Image.trim();
    const commaIdx = raw.indexOf(',');
    const cleanBase64 = commaIdx >= 0 ? raw.slice(commaIdx + 1) : raw;
    return {
      data: cleanBase64,
      mimeType: input.mimeType || 'image/png',
    };
  }
  if (input.localAssetPath && input.localAssetPath.startsWith('/src/assets/')) {
    const safeRel = path.normalize(input.localAssetPath).replace(/^(\.\.(\/|\\|$))+/, '');
    const absPath = path.join(__dirname, safeRel);
    const bytes = await fs.readFile(absPath);
    const ext = path.extname(absPath).toLowerCase();
    const mimeType =
      ext === '.png' ? 'image/png' : ext === '.webp' ? 'image/webp' : 'image/jpeg';
    return {
      data: bytes.toString('base64'),
      mimeType,
    };
  }
  return null;
}

async function startServer() {
  const app = express();
  app.use(express.json({ limit: '35mb' }));

  app.get('/api/health', (_req, res) => {
    res.json({
      ok: true,
      hasGeminiKey: Boolean(process.env.GEMINI_API_KEY),
    });
  });

  /**
   * Serves the foundational YAML, JSON Schemas, RFC video.spec.md source of truth,
   * and Rust Treadle DAG scheduler crate directly from disk.
   */
  app.get('/api/specs/bundle', async (_req, res) => {
    try {
      const readRel = (relPath: string) =>
        fs.readFile(path.join(__dirname, relPath), 'utf-8');

      const [
        rootAppJson,
        videoSpecMd,
        architectureBlueprintMd,
        foundationalYaml,
        appSchemaJson,
        appExampleJson,
        cinemaSpotJson,
        rapidShortJson,
        videoSpecTemplateMd,
        modelRadarSchemaJson,
        modelRadarJson,
        rustDagRs,
        rustSpecRs,
        rustStoreRs,
      ] = await Promise.all([
        readRel('app.json'),
        readRel('video.spec.md'),
        readRel('specs/ARCHITECTURE_BLUEPRINT.md'),
        readRel('specs/opuscraft-foundational.yaml'),
        readRel('specs/schemas/app.schema.json'),
        readRel('specs/examples/documentary-shorts.app.json'),
        readRel('specs/examples/cinema-product-spot.app.json'),
        readRel('specs/examples/rapid-daily-short.app.json'),
        readRel('specs/templates/video.spec.md'),
        readRel('specs/schemas/model-radar.schema.json'),
        readRel('specs/model-radar.json'),
        readRel('crates/opuscraft-scheduler/src/dag.rs'),
        readRel('crates/opuscraft-scheduler/src/spec.rs'),
        readRel('crates/opuscraft-scheduler/src/store.rs'),
      ]);

      res.json({
        videoSpecMd,
        files: {
          'app.json': rootAppJson,
          'video.spec.md': videoSpecMd,
          'specs/ARCHITECTURE_BLUEPRINT.md': architectureBlueprintMd,
          'specs/opuscraft-foundational.yaml': foundationalYaml,
          'specs/schemas/app.schema.json': appSchemaJson,
          'specs/examples/documentary-shorts.app.json': appExampleJson,
          'specs/examples/cinema-product-spot.app.json': cinemaSpotJson,
          'specs/examples/rapid-daily-short.app.json': rapidShortJson,
          'specs/templates/video.spec.md': videoSpecTemplateMd,
          'specs/schemas/model-radar.schema.json': modelRadarSchemaJson,
          'specs/model-radar.json': modelRadarJson,
          'crates/opuscraft-scheduler/src/dag.rs': rustDagRs,
          'crates/opuscraft-scheduler/src/store.rs': rustStoreRs,
          'crates/opuscraft-scheduler/src/spec.rs': rustSpecRs,
        },
      });
    } catch (err) {
      res.status(500).json({
        error: err instanceof Error ? err.message : 'Failed to load studio specification bundle.',
      });
    }
  });

  /**
   * Persists updates to `/video.spec.md` as the canonical source of truth on disk.
   */
  app.post('/api/specs/video-spec', async (req, res) => {
    try {
      const { content } = req.body as { content?: string };
      if (!content || !content.trimStart().startsWith('---\n')) {
        res.status(400).json({
          error: 'video.spec.md must begin with valid YAML frontmatter delimited by `---`.',
        });
        return;
      }
      await fs.writeFile(path.join(__dirname, 'video.spec.md'), content, 'utf-8');
      res.json({ ok: true, savedBytes: Buffer.byteLength(content, 'utf-8') });
    } catch (err) {
      res.status(500).json({
        error: err instanceof Error ? err.message : 'Failed to write video.spec.md.',
      });
    }
  });

  /**
   * Autonomous Research + Q-Map Storyboard & Platform Copy Generator
   * Step 1: Google Search grounding on gemini-3.8-flash for live facts & source URLs.
   * Step 2: Structured JSON Q-Map storyboard + YouTube/Instagram/X drafts via responseSchema.
   */
  app.post('/api/studio/research', async (req, res) => {
    try {
      const { topicPrompt, creatorThesis, sceneCount = 4 } = req.body as {
        topicPrompt?: string;
        creatorThesis?: string;
        sceneCount?: number;
      };

      if (!topicPrompt || !topicPrompt.trim()) {
        res.status(400).json({ error: 'Topic prompt is required.' });
        return;
      }
      if (!creatorThesis || creatorThesis.trim().length < 15) {
        res.status(400).json({
          error:
            'Original Creator Thesis (at least 15 characters) is required to satisfy originality guardrails.',
        });
        return;
      }

      const ai = getGenAIClient();
      const clampedCount = Math.max(3, Math.min(6, Number(sceneCount) || 4));

      // Step 1: Grounded web research
      const groundedResp = await ai.models.generateContent({
        model: 'gemini-3.8-flash',
        contents: `Research concrete, verifiable facts, numbers, and technical mechanisms for a documentary video.\nTopic: ${topicPrompt}\nCreator Thesis / Angle: ${creatorThesis}\nProvide concise factual findings with quantitative metrics.`,
        config: {
          tools: [{ googleSearch: {} }],
        },
      });

      const researchBrief = groundedResp.text ?? '';
      const rawChunks =
        groundedResp.candidates?.[0]?.groundingMetadata?.groundingChunks ?? [];

      const groundedSources: Array<{
        title: string;
        url: string;
        publisher: string;
      }> = [];

      for (const chunk of rawChunks) {
        const uri = chunk.web?.uri;
        const title = chunk.web?.title;
        if (uri && title && groundedSources.length < 5) {
          let publisher = 'Web Source';
          try {
            publisher = new URL(uri).hostname.replace(/^www\./, '');
          } catch {
            publisher = 'Verified Web';
          }
          groundedSources.push({ title, url: uri, publisher });
        }
      }

      // Step 2: Structured Q-Map storyboard & platform drafts
      const storyboardResp = await ai.models.generateContent({
        model: 'gemini-3.8-flash',
        contents: `Build a ${clampedCount}-scene Q-Map documentary video storyboard and platform publishing copy.\nTopic: ${topicPrompt}\nOriginal Creator Thesis: ${creatorThesis}\nVerified Research Brief:\n${researchBrief}`,
        config: {
          systemInstruction:
            'You are the Director Engine inside OpusCraft Studio. Write crisp, factual, high-retention documentary narration (18–26 words per scene), assign each scene one cameraRig from ["low_angle_24mm","ots_50mm","closeup_85mm","push_in_35mm","birds_eye_18mm","dutch_28mm"] and one opuscarStyle from ["documentary_evidence","editorial_kinetic","blueprint_technical","archival_dither","data_motion","minimal_architectural"], include a concise quantitative dataCalloutLabel and dataCalloutValue per scene, and craft platform-native YouTube, Instagram Reels, and X copy.',
          responseMimeType: 'application/json',
          responseSchema: {
            type: Type.OBJECT,
            properties: {
              projectTitle: { type: Type.STRING },
              scenes: {
                type: Type.ARRAY,
                items: {
                  type: Type.OBJECT,
                  properties: {
                    title: { type: Type.STRING },
                    narration: { type: Type.STRING },
                    visualPrompt: { type: Type.STRING },
                    durationSec: { type: Type.NUMBER },
                    cameraRig: { type: Type.STRING },
                    opuscarStyle: { type: Type.STRING },
                    dataCalloutLabel: { type: Type.STRING },
                    dataCalloutValue: { type: Type.STRING },
                    directorNote: { type: Type.STRING },
                  },
                  required: [
                    'title',
                    'narration',
                    'visualPrompt',
                    'durationSec',
                    'cameraRig',
                    'opuscarStyle',
                    'dataCalloutLabel',
                    'dataCalloutValue',
                    'directorNote',
                  ],
                },
              },
              verifiedClaims: {
                type: Type.ARRAY,
                items: {
                  type: Type.OBJECT,
                  properties: {
                    title: { type: Type.STRING },
                    publisher: { type: Type.STRING },
                    claim: { type: Type.STRING },
                  },
                  required: ['title', 'publisher', 'claim'],
                },
              },
              youtubeTitle: { type: Type.STRING },
              youtubeDescription: { type: Type.STRING },
              youtubeTags: { type: Type.STRING },
              instagramCaption: { type: Type.STRING },
              xPostText: { type: Type.STRING },
              xFirstReplyCta: { type: Type.STRING },
            },
            required: [
              'projectTitle',
              'scenes',
              'verifiedClaims',
              'youtubeTitle',
              'youtubeDescription',
              'youtubeTags',
              'instagramCaption',
              'xPostText',
              'xFirstReplyCta',
            ],
          },
        },
      });

      const parsed = JSON.parse((storyboardResp.text ?? '{}').trim());
      res.json({
        storyboard: parsed,
        groundedSources,
      });
    } catch (err) {
      const formatted = formatGeminiError(err);
      res.status(formatted.status).json({ error: formatted.message });
    }
  });

  /**
   * AI Direction Guidance & Multi-Angle ShotBench Critique
   */
  app.post('/api/director/evaluate', async (req, res) => {
    try {
      const { sceneTitle, narration, visualPrompt, prevCameraRig, nextCameraRig } =
        req.body as {
          sceneTitle?: string;
          narration?: string;
          visualPrompt?: string;
          prevCameraRig?: string;
          nextCameraRig?: string;
        };

      if (!narration) {
        res.status(400).json({ error: 'Scene narration is required for ShotBench critique.' });
        return;
      }

      const ai = getGenAIClient();
      const response = await ai.models.generateContent({
        model: 'gemini-3.8-flash',
        contents: `Evaluate all 6 virtual cinema cameras for this scene beat using ShotBench cinematography criteria.\nScene: ${sceneTitle}\nNarration: ${narration}\nVisual Blocking: ${visualPrompt}\nPrevious Clip Camera: ${prevCameraRig ?? 'none'}\nFollowing Clip Camera: ${nextCameraRig ?? 'none'}`,
        config: {
          systemInstruction:
            'You are a Principal Director of Photography. Score each of these exact 6 rigIds: "low_angle_24mm", "ots_50mm", "closeup_85mm", "push_in_35mm", "birds_eye_18mm", "dutch_28mm" from 60 to 98 based on dramatic beat fit, focal compression, 180-degree screen continuity, and avoid jump-cut lens repetition with adjacent clips. Provide a concise 1-sentence rationale per rig.',
          responseMimeType: 'application/json',
          responseSchema: {
            type: Type.OBJECT,
            properties: {
              recommendedRigId: { type: Type.STRING },
              directorSummary: { type: Type.STRING },
              evaluations: {
                type: Type.ARRAY,
                items: {
                  type: Type.OBJECT,
                  properties: {
                    rigId: { type: Type.STRING },
                    overallScore: { type: Type.INTEGER },
                    rationale: { type: Type.STRING },
                  },
                  required: ['rigId', 'overallScore', 'rationale'],
                },
              },
            },
            required: ['recommendedRigId', 'directorSummary', 'evaluations'],
          },
        },
      });

      const parsed = JSON.parse((response.text ?? '{}').trim());
      res.json(parsed);
    } catch (err) {
      const formatted = formatGeminiError(err);
      res.status(formatted.status).json({ error: formatted.message });
    }
  });

  /**
   * Real Voiceover Synthesis (gemini-3.8-flash-lite-tts -> 24kHz WAV)
   */
  app.post('/api/audio/tts', async (req, res) => {
    try {
      const { text, voiceName = 'Kore' } = req.body as {
        text?: string;
        voiceName?: string;
      };

      if (!text || !text.trim()) {
        res.status(400).json({ error: 'Narration text is required for voice synthesis.' });
        return;
      }

      const allowedVoices = ['Puck', 'Charon', 'Kore', 'Fenrir', 'Zephyr'];
      const safeVoice = allowedVoices.includes(voiceName) ? voiceName : 'Kore';

      const ai = getGenAIClient();
      const response = await ai.models.generateContent({
        model: 'gemini-3.8-flash-lite-tts',
        contents: [
          {
            role: 'user',
            parts: [
              {
                text: text.trim(),
                speechMetadata: {
                  style: 'Clear, authoritative documentary narrator with measured pacing',
                },
              },
            ],
          },
        ],
        config: {
          responseModalities: ['AUDIO'],
          speechConfig: {
            voiceConfig: {
              prebuiltVoiceConfig: { voiceName: safeVoice },
            },
          },
        },
      });

      const base64Audio =
        response.candidates?.[0]?.content?.parts?.[0]?.inlineData?.data;

      if (!base64Audio) {
        res.status(502).json({ error: 'TTS model returned empty audio buffer.' });
        return;
      }

      res.json({
        audioDataUrl: `data:audio/wav;base64,${base64Audio}`,
        voiceName: safeVoice,
      });
    } catch (err) {
      const formatted = formatGeminiError(err);
      res.status(formatted.status).json({ error: formatted.message });
    }
  });

  /**
   * Audio Transcription (gemini-3.5-transcribe)
   */
  app.post('/api/audio/transcribe', async (req, res) => {
    try {
      const { base64Audio, mimeType = 'audio/wav' } = req.body as {
        base64Audio?: string;
        mimeType?: string;
      };

      if (!base64Audio) {
        res.status(400).json({ error: 'Audio payload is required for transcription.' });
        return;
      }

      const ai = getGenAIClient();
      const response = await ai.models.generateContent({
        model: 'gemini-3.5-transcribe',
        contents: {
          parts: [
            {
              inlineData: {
                mimeType,
                data: base64Audio,
              },
            },
            {
              text: 'Transcribe this audio accurately with clean punctuation.',
            },
          ],
        },
      });

      res.json({
        transcript: (response.text ?? '').trim(),
      });
    } catch (err) {
      const formatted = formatGeminiError(err);
      res.status(formatted.status).json({ error: formatted.message });
    }
  });

  /**
   * Create & Edit High-Resolution Keyframe Images (`gemini-nano-banana-2.1`)
   * Supports text-to-image creation and image+prompt editing across 1K/2K/4K and 16:9 / 9:16 / 1:1.
   */
  app.post('/api/media/image', async (req, res) => {
    try {
      const {
        prompt,
        base64Image,
        mimeType,
        localAssetPath,
        aspectRatio = '16:9',
        imageSize = '1K',
      } = req.body as {
        prompt?: string;
        base64Image?: string;
        mimeType?: string;
        localAssetPath?: string;
        aspectRatio?: string;
        imageSize?: string;
      };

      if (!prompt || !prompt.trim()) {
        res.status(400).json({ error: 'Enter an image generation or editing prompt.' });
        return;
      }

      const allowedRatios = ['16:9', '9:16', '1:1', '4:3', '3:4'];
      const safeRatio = allowedRatios.includes(aspectRatio) ? aspectRatio : '16:9';
      const allowedSizes = ['1K', '2K', '4K'];
      const safeSize = allowedSizes.includes(imageSize) ? imageSize : '1K';

      const sourceImg = await resolveImageBase64Payload({
        base64Image,
        mimeType,
        localAssetPath,
      });

      const parts: Array<
        { inlineData: { data: string; mimeType: string } } | { text: string }
      > = [];

      if (sourceImg) {
        parts.push({
          inlineData: {
            data: sourceImg.data,
            mimeType: sourceImg.mimeType,
          },
        });
      }
      parts.push({ text: prompt.trim() });

      const ai = getGenAIClient();
      const response = await ai.models.generateContent({
        model: 'gemini-nano-banana-2.1',
        contents: { parts },
        config: {
          imageConfig: {
            aspectRatio: safeRatio,
            imageSize: safeSize,
          },
        },
      });

      let imageDataUrl: string | null = null;
      let modelNotes = '';

      for (const part of response.candidates?.[0]?.content?.parts ?? []) {
        if (part.inlineData?.data && !imageDataUrl) {
          const outMime = part.inlineData.mimeType ?? 'image/png';
          imageDataUrl = `data:${outMime};base64,${part.inlineData.data}`;
        } else if (part.text) {
          modelNotes += part.text;
        }
      }

      if (!imageDataUrl) {
        res.status(502).json({
          error: 'gemini-nano-banana-2.1 did not return an image payload. Refine your prompt and try again.',
        });
        return;
      }

      res.json({
        imageDataUrl,
        notes: modelNotes.trim(),
        model: 'gemini-nano-banana-2.1',
        aspectRatio: safeRatio,
        imageSize: safeSize,
        mode: sourceImg ? 'edit' : 'create',
      });
    } catch (err) {
      const formatted = formatGeminiError(err);
      res.status(formatted.status).json({ error: formatted.message });
    }
  });

  /**
   * Generate Video from Text OR Animate Uploaded Photo into Video (`gemini-omni-1.2-flash`)
   * Strictly uses the Interactions API (`ai.interactions.create`) with 16:9 or 9:16 aspect ratio
   * and optional multi-turn editing/extension via `previousInteractionId`.
   */
  app.post('/api/media/video', async (req, res) => {
    try {
      const {
        prompt,
        base64Image,
        mimeType,
        localAssetPath,
        aspectRatio = '16:9',
        duration = '5s',
        previousInteractionId,
      } = req.body as {
        prompt?: string;
        base64Image?: string;
        mimeType?: string;
        localAssetPath?: string;
        aspectRatio?: string;
        duration?: string;
        previousInteractionId?: string;
      };

      if (!prompt || !prompt.trim()) {
        res.status(400).json({ error: 'Enter a motion or scene prompt to generate video.' });
        return;
      }

      const safeAspectRatio: '16:9' | '9:16' = aspectRatio === '9:16' ? '9:16' : '16:9';
      const safeDuration = ['3s', '5s', '8s', '10s'].includes(duration) ? duration : '5s';

      const sourceImg = await resolveImageBase64Payload({
        base64Image,
        mimeType,
        localAssetPath,
      });

      const inputPayload = sourceImg
        ? [
            {
              type: 'image' as const,
              mime_type: sourceImg.mimeType,
              data: sourceImg.data,
            },
            {
              type: 'text' as const,
              text: prompt.trim(),
            },
          ]
        : prompt.trim();

      const ai = getGenAIClient();
      const interaction = await ai.interactions.create(
        {
          model: 'gemini-omni-1.2-flash',
          ...(previousInteractionId ? { previous_interaction_id: previousInteractionId } : {}),
          input: inputPayload,
          background: false,
          store: true,
          stream: false,
          response_format: {
            type: 'video',
            aspect_ratio: safeAspectRatio,
            duration: safeDuration,
            resolution: '720p',
          },
        },
        { timeout: 300000 }
      );

      const videoPart = interaction.output_video;
      if (!videoPart || (!videoPart.data && !videoPart.uri)) {
        res.status(502).json({
          error: 'gemini-omni-1.2-flash completed without a video output stream.',
        });
        return;
      }

      const outMime = videoPart.mime_type || 'video/mp4';
      const videoUrl = videoPart.data
        ? `data:${outMime};base64,${videoPart.data}`
        : String(videoPart.uri);

      res.json({
        videoUrl,
        interactionId: interaction.id,
        model: 'gemini-omni-1.2-flash',
        aspectRatio: safeAspectRatio,
        duration: safeDuration,
        mode: sourceImg ? 'image_to_video' : previousInteractionId ? 'multi_turn_edit' : 'text_to_video',
      });
    } catch (err) {
      const formatted = formatGeminiError(err);
      res.status(formatted.status).json({ error: formatted.message });
    }
  });

  /**
   * Music Score & Cue Generation (`lyria-3-clip-preview` / `lyria-3-pro-preview`)
   * Streams MP3 audio + lyrics/notes parts without setting responseModalities so both return cleanly.
   */
  app.post('/api/audio/music', async (req, res) => {
    try {
      const {
        prompt,
        model = 'lyria-3-clip-preview',
        base64Image,
        mimeType,
        localAssetPath,
      } = req.body as {
        prompt?: string;
        model?: string;
        base64Image?: string;
        mimeType?: string;
        localAssetPath?: string;
      };

      if (!prompt || !prompt.trim()) {
        res.status(400).json({ error: 'Enter a music score or underscore prompt.' });
        return;
      }

      const safeModel =
        model === 'lyria-3-pro-preview' ? 'lyria-3-pro-preview' : 'lyria-3-clip-preview';

      const sourceImg = await resolveImageBase64Payload({
        base64Image,
        mimeType,
        localAssetPath,
      });

      const contents = sourceImg
        ? {
            parts: [
              { text: prompt.trim() },
              { inlineData: { data: sourceImg.data, mimeType: sourceImg.mimeType } },
            ],
          }
        : prompt.trim();

      const ai = getGenAIClient();
      const responseStream = await ai.models.generateContentStream({
        model: safeModel,
        contents,
      });

      const audioChunks: Buffer[] = [];
      let lyrics = '';
      let outMime = 'audio/mpeg';

      for await (const chunk of responseStream) {
        const parts = chunk.candidates?.[0]?.content?.parts;
        if (!parts) continue;
        for (const part of parts) {
          if (part.inlineData?.data) {
            if (audioChunks.length === 0 && part.inlineData.mimeType) {
              outMime = part.inlineData.mimeType;
            }
            audioChunks.push(Buffer.from(part.inlineData.data, 'base64'));
          }
          if (part.text) {
            lyrics += part.text;
          }
        }
      }

      if (audioChunks.length === 0) {
        res.status(502).json({ error: `${safeModel} returned an empty audio stream.` });
        return;
      }

      const audioBase64 = Buffer.concat(audioChunks).toString('base64');
      res.json({
        audioDataUrl: `data:${outMime};base64,${audioBase64}`,
        lyrics: lyrics.trim(),
        model: safeModel,
      });
    } catch (err) {
      const formatted = formatGeminiError(err);
      res.status(formatted.status).json({ error: formatted.message });
    }
  });

  /**
   * Multi-Turn Studio Copilot Chatbot (`ai.chats.create` + `chat.sendMessage`)
   * Supports `gemini-3.8-flash` (default), `gemini-3.1-flash-lite`, `gemini-4-argon`, and `gemini-4-carbon`.
   */
  app.post('/api/chat/message', async (req, res) => {
    try {
      const {
        message,
        history = [],
        model = 'gemini-3.8-flash',
        rolePreset = 'director',
        projectContext = '',
      } = req.body as {
        message?: string;
        history?: Array<{ role: 'user' | 'model'; text: string }>;
        model?: string;
        rolePreset?: string;
        projectContext?: string;
      };

      if (!message || !message.trim()) {
        res.status(400).json({ error: 'Enter a message to send to Studio Copilot.' });
        return;
      }

      const allowedModels = [
        'gemini-3.8-flash',
        'gemini-3.1-flash-lite',
        'gemini-4-argon',
        'gemini-4-carbon',
      ];
      const safeModel = allowedModels.includes(model) ? model : 'gemini-3.8-flash';

      const roleInstructions: Record<string, string> = {
        director:
          'You are the Principal Film Director and Story Editor inside OpusCraft Studio. Give sharp, concrete guidance on pacing, camera focal lengths, J-cuts, ShotBench framing, and narration clarity.',
        researcher:
          'You are a Quantitative Fact-Check Producer inside OpusCraft Studio. Stress-test claims, suggest primary scientific/financial metrics, and tighten original creator theses.',
        growth:
          'You are a Multi-Platform Distribution Strategist for YouTube Long-Form/Shorts, Instagram Reels, and X Video. Optimize retention hooks, 9:16 safe-zone captions, and C2PA/SGI compliance.',
      };

      const baseInstruction = roleInstructions[rolePreset] ?? roleInstructions.director;
      const systemInstruction = projectContext
        ? `${baseInstruction}\n\nActive Studio Project Context:\n${projectContext}\nKeep answers concise, actionable, and structured.`
        : `${baseInstruction}\nKeep answers concise, actionable, and structured.`;

      const formattedHistory = Array.isArray(history)
        ? history
            .filter((item) => item && typeof item.text === 'string' && item.text.trim())
            .map((item) => ({
              role: item.role === 'model' ? ('model' as const) : ('user' as const),
              parts: [{ text: item.text }],
            }))
        : [];

      const ai = getGenAIClient();
      const chat = ai.chats.create({
        model: safeModel,
        history: formattedHistory,
        config: {
          systemInstruction,
        },
      });

      const response = await chat.sendMessage({
        message: message.trim(),
      });

      res.json({
        reply: (response.text ?? '').trim(),
        model: safeModel,
      });
    } catch (err) {
      const formatted = formatGeminiError(err);
      res.status(formatted.status).json({ error: formatted.message });
    }
  });

  /**
   * 6-Agent `/swarm` Production & Monetization Fanout (`gemini-3.8-flash`)
   * Generates grounded 0-3s VVSA stop-scroll hook, syntactic loop tail, digital lead-magnet outline,
   * Pre-YPP affiliate block, and 50/50 Creator JV outreach pitch.
   */
  app.post('/api/swarm/execute', async (req, res) => {
    try {
      const { title, topicPrompt, creatorThesis, firstSceneNarration, lastSceneNarration } =
        req.body as {
          title?: string;
          topicPrompt?: string;
          creatorThesis?: string;
          firstSceneNarration?: string;
          lastSceneNarration?: string;
        };

      if (!title || !creatorThesis) {
        res.status(400).json({ error: 'Project title and creator thesis are required for /swarm.' });
        return;
      }

      const rawKey = (process.env.GEMINI_API_KEY ?? '').trim();
      if (!rawKey || rawKey === 'MY_GEMINI_API_KEY') {
        res.json({ ok: true, enrichment: null, mode: 'deterministic' });
        return;
      }

      const ai = getGenAIClient();
      const generatePromise = ai.models.generateContent({
        model: 'gemini-3.8-flash',
        contents: `Execute a 6-agent production and monetization swarm for this video project:\nTitle: ${title}\nTopic: ${topicPrompt}\nCreator Thesis: ${creatorThesis}\nOpening Scene Narration: ${firstSceneNarration}\nClosing Scene Narration: ${lastSceneNarration}`,
        config: {
          thinkingConfig: { thinkingLevel: ThinkingLevel.LOW },
          systemInstruction:
            'You are the 6-Agent OpusCraft Swarm Orchestrator. Produce: (1) sharpHookOpening (16-24 words starting with a concrete number or pattern-interrupt question for 0-3s VVSA retention), (2) seamlessLoopTail (16-24 words ending with an open syntactic bridge like "— which is exactly why..." that flows directly into sharpHookOpening), (3) leadMagnetTitle (executive technical playbook title), (4) leadMagnetOutline (4 concrete chapter bullets), (5) affiliateDescBlock (clean YouTube description resource & partner stack block), (6) partnerPitchSubject and partnerPitchBody (concise 50/50 creator joint-venture outreach pitch), and (7) xOrganicThreadHook (high-engagement X video post).',
          responseMimeType: 'application/json',
          responseSchema: {
            type: Type.OBJECT,
            properties: {
              sharpHookOpening: { type: Type.STRING },
              seamlessLoopTail: { type: Type.STRING },
              leadMagnetTitle: { type: Type.STRING },
              leadMagnetOutline: {
                type: Type.ARRAY,
                items: { type: Type.STRING },
              },
              affiliateDescBlock: { type: Type.STRING },
              partnerPitchSubject: { type: Type.STRING },
              partnerPitchBody: { type: Type.STRING },
              xOrganicThreadHook: { type: Type.STRING },
            },
            required: [
              'sharpHookOpening',
              'seamlessLoopTail',
              'leadMagnetTitle',
              'leadMagnetOutline',
              'affiliateDescBlock',
              'partnerPitchSubject',
              'partnerPitchBody',
              'xOrganicThreadHook',
            ],
          },
        },
      });

      const timeoutPromise = new Promise<null>((resolve) => {
        setTimeout(() => resolve(null), 3500);
      });

      const response = await Promise.race([
        generatePromise.catch(() => null),
        timeoutPromise,
      ]);
      if (!response) {
        res.json({ ok: true, enrichment: null, mode: 'deterministic' });
        return;
      }

      const parsed = JSON.parse((response.text ?? '{}').trim());
      res.json({ ok: true, enrichment: parsed, mode: 'gemini-3.8-flash' });
    } catch {
      res.json({ ok: true, enrichment: null, mode: 'deterministic' });
    }
  });

  if (process.env.NODE_ENV !== 'production') {
    const { createServer: createViteServer } = await import('vite');
    const vite = await createViteServer({
      server: { middlewareMode: true },
      appType: 'spa',
    });
    app.use(vite.middlewares);
  } else {
    const distPath = path.join(__dirname, 'dist');
    app.use(express.static(distPath));
    app.get('*', (_req, res) => {
      res.sendFile(path.join(distPath, 'index.html'));
    });
  }

  const PORT = 3000;
  app.listen(PORT, '0.0.0.0', () => {
    console.log(`OpusCraft Studio server listening on http://localhost:${PORT}`);
  });
}

startServer();

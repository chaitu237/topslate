# 06 - AI model landscape for generative media (as of 2026-11-11)

Status: WORK IN PROGRESS. Checkpoint 1 (4 sources read). Sections marked TODO are not yet researched.
All prices in USD. Every price/limit carries the date read (2026-11-11 unless stated) and a source number.

## Summary

TODO (written last).

## Gemini corrections (checkpoint 1, verified against official docs)

All seven model names the prototype referenced exist on the Gemini API model list as read on 2026-11-11 [1][2][3][4]:

| Prototype name | Exists? | Status | Notes |
|---|---|---|---|
| `gemini-3.8-flash` | Yes | GA since 2026-09-02 | $0.75 in / $3.75 out per 1M tokens until 2026-12-01 or 2027-01-01, then $1.50 / $7.50 [2]. Free tier available. |
| `gemini-nano-banana-2.1` | Yes | GA since 2026-10-06 | $0.0336 (1K), $0.0504 (2K), $0.113 (4K) per image; batch is half [2]. No free tier. |
| `gemini-omni-1.2-flash` | Yes | GA since 2026-11-05 | Video with native audio, generation and editing up to 15 s. About $0.07/s at 720p, $0.023/s at 360p, $0.104/s at 1080p (upsampled), $0.209/s at 4K (upsampled) [2]. |
| `lyria-3-clip-preview` | Yes | Preview | 30 s clips, $0.04 per clip [2]. |
| `lyria-3-pro-preview` | Yes | Previous generation | $0.08 per song. Replacement is `lyria-3.5` (GA 2026-09-03, same price) [2][4]. |
| `gemini-3.5-transcribe` | Yes | GA since 2026-08-26 | Language detection, diarisation, word timestamps. $0.003/min audio in + $0.002/min text out [1][2]. |
| `gemini-3.8-flash-lite-tts` | Yes | GA since 2026-09-22 | 101 languages. About $0.0015 per 10 s of audio now, $0.003 after the price change [2]. |

Other Gemini facts that change the design:

- Veo is gone from the Gemini API. `veo-3.1-generate-preview`, `veo-3.1-fast-generate-preview` and `veo-3.1-lite-generate-preview` shut down 2026-10-22; the listed replacement is `gemini-omni-1.2-flash` (older Veo GA models point to "GA models on Gemini Enterprise Agent Platform") [4].
- Imagen is gone from the Gemini API. `imagen-4.0-*` shut down 2026-08-17; replacement is `gemini-nano-banana-2.1` [4].
- `gemini-omni-1.1-flash` auto-routes to 1.2 on 2026-12-03 [3][4].
- `gemini-3.1-flash-tts-preview`, `gemini-2.5-flash-preview-tts`, `gemini-2.5-pro-preview-tts` shut down 2026-11-17 [4].
- `gemini-2.5-pro` and `gemini-2.5-flash` route to newer models on 2026-12-01 [3][4].
- `temperature`, `top_p`, `top_k` were deprecated on 2026-07-21 [3]. Do not model them as required options.
- New top text models: `gemini-4-carbon` (GA 2026-11-10) and `gemini-4-argon` (GA 2026-10-13), $2 in / $10 out introductory, doubling later [2][3].
- Grounding with Google Search: 5,000 free requests per month, then $14 per 1,000, daily cap 1,500 [2].
- Deep research agents: `deep-research-preview-04-2026`, `deep-research-max-preview-04-2026` (Interactions API) [1][3].

## Sources (checkpoint 1)

1. https://aistudio.google.com/docs/models - Gemini API model list and IDs (redirect target of ai.google.dev/gemini-api/docs/models). Read 2026-11-11.
2. https://aistudio.google.com/docs/pricing - Gemini API pricing (first 100k characters read; Veo section, if any, in the unread tail). Read 2026-11-11.
3. https://aistudio.google.com/docs/changelog - Gemini API changelog, late 2025 to Nov 2026. Read 2026-11-11.
4. https://aistudio.google.com/docs/deprecations - Gemini API deprecation and shutdown table. Read 2026-11-11.

Total so far: 4

## Checkpoint 2 raw notes (16 sources read; to be folded into final sections)

Gemini API shape (all three use the Interactions API, `POST https://generativelanguage.googleapis.com/v1beta/interactions`, header `x-goog-api-key`):
- Video `gemini-omni-1.2-flash` [6]: `response_format` + `generation_config.video_config.task` in {text_to_video, image_to_video, reference_to_video, edit, extend}; duration "3s".."15s" (default 10s; interpolation/extension 3-10 s, extended total up to 30 s); resolution 360p/720p/1080p(upscaled)/4k(upscaled); aspect 16:9 or 9:16 only; up to 6 reference images (3 per character, 2 characters); first+last frame as two images; reference videos; `delivery: "uri"` then poll Files API; `background`/`store`/`stream` flags; `previous_interaction_id` for multi-turn edit. No negative prompt, no seed documented, no audio input, one video per turn. SynthID on all output. Editing uploaded video unavailable in EEA/CH/UK; images of minors not editable there; some recognisable people blocked.
- TTS `gemini-3.8-flash-tts` / `-flash-lite-tts` [15]: `response_format {type: audio}`, `generation_config.speech_config` ([{voice:"Kore"}] or {speakers:[...]}, max 2 speakers); 30 prebuilt voices + extended library (`GET /v1beta/voices`); voice design, replication (cloning from reference audio), remixing; `speech_metadata.style`; inline tags like `<laugh>`; streaming PCM 24 kHz 16-bit mono; WAV default. 130+/100+ languages incl. Hindi, Marathi, Tamil, Telugu, Bengali, Gujarati, Kannada, Malayalam, Punjabi, Odia, Assamese. No word timestamps documented.
- STT `gemini-3.5-transcribe` [16]: `generation_config.transcription_config` {language_codes, custom_vocabulary, mode: smart | verbatim{diarization_mode, timestamp_granularities:["word"]}}; 1 h max audio, 30 min with word timestamps or diarisation; up to 8 speakers; word annotations `word_info {text,start_offset,end_offset,speaker}`. Indian locales: hi, mr, bn, gu, kn, ml, te, pa, or, as, en-IN, sd. Tamil NOT in list.

Video landscape:
- Artificial Analysis text-to-video (with audio) top, undated but lists Nov 2026 releases [7]: Wan 3.0 (1175, $12/min), Utopai X (1170, no API), MiniMax H3 768p (1161, $4.80/min), Seedance 2.5 (1155, $34.12/min), Gemini Omni Flash 1.2 (1154, $6.26/min), FLUX 3 Max (1153, $8.70/min), HeyGen Video 1 (1152, $2.40/min), MiniMax H3 Max (1149, $9.60/min), SkyReels V4, FLUX 3, Seedance 2.0 (1136, $22.45/min), P-Video-2-Pro (1130, $5.70/min), Pika H3 Flex (1124, $2.10/min), Grok Imagine Video 1.5 (1057, $15/min), HappyHorse 1.1, Wan 2.7, Kling 3.0 Omni Pro (1020, $8.40/min), Kling 3.0 Pro (1000, $10.08/min), PixVerse V6 (982, $6.90/min), Veo 3.1 (964, $24/min).
- OpenAI Sora 2 / Videos API shut down 2026-09-24, no replacement (search results, multiple secondary sources; official page not yet read).
- fal prices [8]: FLUX 3 Max video $0.085/s; MiniMax H3 Max $0.05/s (Turbo $0.025/s); Kling v3 / O3 $0.14/s; Kling 2.5/2.6 $0.07/s; Grok Imagine Video $0.05/s; PixVerse V6 $0.005/s; Seedance 2.0 Fast $0.0112/1k tokens, Mini $0.007/1k tokens.
- Runway API [12]: 1 credit = $0.01. gen4.5 12 cr/s; gen4_turbo 5; aleph2 28; act_two 5; hosts third-party: kling_4 15.7 (720p) / 23.5 (1080p), kling_4_flash 9.4, wan3 5/10/20 (480/720/1080p), seedance2_5 20/30/68, h3_max 5/8, hailuo3 10/15, gemini_omni_flash_1.2 2/7/10/21, veo3.1 40 with audio.
- Aug 2026 vendor rate cards [9]: Veo 3.1 $0.40/s, Fast $0.10-0.12/s, Lite $0.05-0.08/s; Kling 3.0 Turbo ~ $0.11/s; MiniMax H3 $0.13/s (2K); LTX-2.3 Fast $0.06-0.24/s, Pro $0.08-0.32/s; Pruna P-Video $0.02-0.04/s; Seedance 2.x billed per token.
- BFL [14]: FLUX 3 Video $0.15/s HD, $0.24/s FHD, Draft $0.06/s.

Image:
- AA text-to-image top [13]: GPT Image 2.6 Sunburst (1261, ~$211/1k at max), GPT Image 2.5, GPT Image 2 (1190), Nano Banana 2.1 (1176, $33.60/1k), MAI-Image-2.6 (1170), Grok Imagine Image 2.0 (1168), Nano Banana 2 (1143), Seedream 5.5 (1135, $19.50/1k), Meta Muse Image (1128, $10/1k), Nano Banana Pro (1120), FLUX 3 Image (1115, $48/1k), Qwen-Image-3.0-Pro (1096), Qwen-Image-2.1 (1046, open weights), FLUX 3 Image Klein (1043, $9/1k, open weights).
- OpenAI [10]: gpt-image-2 / 2.5 / 2.6 (flare, sunburst): $8 image in, $30 image out per 1M tokens; gpt-image-1-mini $2.50/$8.
- BFL [14]: FLUX 3 Image $0.048 (1K), $0.10 (2K); Klein $0.009 (1K); FLUX.2 pro $0.03/MP; Kontext pro $0.04.

Speech / STT:
- ElevenLabs API [11]: TTS v3 and Multilingual v2 $0.08/1k chars; Flash/Turbo $0.04/1k; Scribe v2/v3 $0.20/h; Music $0.15/min; SFX $0.12/min; Voice Isolator $0.12/min; Dubbing v2 $2.20/min. Music commercial use needs Starter plan or higher.
- OpenAI [10]: gpt-4o-mini-tts $0.60/1M text in + $12/1M audio out; tts-1 $15/1M chars; gpt-4o-transcribe $0.006/min; gpt-4o-transcribe-diarize $0.006/min; gpt-4o-mini-transcribe $0.003/min; whisper $0.006/min.

Text: OpenAI gpt-5.6-sol $4/$20, terra $2/$12, luna $0.20/$1.20; web search $10 per 1k calls [10].

Sources 5-16:
5. https://aistudio.google.com/docs/video - Gemini video landing page (Omni Flash summary, Veo shutdown note).
6. https://aistudio.google.com/docs/omni - Gemini Omni Flash API guide (first 100k chars).
7. https://artificialanalysis.ai/video/leaderboard/text-to-video - AA text-to-video leaderboard (undated).
8. https://fal.ai/pricing - fal model and GPU prices.
9. https://invideo.io/blog/ai-video-model-pricing - Vendor per-second rate cards, dated 2026-08-06 (secondary).
10. https://developers.openai.com/api/docs/pricing - OpenAI API pricing.
11. https://elevenlabs.io/pricing/api - ElevenLabs API pricing.
12. https://docs.dev.runwayml.com/guides/pricing/ - Runway API pricing (incl. third-party models).
13. https://artificialanalysis.ai/image/leaderboard/text-to-image - AA text-to-image leaderboard.
14. https://bfl.ai/pricing - Black Forest Labs pricing.
15. https://aistudio.google.com/docs/speech-generation - Gemini TTS guide.
16. https://aistudio.google.com/docs/transcription - Gemini 3.5 Transcribe guide.

Total so far: 16

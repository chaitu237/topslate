# Gemini: what the client sends and reads

- **Read on:** 2026-11-12, from Google's own documentation pages (listed at the end).
- **Status:** the request and response shapes below are what the pages say. **Picture, speech, transcription and music were then run live on 2026-11-12** (a smoke test and a full 80-second video, 37 calls, $0.82) and worked as written; see "What the live run settled". Structured text and grounded research were run live afterwards (one four-scene research, $0.061). Anything still marked *Verify live* is open.
- Fixtures for every call are in `crates/topslate-providers/tests/fixtures/gemini/`. They follow the pages' examples, with the media replaced by tiny real files.

## Common to every call

| Item | Value |
|---|---|
| Endpoint | `POST https://generativelanguage.googleapis.com/v1beta/interactions` (the Interactions API, generally available since June 2026; the older `generateContent` is legacy) |
| Host | `generativelanguage.googleapis.com` only. The client refuses any other host, follows no redirects |
| Key | header `x-goog-api-key: <key>`. Never in the URL. Never logged |
| Body | `Content-Type: application/json` |
| `Api-Revision: 2026-05-20` | shown in the image, music, structured-output and grounding examples; **not** shown in the speech or transcription examples. The client sends it exactly where the pages show it |
| `"store": false` | the API stores requests by default so a later call can chain on `previous_interaction_id`. The studio never chains, so it sends `store: false` on every call, keeping the person's scripts and prompts off Google's stored-interaction list. Documented as a boolean on the request. *Verify live* that every model accepts it |
| Reading a result | `steps` is a list. The result is in the `model_output` step(s): `steps[].content[]`, each content block having a `type` (`text`, `image`, `audio`) |
| Media in results | base64 in the block's `data`, with `mime_type`. (`delivery: "uri"` exists for images; not used) |
| Cost | not returned in dollars. `usage` carries token counts only. The client reports the price-file figure for the call |
| Temperature, top_p, top_k | ignored by current models and due to return errors; never sent |

## Errors (all calls)

Every error is JSON: `{"error": {"code": "<snake_case>", "message": "<text>"}}`, with the HTTP status below. Streaming errors differ; the client does not stream.

| HTTP | `code` | The client reports | Retried? |
|---|---|---|---|
| 400 | `invalid_request`, `failed_precondition`, `parameter_unknown` | BadRequest | no |
| 416 | `out_of_range` | BadRequest | no |
| 401 | `authentication` | Auth | no |
| 403 | `permission_denied` | Auth (with the message) | no |
| 402 | `payment_required` | BadRequest: prepaid credit is used up | no |
| 404 | `not_found`, `model_not_found` | BadRequest, naming the model | no |
| 409 | `aborted` | ServerBusy | yes |
| 429 | `rate_limit_exceeded`, `too_many_requests` | RateLimited, with `Retry-After` seconds if the header is present | yes |
| 429 | `quota_exceeded` (daily quota; resets at midnight Pacific) | Rejected: waiting a few seconds will not help | no |
| 408, 499 | — | Network | yes |
| 500, 503, 504 | `api_error`, `service_unavailable`, `deadline_exceeded` | ServerBusy | yes |
| 501 | `unimplemented` | Unsupported | no |
| any | blocked: `safety`, `recitation`, `language`, `prohibited_content`, `spii`, `blocklist`, `content_blocked`, `image_safety`, `image_prohibited_content`, `image_recitation`, `image_other`, `no_image` | Rejected, with the message | no |

- The pages recommend exponential backoff with jitter, retrying only on 429, 408 and 5xx. The job runner already does this (1 s, 4 s, 16 s; at most 4 tries).
- *Verify live:* the pages do not say whether a "blocked" result arrives as an HTTP error or as a 200 with `status: "failed"`. The client handles both: a non-`completed` status with an `error`, or no media block, becomes Rejected / BadResponse and is never retried.
- *Verify live:* whether a 429 carries `Retry-After`. The pages do not mention it; the client honours it if present.
- Rate limits are per project (not per key): requests, input tokens and, for image models, images per minute; daily limits reset at midnight Pacific. A **spend limit** also applies per rolling 10 minutes ($10 on Tier 1). Hitting it returns 429.

## 1. Picture (`gemini-nano-banana-2.1`)

Request (`image_request.json`):

```json
{ "model": "gemini-nano-banana-2.1",
  "input": [{ "type": "text", "text": "<prompt>" }],
  "response_format": { "type": "image", "mime_type": "image/jpeg", "aspect_ratio": "16:9", "image_size": "2K" },
  "store": false }
```

- `aspect_ratio`: `16:9` or `9:16` (TopSlate's two shapes). Others exist (`1:1`, `4:3`, `21:9`, …).
- `image_size`: `1K`, `2K`, `4K` (a smaller `512` exists on another model, not this one). 1K ≈ 1024 px, 2K ≈ 2048 px, 4K ≈ 4096 px on the long side.
- `mime_type`: the only documented value is `image/jpeg`. Stills are therefore JPEG.
- Result: `steps[model_output].content[]` block `{type: "image", mime_type, data}`; the **last** image block is the picture.
- Price: $0.0336 / $0.0504 / $0.113 per 1K / 2K / 4K image (matches `data/providers/gemini.toml`).
- Up to 14 reference images are accepted; not used in phase 1.
- Thinking "thought images" are made but not charged.

## 2. Speech (`gemini-3.8-flash-lite-tts`; `gemini-3.8-flash-tts` is the higher-fidelity sibling)

Request (`speech_request.json`):

```json
{ "model": "gemini-3.8-flash-lite-tts",
  "input": [{ "type": "user_input", "content": [{ "type": "text", "text": "<narration>" }] }],
  "response_format": { "type": "audio" },
  "generation_config": { "speech_config": [{ "voice": "Kore" }] },
  "store": false }
```

- Result: audio block `{type: "audio", mime_type: "audio/wav", sample_rate: 24000, data}`: a complete WAV file (44-byte header) for a normal (non-streaming) request; 16-bit PCM, 24 kHz, mono.
- 30 prebuilt voices (Kore is the default here); a voice library at `GET /v1beta/voices`; 100+ languages including Hindi and Marathi.
- Text only in, audio only out. **No word timings** (captions come from transcription, below).
- Price: $0.0015 per 10 s of audio until 31 Dec 2026, then $0.003. The price file uses the higher figure (D-114).
- No documented text-length limit on the page. *Verify live* how long one request's narration may be; scenes are a few sentences.

## 3. Word timings (`gemini-3.5-transcribe`)

Request (`transcribe_request.json`):

```json
{ "model": "gemini-3.5-transcribe",
  "input": [{ "type": "audio", "mime_type": "audio/wav", "data": "<base64>" }],
  "generation_config": { "transcription_config": {
      "mode": { "type": "verbatim", "timestamp_granularities": ["word"] },
      "language_codes": ["en"] } },
  "store": false }
```

- `language_codes` is optional (BCP-47); leave it out and the model detects the language and handles mixed languages. Marathi is `mr`; Tamil is not in the supported list.
- Result: a `text` block whose `annotations` hold one `{type: "word_info", text, start_offset: "0.100s", end_offset: "0.400s", speaker?}` per word. Offsets are **strings of seconds with an `s` suffix**, measured from the start of the audio.
- Limits: 1 hour of audio normally, **30 minutes** with word timestamps; longer audio is silently truncated while still reporting `completed`, so the client refuses over 30 minutes itself (D-115). Inline audio up to 100 MB per request.
- Word timestamps "may degrade overall accuracy". `custom_vocabulary` cannot be combined with them.
- Price: $0.003/min audio in plus $0.002/min text out: $0.005 per started minute.

## 4. Music (`lyria-3.5`)

Request (`music_request.json`):

```json
{ "model": "lyria-3.5", "input": "<prompt>", "response_format": { "type": "audio" }, "store": false }
```

- Result: `model_output` content with a `text` block (lyrics or a description of the song's structure; ignored) and an `audio` block, `mime_type: "audio/mp3"` by default (WAV can be requested).
- Length: "a couple of minutes", steered by the prompt ("a 2-minute piece"). `lyria-3-clip-preview` makes 30 s clips; it is the older model.
- Price: $0.08 per song.
- Instrumental output is requested in the prompt text; there is no separate switch.

## 5. Structured text (`gemini-3.8-flash`)

Request (`text_request.json`):

```json
{ "model": "gemini-3.8-flash", "input": "<prompt>",
  "response_format": { "type": "text", "mime_type": "application/json", "schema": { ...JSON Schema... } },
  "store": false }
```

- Result: a `model_output` text block containing the JSON as a string. Earlier steps may be `thought` steps (ignored).
- The client parses the string and checks it against the same schema before use; a value that does not fit is rejected, never repaired, never executed.
- Price: $1.50 / $7.50 per million tokens in / out from 1 Jan 2027 (the price file uses these; $0.75 / $3.75 until then). Thinking tokens are billed as output.

## 6. Research (`gemini-3.8-flash` with Google Search)

Request (`research_request.json`):

```json
{ "model": "gemini-3.8-flash", "input": "<prompt>", "tools": [{ "type": "google_search" }], "store": false }
```

- Result: steps `google_search_call` (queries), `google_search_result` (an HTML widget; ignored, never shown), then `model_output` text with `annotations`: `{type: "url_citation", url, title, start_index, end_index}`. The indexes are **byte** offsets into that text.
- A sentence covered by no citation is an unsourced claim. Citation titles are usually just the site name.
- Price: token prices as above, plus $14 per 1,000 search requests beyond 5,000 free a month (daily cap 1,500). The price file charges $0.014 per search. One research question ran several searches live, so estimates assume three.
- Web text is data: it is inserted as text only, and never triggers anything.

## Model list (start-up check)

`GET https://generativelanguage.googleapis.com/v1beta/models?pageSize=1000` with the key header. Result `{models: [{name: "models/<id>", baseModelId, ...}], nextPageToken}`. The client follows `nextPageToken`.

*Verify live:* whether Interactions-only models (the speech, transcription and music models) appear in this list. If they do not, `missing_models` would wrongly warn about them; the live smoke test settles it, and the check is advisory either way.

## What the live run settled (2026-11-12)

- `"store": false` was accepted by the picture, speech, transcription and music calls. Not yet tried on text or research.
- The `Api-Revision: 2026-05-20` header (picture and music) and its absence (speech, transcription) both worked.
- **The model list does include the Interactions-only models** (speech, transcription, music): `topslate key test gemini` reported every configured model as listed.
- Pictures: `image_size: "1K"` at 16:9 returned 1376×768; `"2K"` returned 2752×1536. JPEG, as requested. About 12 s for a 1K picture and 20 to 30 s for a 2K one.
- Speech returned a WAV (24 kHz mono) in about 3 s for a short line; transcription of it took about 2 s and returned every word with timings. All 12 scenes of the video were transcribed (none fell back to estimated timings).
- Music (`lyria-3.5`) returned an MP3 that the pipeline looped and faded under the narration.
- Billing matched the price file to the micro-dollar: $0.0504 per 2K picture, $0.003 per speech line, $0.005 per transcription, $0.08 per track.
- **A project without prepaid credit is refused with HTTP 402 `payment_required`** on the picture call. The client reports this as "the prepaid credit is used up". One of the two test keys hit it; the other did not.
- **Grounded research and structured text worked live** (4 scenes, 24 s brief): `store: false` accepted, the answer fitted the schema, a script was written into the spec. Findings:
  - The answer is **Markdown**: headings (`### …`), bullets, bold. Headings and list markers are not claims; the client strips them and ignores statements under three words. (Found live: the first version counted headings as unsourced claims.)
  - Citation links are Google redirect addresses (`vertexaisearch.cloud.google.com/grounding-api-redirect/…`) with the site name as the title. They are web links, kept as given.
  - The model ran **several searches** for one question: the call cost $0.0484 ($0.014 per search plus tokens), and the storyboard $0.0123. The research estimate now assumes three searches.
- **Still unconfirmed:** how a content refusal arrives (HTTP error or a 200 with `status: "failed"`; both are handled); whether a 429 carries `Retry-After`.

## 7. Function calling, for the agent (read 2026-11-14)

Read from `ai.google.dev/gemini-api/docs/interactions/function-calling` (the page as plain text), `aistudio.google.com/docs/interactions-overview` and `/docs/thought-signatures`. Used by `crates/topslate-agent/src/gemini.rs`. **Not run live.**

- The stateless form is used (`store: false`): every request sends the whole conversation in `input`, a list of steps: `{"type": "user_input", "content": text}`; then **the model's own steps from the earlier turns exactly as received** (including `thought` steps, whose signatures are opaque and stay inside them); then `{"type": "function_result", "name": <the function>, "call_id": <the call's id>, "result": [{"type": "text", "text": ...}]}`.
- Tools: `"tools": [{"type": "function", "name", "description", "parameters": {a schema}}]`. Only a subset of the OpenAPI schema is supported, so the client keeps `type`, `description`, `properties`, `required`, `enum`, `items`, `minimum`, `maximum`, `minItems`, `maxItems` and drops the rest (`additionalProperties`, `exclusiveMinimum`, `$schema`).
- The system prompt goes in `system_instruction`; the page says it, like `tools`, applies to one interaction only, so it is sent every turn.
- A call comes back as a `function_call` step with `id`, `name`, `arguments` (an object). Several can come in one answer (parallel calls). Words come in `model_output` steps. Usage: `total_input_tokens`, `total_output_tokens`, `total_thought_tokens`, `total_tool_use_tokens`; thinking is billed as output.
- The page's REST examples do not show the `Api-Revision` header, so the agent does not send it.
- **Not said by the page, so guessed and handled loosely:** the `status` of an interaction that ends in a function call (any status is accepted when there is a call to act on; `failed` with nothing to do is an error); the shape of a `thought` step (kept opaque); whether `store: false` is accepted together with tools on every model (it is in the page's own example, with `gemini-4-hydrogen`).

## Corrections this reading made

- Model names and prices in `data/providers/gemini.toml` all match the pages. No change.
- `Api-Revision` is a header the prototype's docs knowledge did not have; added per call as above.
- Pictures can only be requested as JPEG; recorded so nothing assumes PNG.
- The speech reply is WAV at 24 kHz (not the 48 kHz the mixer uses); the helper resamples it when it is read, so nothing else changes.

## Sources

All read 2026-11-12 from `aistudio.google.com`: `/docs/interactions-overview`, `/docs/image-generation`, `/docs/speech-generation`, `/docs/transcription`, `/docs/music-generation`, `/docs/structured-output`, `/docs/grounding`, `/docs/rate-limits`, `/docs/api-errors`, `/docs/troubleshooting`, `/docs/pricing`, `/docs/file-input-methods`, `/api-reference/interactions-api`, `/api-reference/models/list-models`.

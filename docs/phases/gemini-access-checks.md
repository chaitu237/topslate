# Live checks with the gemini-access scripts

Date: 2026-11-12. Run one at a time from `~/Downloads/gemini-access/scripts`, on project `striped-acrobat-507513-f4` (Vertex AI route, gcloud login). Total spend: well under $1 (the free-trial credit applies). These scripts use a different route from our engine (Vertex with a gcloud token, not the Gemini API with a key), so they cross-check models, prices and shapes; they do not exercise our code.

| # | Script | Result |
|---|---|---|
| 1 | `gemini_meta.sh` | All 17 listed models exist (GA or preview), including the three our price file uses: `gemini-nano-banana-2.1`, `gemini-3.8-flash-lite-tts`, `gemini-3.8-flash` |
| 2 | `gemini_families.sh` | 34 Gemini-family models listed. Imagen 3/4, Veo 3/3.1, Gemma 3, Chirp 3, older embeddings: all 404 for this project |
| 3 | `gemini_test.sh` | 14 of 20 models answered. 404 for `gemini-1.5-pro-002`, `gemini-2.5-flash-preview-04-17`, `gemini-2.5-pro-exp-03-25`, `gemini-3.1-flash-image-preview` (retired models: real churn). `gemini-omni-1.1-flash-preview` works only through the Interactions API. `gemini-3.5-live-translate-preview` hit a per-minute quota |
| 4 | `gemini_test2.sh` | Embeddings return 3072 numbers. Both speech models return WAV |
| 5 | `test_image_transcribe.sh` | Three image models return pictures. Both transcription models work. **The transcript included the words "Say clearly", so the speech model read the instruction aloud** |
| 6 | `lyria.sh` (clip model) | A 31 s stereo MP3 at 192 kbps |
| 7 | `multimodal_test.py` | The 4 s test video was described correctly |
| 8 | `costing_report.sh` | A 1K picture used 1,120 output tokens: 1,120 × $30 per million = $0.0336, **the figure in our price file**. `gemini-3.8-flash` used 651 thinking tokens for a 6-token reply |
| 9 | `billing_today.sh` | The billing export table does not exist yet (as the README says), so actual charges could not be read |
| – | `cost_estimate.py` | Not run: local arithmetic over a fixed earlier-day usage list |
| – | `services_test.sh` | Deliberately not run: it creates and deletes cloud resources in the dev project and does not test the engine |

## What this means for us

1. **Speech prompts:** never put directions ("say cheerfully", "say clearly") in the text sent to the speech model; they may be spoken. Our pipeline sends only the narration, but any future "voice style" feature needs a separate field or a check.
2. **Price file confirmed** for pictures. Speech, music and text prices were not independently re-derived here; billing data is needed for that.
3. **Churn is real and fast:** four of the models these scripts name were already gone. A second provider, and model names kept in data files, stay on the list.
4. **Not verified:** actual money charged (no billing export yet), our own engine on this route, and rate limits under load.

Overwritten by the scripts and backed up first (in the session scratchpad): three `outputs/*_image.png`, `costing_report.csv`, `cost_estimate_today.csv`.

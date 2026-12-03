# Market report: validation, and a strategy we can test

Date: 2026-11-12. Status: proposal for the owner, nothing built from it.
Input: `AI content studio_ market scope report.pdf` (23 pages, dated 12 Nov 2026).
Builds on: `2026-11-12-open-platform-strategy.md` (layers, roadmap R1–R8) and decision D-121 (open source, no paid model now).

## 1. Verdict

The report is careful and honest about its own limits, and most of what I could check is right. Three things matter more than the rest:

1. **Its central gap is already partly taken.** The report says no open-source project offers approval gates or cost before spending. OpenMontage's own README says it does both: gates that "pause for your sign-off" at proposal, script, scene plan, assets and publish; estimate, reserve and reconcile of spend; a $0.50 per-action approval threshold; a $10 default cap; a storyboard contact sheet with per-asset cost; a zero-key demo. So "gates and cost before spend" is table stakes, not a wedge. What is still open is *how well* it is done (section 4).
2. **Its business model is the opposite of ours.** It assumes a paid Mac licence ($9/$19 a month, founders' licence, trial). We decided on open source with no paid model now (D-121). Its market-size section therefore measures a business we are not running. Its *evidence about users and competitors* is still useful.
3. **Its demand evidence shows interest, not payment.** GitHub stars (MoneyPrinterTurbo 142.8k, OpenMontage 79.9k) show many people want to try this. They say nothing about who would pay, or who would still be using it in a month.

## 2. What I checked, and what I found

| Claim in the report | How I checked | Result |
|---|---|---|
| Star counts for 8 projects (OpenMontage 79.9k, MoneyPrinterTurbo 142.8k, Remotion 72.7k, ArtCraft 40.8k, etc.) | GitHub API, 12 Nov 2026 | **Match** (79,907 / 142,779 / 72,706 / 40,779 / 45,962 LosslessCut …) |
| Licences: OpenMontage AGPLv3, MoneyPrinterTurbo MIT, ArtCraft Apache-2.0 | GitHub API | **Match.** Remotion shows "other" (custom licence), as the report implies |
| SAM arithmetic (75,000 / 187,500 / 490,000 payers; $9.0M / $28.1M / $88.2M; year-3 customers and revenue) | Recomputed | **Correct.** Every inputs-to-outputs step is right. The inputs are the author's own assumptions (the report says so) |
| "Nine named firms report more than $3.4B" | Summed the nine figures | **$3.39B.** Rounding; no effect on the conclusion |
| Adobe/Harris Poll: 2,000+ US creators, 78% say AI sped growth | Fetched Adobe's page | **Match** |
| 47% gave up mid-project; 27% of those because one part could not be changed without redoing the rest | Fetched Adobe's page | **Match, with a reading note:** 27% is *of the 47%*, so about 13% of AI-using creators overall |
| "77% want the final decision to stay human" | Fetched Adobe's page | **Not found** on the page I could fetch. Unverified |
| YouTube renamed "repetitious" to "inauthentic content", 15 Jul 2025 | YouTube's own help page | **Match.** The page says "repetitive or mass-produced" and "generic" |
| YouTube "split it into three types, 16 Jul 2026"; 5.9M-subscriber channels removed | YouTube's help page | **Not on the official page.** The report cites press. Unverified |
| Per-video cost $0.45–0.53 for a 60 s stills-based video | Our price file (read from Google's page 11 Nov) and our real run | **Same order, slightly low.** Our real run made a 71 s video for **$0.7808** (equal to the estimate), about $0.66 a minute. The report's TTS price ($0.00225 per 10 s) differs from the model we use ($0.0015, rising to $0.003 on 1 Jan 2027); either way speech is a rounding error against pictures |
| Competitor prices, revenue, valuations (Runway, Higgsfield, OpusClip …) | Not checked (paywalled or third-party; the report labels these) | **Unverified.** Fine for a scale check, not for decisions |
| "No cloud rival shows the provider price before a paid step" | Not checked | **Plausible, unverified.** Irrelevant to open-source rivals (see 1) |
| EU AI Act Art. 50 from 2 Aug 2026; C2PA read by TikTok | Not checked | **Unverified.** Legal review needed before relying on it |

What I could not check: the paywalled market reports, company revenue, the Reddit and X view counts, and any survey I could not open. Treat those as the report's claims, not facts.

## 3. What the report gets right and we should use

- **The Adobe finding is the best sentence in the report.** Creators quit when "one part could not be changed without redoing the rest". That is exactly what our engine is built to avoid: a spec file where each scene is separate, and jobs that are reused when nothing changed (a second run of our real project spent **$0**).
- **Model churn is a real, dated risk** (Imagen 3 shut Nov 2025, Veo 2/3.0 Jun 2026, Imagen 4 Aug 2026, TTS price doubling Jan 2027). Our providers sit behind traits and prices live in a data file, but we have **one provider**. A second adapter is a hard requirement, not a nice-to-have.
- **Platform originality rules are real.** YouTube's help page confirms the wording. A research step that cites sources and a human approval step are the right answer; "autopilot channels" is the wrong thing to sell.
- **Key setup is the biggest drop-off for non-technical users** (the report's own High risk). It also undercuts the report's assumption that 20–35% of payers will "bring a key". We should not size anything on that number.
- **Long-to-short clipping is proven demand** (OpusClip, Vizard). OpenMontage already ships *Clip Factory* and *Podcast Repurpose* pipelines, so it is not empty.

## 4. The real competitive picture (checked against OpenMontage's README)

OpenMontage is the project to beat, and it is moving fast: created 29 Mar 2026, 79.9k stars, 10.7k forks, 100+ contributors, 10+ pipelines, 100+ tools, 60+ providers, 700+ skill files. It is also built the opposite way from us:

| | OpenMontage | This project |
|---|---|---|
| Shape | Instructions (markdown "director skills") that a coding agent follows | A typed engine with a spec file; the agent is optional |
| Needs | Python 3.10+, Node 22+, FFmpeg, a coding assistant | One binary and a ~6 MB media helper |
| Packaged release | None (0 GitHub releases; clone and `make setup`) | A CLI today; app planned |
| Gates and budget | Enforced by a checkpoint writer and agent rules | Enforced in the engine, same behaviour from CLI, app or agent; tested with caps that stop *before* a call |
| Changing one scene | README does not describe it | Per-scene jobs; unchanged work costs $0 |
| Output quality control | Post-render review by the agent, "slideshow risk" scoring | Measured loudness to −14 LUFS and true peak, checked by independent ffprobe; reference-image tests |
| Licence | AGPL-3.0 (strong copyleft) | To choose; recommended Apache-2.0 OR MIT |
| Breadth | Very wide | Narrow: stills, voice, music, captions, research |

Two consequences. **We cannot win on breadth**, and should not try. And **we must not copy its code** (AGPL would force the whole project to AGPL); ideas and behaviour are free to learn from, code is not.

ArtCraft/FilmCraft (Apache-2.0, Rust, 40.8k and 18.1k stars) stays the other reference point, covered in the earlier strategy document (roadmap step R2: measure it against our engine before committing to either).

## 5. Direction

**Be the build system for video, not another pipeline of prompts.**

A software build system does four things people rely on without noticing: it rebuilds only what changed, it is predictable, it refuses to do unsafe things, and anything can drive it (a person, a script, an agent). Today's AI video tools do none of that well. Creators redo everything after a small change, and cost and quality are uncertain. Our engine already does those four things at small scale. The strategy is to make them the product.

In one sentence: **"Change one line, get a new video in minutes for cents, and know the cost before you press go."**

Why this suits a free, open-source project:

- It is a *quality of the engine*, so it keeps its value when providers, models and prices change under it.
- It does not need us to out-build OpenMontage's 60 providers. A thin, well-tested core with a clear plug-in surface is something volunteers can extend (D-121, layers L0–L9).
- It stays honest: every part is measurable, so we can test whether it is true.

What I would **not** do: chase avatars, enterprise, teams, or "autopilot channels" (the report's own Poor and Risky segments), and not price anything until D-121 is revisited.

### Who it is for first

The report's wedge segment stands, with one change: **explainer and educational creators who publish several researched videos a week, and developer-creators**. Add one we have an unfair reason to test: **Hindi/Marathi creators** (section 6, H6). Keep Mac-first for the app, but keep the engine and CLI portable.

## 6. Hypotheses to test

Each one has a cheap test, a number that counts as success, and a result that makes us drop it. None needs new product features first; most need only what exists plus a stopwatch.

| # | Hypothesis | Test | Success | Drop it if |
|---|---|---|---|---|
| H1 | **Edit loop.** Changing one scene is much faster and cheaper than redoing the video | On the 71 s sample, make 3 edits (reword a line, swap a picture, change the voice). Record time and dollars for each. Then do the same 3 edits with OpenMontage and with one cloud tool | Ours ≤ 5 min and ≤ $0.15 per edit, and at least 3× better than the best rival on time or cost | A rival is within 1.5× |
| H2 | **Cost certainty.** The estimate matches the bill, and a cap cannot be crossed | Run 20 varied specs live (about $10). Record estimate vs actual. Add fault injection: provider slow, provider 429, cap exactly hit | Estimate within ±10% on ≥ 95% of runs; zero overspend in every fault case | Any run overspends the cap |
| H3 | **First video with no key.** A stranger sees a watchable video fast | Fresh Mac account (or the owner's non-technical friend): download, run, play. Time it | ≤ 3 min to a playing video, no help | > 10 min, or help needed |
| H4 | **Speed of the engine itself** is a real advantage | Benchmark our renderer against Remotion (and FFmpeg-only) on the same 10-minute spec: time, memory | Equal or faster, at lower memory (we measured 8.3× real time at 887 MB) | Much slower than Remotion |
| H5 | **Trust.** A cited-research step plus an approval step makes creators less afraid of originality rules | 8–10 interviews with explainer creators (show the research output and the approval gate; ask what they would change before posting). Add a "sameness check" mock only if they ask for it | ≥ 6 say they would use it and name a concrete video they would have done differently | Fewer than 3 care |
| H6 | **Indian-language quality.** Marathi/Hindi narration and word-timed captions are good enough to publish | Generate the same 60 s script in Marathi, Hindi and English. Native speakers score pronunciation, tone and caption timing 1–5 | Mean ≥ 4 in Hindi and ≥ 3.5 in Marathi, with captions correct | Marathi < 3, or captions mis-split |
| H7 | **Hand-off to pro editors.** A spec can export to OTIO/EDL and open cleanly in Resolve or Kdenlive | Export 3 projects; open in Resolve (free) and Kdenlive; check cuts, audio, captions | All three open with no relinking; cuts within one frame | Needs manual repair |
| H8 | **Second provider.** Swapping providers needs no engine change | Write the smallest second adapter (a free or local model first), run H1–H2 through it | Adapter in < 2 days, no engine edits, all existing tests pass | The engine has to change |

Order, cheapest first and most decisive first: H4 and H8 (hours, local), H2 and H1 (a few dollars), H3 (an afternoon, a volunteer), H7 (a day), H5 and H6 (need people; start asking now).

## 7. How this changes the earlier roadmap

The earlier plan (R1 trust fixes → R2 engine decision → R3 offline path → R4 app → R5 open-source readiness → R6 intelligence/repurposing → R7 ecosystem → R8 reach) is still the right order. Adjustments:

- **R1 (fix the reproduced defects) comes first, unchanged.** H1 and H2 *depend* on it: findings 1, 2, 3 and 6 are about the spec being overwritten, stale revisions, spend caps under concurrency, and job reuse. Measuring the edit loop on an engine that can lose an edit would prove nothing.
- **Add a "measure" step (H1, H2, H4) between R1 and R2.** If H1 and H4 hold, R2 (compare with FilmCraft) is a decision between two good options. If they fail, we find out before building an app on top.
- **Pull the second provider (H8) into R3**, as the report asks, but as a test of the engine's design rather than a feature.
- **Move the originality/compliance pass to R6, after interviews (H5).** We should not build a "sameness check" because a report suggests it.
- **Open-source readiness (R5) now includes the licence choice.** Because of AGPL on the closest rival, Apache-2.0 OR MIT keeps us free to be embedded by others; this is a recommendation, not legal advice.

## 8. Risks specific to this direction

| Risk | Why it matters | What we do |
|---|---|---|
| "Faster edit loop" is invisible until someone has been burned | Creators do not search for it | Lead with a 30-second demo of change-one-line, not with architecture |
| OpenMontage adds per-scene reuse | It has the community and the speed | H1 tells us within days; if they match us, we lean on H2/H4/H7 and the no-dependency install |
| The engine is narrow (stills, voice, music, captions) | Rivals show real footage, avatars and 3D | Do not widen until H1–H4 pass; real footage and clipping come after (report item 4) |
| One provider today | A shutdown or price rise breaks us | H8 first |
| Marathi/Hindi quality is unknown | H6 could kill an attractive niche | Test it before telling anyone about it |
| Everything above is untested with real users | Stars are not users | H3 and H5 involve real people; no building past R3 without them |

## 9. Decisions for the owner

1. **Agree the direction** (build-system-for-video, section 5), or name the one you prefer instead.
2. **Agree to run H1, H2, H4, H8 first** (about $10 and a few days), before any app work.
3. **Confirm R1 (the defect fixes) starts next.** I have not started it; you have not approved it.
4. **Send your other references.** This document uses only the PDF and what I could check at the sources.
5. **Licence and public repository** (carried over from the earlier document). The report's pricing section is set aside until D-121 changes.

## 10. What stays unverified

Paywalled market reports; company revenue and valuations; the "77% want the final decision to stay human" figure; YouTube's July 2026 policy split; the EU AI Act and C2PA claims; Reddit and X view counts; whether rivals really lack per-scene reuse (OpenMontage's README is silent, which is not proof); Marathi/Hindi model quality; how the engine behaves on other Macs and with VoiceOver.

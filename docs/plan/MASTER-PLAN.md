# Master plan

Written 2026-11-12. This is the one plan for the project. It is written so that **any agent or person** (Haiku, Sonnet, Opus, Fable, or a human) can pick up the next task and finish it correctly without the conversation that produced it.

- **Where we are:** `docs/plan/PROGRESS.md` (the ledger). Run `scripts/plan.sh next`.
- **Why the plan is this plan:** `docs/superpowers/specs/2026-11-12-where-we-stand-gap-analysis-and-phases.md` and `docs/phases/measurements-2026-11-12.md`.
- **If this plan and anything else disagree, this plan wins**, except the owner's direct instructions and `docs/decisions/decision-log.md`.

---

## Part 1. What we are building, and what we are not

**Product in one line:** change one line of a script and get a new, checked video in under 30 seconds for about 5 cents, with the cost shown first, in English, Hindi and Marathi.

**How it wins:** not by doing more than other tools. By being the fastest, safest way from a script to a finished video and then to a changed one. Open source, Apache-2.0, no paid tier.

**In scope:** script to video with control; the edit loop; agent use (MCP); Indian-language quality; own footage and clipping; hand-off to editors.

**Out of scope. Do not build, even if it looks easy or a task seems to invite it:**
a full editor with colour grading and hundreds of effects; avatars or talking-head generation; scraping any website or reusing consumer sign-ins; watermark removal; publishing without the user's standing permission, without the platform's AI label, or without the originality checks (unattended work itself is in scope from Phase J: see `ROADMAP-6-MONTHS.md`, autonomy levels); a hosted service, accounts, teams or billing; our own video or image models.

If a task seems to need something out of scope, **stop and write it in the ledger as a question for the owner.**

---

## Part 2. The rules. These are not suggestions.

### 2.1 Order

1. Work **one task at a time**, in the order of `docs/plan/PROGRESS.md`. Run `scripts/plan.sh next` first.
2. Never start a task while an earlier one is open, unless the earlier one is marked `[!]` (waiting for the owner).
3. Never start a phase until the phase before it has passed its **exit test** and the owner has said yes in the ledger.
4. One task = one or more commits = one ledger line. No "while I am here" changes.

### 2.2 How every task is done (the loop)

1. **Read** the task's section here, then the files it names. Do not skim.
2. **Write the failing test first.** Run it. It must fail **for the reason the task describes** (not a typo, not a missing import). If it passes, the test is wrong: fix the test.
3. **Write the smallest change** that makes it pass.
4. **Run `scripts/check.sh`.** All of it must pass: formatting, lints, every test, licence checks, brand rule.
5. **Run `scripts/golden.sh`.** Every golden case must pass.
6. **Commit** with a message that says what changed and why, in plain words.
7. **Update the ledger**: mark the task `[x]`, add the commit id, the test names, and any decision you made (as `Ruling: what, why, cost if wrong`).
8. **Stop and report** if anything in section 2.6 applies.

A task is **not done** if any of these is true: a test was skipped or weakened to pass; `check.sh` or `golden.sh` is red; the change is not committed; the ledger is not updated; you are "fairly sure" rather than having seen the output.

### 2.3 Engineering standards (SDLC)

| Area | Rule |
|---|---|
| Language | Rust only in `crates/`. No new language without an owner decision. `unsafe` is forbidden (the build enforces it). |
| Tests | Every behaviour has a test that failed first. Tests use real code; stand-in providers only at the network boundary. Never delete or loosen a test to get green; if a test is wrong, say why in the commit. |
| Test count | The number of passing tests never goes down. Today: 268. |
| Errors | Messages are plain sentences a creator can act on. No panics on bad input; bad input is an error. |
| Money | No code path may call a paid provider without passing `check_budget` and the caps. An estimate must never be lower than what is then spent. |
| Files | Writes are atomic (write beside, flush, rename). Never overwrite a person's hand edit. |
| Time | All time is exact integers (`Flicks`). No floating-point time in the engine. |
| Data, not code | Models, prices, presets, prompts, limits live in `data/`. Never hard-code a model name or a price in Rust. |
| Dependencies | A new crate needs: a permissive licence that `cargo deny` accepts, a reason in the commit message, and no `unsafe` leaking into our code. Prefer the standard library. |
| Secrets | Keys live only in the Keychain. Never print, log, commit or paste a key. |
| Brand | The product name comes only from `brand.toml` through `topslate-brand`. |
| Reuse | Before copying or porting anything from another project, read `THIRD_PARTY_NOTICES/README.md`. Never copy from GPL, AGPL, non-commercial text, or a repo with no licence file. |
| Size of change | If a task grows past about 400 changed lines, stop and split it in the ledger. |
| Comments | Say why, not what. No comments describing the task or the conversation. |

### 2.4 Product standards (PDLC)

| Area | Rule |
|---|---|
| Evidence | A feature exists because a measurement, a verified gap, or the owner asked for it. Write which one in the commit. |
| Every feature has a number | Each task below has an acceptance test with a number or an exact behaviour. "Works" is not a result. |
| Honest reporting | Say what was measured, what was only read, and what is unverified. If a result is bad, report it as it is. |
| The owner decides | Scope, spending, names, licences, anything public, anything irreversible. Agents propose; the owner decides. |
| Users first | A creator who is not a programmer must be able to understand every message, option and report. |
| Accessibility | Nothing in the interface ships without a keyboard path and a screen-reader check (Phase E). |
| Indian languages | A change to captions, text or timing must be tested with Devanagari text as well as English. |
| No dark patterns | No telemetry, no hidden network calls, no auto-download of models, no surprise spending. |

### 2.5 Spending and downloads

- **Free by default.** Tests and golden cases use stand-in providers and cost nothing.
- **A real provider call needs the owner's yes for that task**, written in the ledger, with a dollar limit. Every task below that needs one says so and gives the limit. Never exceed it; never "top up".
- **Total real-spend budget for Phases A to C: $50** *(raised from $10 by the owner on 2026-11-13)*. Keep a running total in the ledger.
- **No downloads** (models, fonts, binaries, source trees) without the owner's yes for that item. Ordinary `cargo` dependencies that pass `cargo deny` are allowed.
- **Never** enter, create or move credentials. Never push, publish, or post anything.

### 2.6 When to stop and ask

Stop, write the situation in the ledger under "Questions for the owner", and end your turn, when:

1. The task needs spending, a download, a new language, or a new paid service not already approved.
2. The acceptance test cannot be met after **two honest attempts** at the cause (see Part 6).
3. The task as written contradicts the code, another task, or a rule here.
4. You would have to weaken a test, a cap, a check or a golden case to finish.
5. Anything irreversible: deleting user files, rewriting git history, changing the project file format without a migration.
6. You are not sure which of two reasonable readings is meant **and** the choice changes what a user sees or pays.

For small choices that do not change what a user sees or pays, **decide, write a `Ruling:` line, and continue.**

### 2.7 What never to touch

`docs/decisions/decision-log.md`, `docs/research/`, `prototype/`, `spikes/` (the owner's and history; read only). Other people's projects in other folders (read only). `samples/real-run/` (git-ignored outputs).

### 2.8 Any tool, any model, any moment

The work must survive a change of tool (Claude Code, Codex, Gemini CLI, Grok, Antigravity, or a person) at any moment.

- **One set of rules.** `AGENTS.md` is the source. `scripts/sync-agent-files.sh` copies it to the names other tools look for (`CLAUDE.md`, `GEMINI.md`, `GROK.md`, `.codex/`, `.gemini/`, `.grok/`, `.antigravity/`, `.agent/rules/`). `check.sh` fails if a copy differs. If a tool does not read any of these by itself, the owner pastes this as the first message: *"Read AGENTS.md in this folder and follow it exactly. Start with scripts/plan.sh start."*
- **The repository is the only memory.** No tool's private memory, chat history, skill or plugin may hold anything the next agent needs.
- **Start:** `scripts/plan.sh start` (next task, unfinished work, uncommitted changes, last commits).
- **During:** commit every time a step's tests pass. Before a long step, write an "In progress" note in the ledger and commit it.
- **End, or when cut off:** clean tree, ledger current, "In progress" exact. The rules for picking up another agent's unfinished work are in `AGENTS.md`; the short form is: read the note and the last commits; if uncommitted changes pass `check.sh` and clearly belong to the task, continue; otherwise stash them with a named stash, note it, and redo from the last commit. Never discard, never rewrite history.
- **Sign your work:** the ledger line names the tool and model that did it. Commits carry no AI trailer (no `Co-Authored-By` for a tool or model; the owner's ruling of 2026-12-03).
- **Tool-neutral commands only:** `bash`, `python3`, `cargo`, `git`. Nothing in the plan may need a feature of one agent tool.

### 2.9 Which model may do what

| Size | Meaning | Who |
|---|---|---|
| **S** | One file or one function, the test is given | Any model, including Haiku |
| **M** | Several files in one crate, design is given | Sonnet or stronger. Haiku only if it follows the steps exactly and stops on the first surprise |
| **L** | Crosses crates, or needs a design choice | Opus or Fable. Sonnet may do it only after writing the design in the ledger and getting the owner's yes |

A weaker model must **not** "improve" the design. A stronger model must **not** skip the loop.

---

## Part 3. Golden standards

These numbers are the product's promises. A change that breaks one is not finished, however good it looks.

| # | Standard | Value | How it is checked |
|---|---|---|---|
| GS1 | Estimate equals the bill | Exactly equal for stand-ins; real spend never above the estimate | `golden.sh` G2a, G4d |
| GS2 | Nothing is spent without permission | A paid run without `--approve` stops | G1, G4c |
| GS3 | Re-running costs nothing | 0 made, $0 | G3 |
| GS4 | One reworded line | 3 things remade of 37, spend equals estimate | G4d |
| GS5 | A hand edit is never lost | Still in the file after the run | G4e |
| GS6 | A stale voice cannot be rendered | Render refuses | G4b |
| GS7 | Every finished video passes its checks | H.264 + AAC, right size, exact frame count, −14 LUFS ±1, true peak ≤ −1.0 dBTP (+0.1) | G2b |
| GS8 | Render speed, 1080p, this Mac | Cold render of the real 12-scene project ≤ 15 s (about 117 frames/s); never below 60 in `golden.sh`. *(Restated 2026-11-13 by the owner at the Phase B exit. Was ≥ 170 frames/s; Phase B's segment cache trades some cold-render speed for fast edits: 12.6 s cold, 2.3 s for an edit.)* | G5, G8 and `bench/` |
| GS9 | Peak memory, 73 s 1080p render | ≤ 600 MB; ≤ 400 MB for the render alone *(restated 2026-11-13: met, 317 MB; a whole `topslate run` on the real provider read 433 MB)* | `bench/`, `/usr/bin/time -l` |
| GS10 | Program size | CLI ≤ 25 MB; no runtime to install except the media helper | `ls -l target/release/topslate`; golden case `GS10` (built stripped since 2026-11-14) |
| GS11 | Tests | Never fewer than the last recorded count; no ignored tests | `check.sh` |
| GS12 | Captions show the script's words | Heard words give timing only; differences are reported | tests in `topslate-core/src/align.rs`, `produce.rs` |
| GS13 | Devanagari is shaped correctly | Conjuncts and marks correct in reference images | render reference tests |
| GS14 | No `unsafe`, no GPL/AGPL, no unknown licence | Build and `cargo deny` | `check.sh` |

**Golden cases** live in `scripts/golden.sh`. They are free and take under a minute. **When a task adds a promise, it adds a golden case.** Never edit an existing golden case to make it pass; if a case must change because the product decision changed, the owner approves it in the ledger first.

**Golden real-run (costs money, owner approval each time):** `samples/batteries-80s.video.spec.md`, landscape only. Baseline on 2026-11-12: 3 min 37 s, $0.7808, 37 jobs, render 9.2 s, 500 MB.

---

## Part 4. The codebase in one page

| Crate | What it holds |
|---|---|
| `topslate-core` | Time, project model, commands with exact inverses, validation, captions, script-to-heard alignment |
| `topslate-spec` | The spec file `video.spec.md` (parse, write, digests) |
| `topslate-store` | Project folder and database (format 3), assets by content hash, jobs, transcripts, migrations |
| `topslate-jobs` | Runner: reuse, caps, retries, day ledger |
| `topslate-providers` | Provider traits, Gemini client, stand-ins (`fake`), prices |
| `topslate-media` | FFmpeg helper process with limits; file sniffing |
| `topslate-render` | CPU compositor (tiny-skia, cosmic-text), captions, camera moves |
| `topslate-audio` | Loudness meter, mix |
| `topslate-export` | Encode, checks, subtitle files |
| `topslate-pipeline` | `Engine`: estimate, generate, render, research, spec sync |
| `topslate-cli` | The `topslate` program |
| `topslate-data` | Loads `data/*.toml` and prompts |
| `topslate-secrets`, `topslate-brand` | Keychain and redaction; product name |

Commands you will use:

```bash
scripts/plan.sh next          # what to do
scripts/check.sh              # the quality gate (needs tools/ffmpeg/out/bin; build with tools/ffmpeg/build.sh)
scripts/golden.sh             # the golden cases
cargo test -p <crate> <name>  # one test
TOPSLATE_FFMPEG_DIR=$PWD/tools/ffmpeg/out/bin target/release/topslate run <spec> --stand-in=priced --approve 1.00
```

---

## Part 5. The phases

Order: **A → B → C → I → F → D → E → H, first release → K → L → N → M → J → G → H, second release** (revised 2026-12-03 with the owner's approval, ledger Question 64; the reasons are in `SCOPE-PROPOSAL-2026-12-03.md`. Before that the order was A → B → C → I → F → D → E → J → G → H, updated 2026-11-13 after `A8`: Hindi and Marathi cloud samples fell below bar, so Phase F moved ahead of Phase D; original order was `A → B → C → I → D → E → F → J → G → H`; I and J are the agent harness and the operator, added 2026-11-12; their tasks are in `ROADMAP-6-MONTHS.md` section 4, which also holds the week-by-week schedule; documents due at each phase exit are in `DOCS-PLAN.md` section 9). Each phase ends with an exit test and an owner yes. The first task of Phases D, E, F, G and H is to write that phase's detailed task list in this same format and get it approved; the tasks listed for them here are the required content and the exit tests are fixed.

### Phase A. Finish trust

**Goal:** what the tool does on a retry, on a small change, and in Hindi and Marathi is exactly what a creator expects. **Exit test:** all A tasks done; `golden.sh` has cases for A1, A2, A3; test count ≥ 285; the owner has listened to the Hindi and Marathi samples and recorded a verdict.

**A1. The project remembers how it was made.** Size M.
- *Why:* a retry without `--image-size 4k` silently remade three pictures at 2K (measured).
- *Do:* store the options used (`voice`, `language`, `image_size`, `music`, `transcribe`) in the project (the `meta` table in `topslate-store`, one JSON value). `topslate run/generate/estimate` use the stored options unless a flag is given; a given flag replaces the stored value and is saved. Print one line when a stored option is used ("Using the project's picture size: 4k").
- *Files:* `crates/topslate-store/src/store.rs` (meta), `crates/topslate-pipeline/src/lib.rs` (`Options`), `crates/topslate-cli/src/commands/mod.rs` (`options`).
- *Test first:* in `crates/topslate-cli/tests/e2e.rs`: run with `--image-size 1k`, run again with no flag → `made 0`. Then run with `--image-size 2k` → pictures remade and the new size is remembered.
- *Golden case to add:* G6 "a retry with no flags makes nothing".
- *Do not:* change the spec file format; options are project state, not script.

**A2. Changing a camera move does not remake the picture.** Size S.
- *Why:* a camera-only change cost 5 cents and 36 s (measured), because the picture prompt contains the camera description.
- *Do:* add `data/prompts/image.v2.txt` without the "Camera framing" sentence; make it the version in use; keep `image.v1.txt` in the repo. The camera move stays in the renderer only.
- *Test first:* in `crates/topslate-pipeline/tests/produce.rs`: generate, apply `Command::SetCamera` on one scene, generate again → `made == 0`.
- *Golden case to add:* G7 "a camera change makes nothing and spends nothing".
- *Note for the ledger:* this changes the prompt version, so existing projects remake pictures once. That is expected; say so in the commit.

**A3. Reading time counts what a reader sees.** Size S.
- *Why:* the rule counts Unicode scalars; Devanagari marks inflate the count, so Hindi and Marathi scenes are wrongly warned "too fast".
- *Do:* in `crates/topslate-core/src/captions.rs` `min_read_time`, count grapheme clusters (`unicode-segmentation` is already a dependency). Move the rate (23.5 per second) into `data/captions.toml` with a per-script table; give Devanagari its own value, start at the Latin value and mark it "to calibrate".
- *Test first:* a Hindi sentence and an English sentence with the same number of grapheme clusters need the same time.
- *Do not:* change the warning's wording; fix its duplicate-number rounding only if the test shows it.

**A4. A script the fonts cannot draw stops the render.** Size S.
- *Why:* missing glyphs become empty boxes in the video.
- *Do:* `Status` already lists "characters no bundled font can draw". Make `render` refuse (a `Blocking` problem) when that list is not empty, naming the characters and the scene.
- *Test first:* a scene with Tamil text (no Tamil font bundled yet) → render returns `Blocked` with the characters named.

**A5. Checks before any render.** Size M.
- *Do:* add blocking or warning problems, each with its own test: narration that cannot fit its scene (voice longer than the scene: blocking); silence longer than 3 s inside a scene (warning); a picture or voice file missing on disk (blocking; exists for pictures, confirm for voices and music).
- *Files:* `crates/topslate-pipeline/src/render.rs` beside `stale_voices`.

**A6. The voice check can be strict.** Size S.
- *Do:* option `--voice-check warn|block` (default `warn`), remembered by A1. With `block`, a scene whose voice differs from the script (any `Missing`, any `Changed` with `number: true`) stops `generate` from finishing as success and names the scenes.
- *Test first:* with the mishearing transcriber in `produce.rs`.

**A7. Other Indian scripts.** Size M. **Needs owner yes for font downloads (Noto, OFL, a few MB each) and a native reader.**
- *Do:* add Noto Sans fonts for Bengali, Tamil, Telugu, Gujarati, Kannada, Malayalam, Gurmukhi, Odia through `tools/fonts/fetch.sh` (pinned URLs and SHA-256). One reference-image test per script with a word that has a conjunct. The owner or a native reader approves each image before it is blessed.
- *Rule:* a script is "supported" only after a human approved its image. Until then the README says "untested".

**A8. Owner listening test.** Not an agent task. The owner listens to `samples/real-run/language-test/hindi.mp4` and `marathi.mp4` and records: pronunciation 1 to 5, tone 1 to 5, usable yes/no. Bars: Hindi ≥ 4, Marathi ≥ 3.5. If below, Phase F's local voices move before Phase D.

### Phase B. Speed

**Goal:** a full 12-scene build in ≤ 110 s; a one-line edit in ≤ 26 s; peak memory ≤ 400 MB; identical output. **Exit test:** one approved real run meets the full-build number; stand-in measurements meet the rest; `golden.sh` green.

*Restated and closed 2026-11-13 by the owner (`docs/phases/phase-b-exit.md`): the targets are about what the engine controls. Cold render at most 15 s, a re-render after one scene changes at most 3 s, render peak memory at most 400 MB (all met: 12.6 s, 2.3 s, 317 MB). Real-provider times are reported, not promised: a final real run took 125.9 s for the build and 27.9 s for a reworded line, because of the provider's waits and a 25.7 s picture call.*

**B1. Measure first (E5).** Size S. **Owner yes, limit $1.00.**
- *Do:* nothing in code. Run the golden real-run once exactly as on 2026-11-12 and record wall time, "slow down" count and waits from the job logs. This re-establishes the baseline on a quiet machine.

**B2. A scheduler that keeps the provider busy and respects its limits.** Size L.
- *Why (measured):* slots were 2.76 of 4 busy; music waited 79 s; two transcription calls were told to slow down (44 s and 59 s waits) and held the run open for 106 s.
- *Do, in this order, each with its own test using a scripted stand-in provider:*
  1. **Per-model pacing.** `data/providers/gemini.toml` gains `requests_per_minute` per model (start: unknown → 0 = unlimited; set transcription from what B1 observed). `topslate-jobs` spaces calls to a model so the limit is not hit.
  2. **Learned limit.** On a "slow down" answer, halve that model's allowed concurrency and honour the wait; after 10 clean calls raise it by one, up to the configured maximum (default 8).
  3. **Start the long pole first.** Music (median 37 s) starts at time zero, not behind scene work.
  4. **Do not hold a slot while waiting.** A job waiting on "slow down" releases its slot.
- *Files:* `crates/topslate-jobs/src/runner.rs`, `crates/topslate-pipeline/src/generate.rs`, `data/providers/gemini.toml`.
- *Tests first:* a stand-in that answers "slow down, wait 2 s" above 2 calls a second → total run time is within 20% of the ideal and no call is refused twice; music's start time is within 1 s of the run's start.
- *Do not:* remove the caps, the retry limits, or the 60 s ceiling on a provider's wait.
- *Then:* one approved real run (**limit $1.00**) → record the result. Target ≤ 110 s.

**B3. Segment cache.** Size L.
- *Do:* render each scene to its own encoded segment, keyed by a hash of everything that affects its frames and sound (scene content, picture and voice hashes, caption cues, style data, preset, encoder settings, compositor version). Join segments without re-encoding. A changed scene re-renders only itself.
- *Rules:* the key must include a `compositor_version` constant that is bumped by any change to `topslate-render`. Scene boundaries must start on a keyframe. Loudness is measured on the whole programme; if the gain changes, the audio is re-encoded (video is not).
- *Tests first:* (1) full render and cached render decode to **identical frames** (compare decoded frames, not bytes); (2) after a one-scene change, exactly one segment is rebuilt; (3) deleting a segment file rebuilds it.
- *Target:* re-render after a one-line edit ≤ 3 s on the 12-scene project.

**B4. Send smaller frames to the encoder.** Size M.
- *Do:* convert RGBA to planar YUV 4:2:0 (BT.709, limited range) in Rust and pipe that (3.1 MB a frame instead of 8.3 MB).
- *Test first:* decoded output differs from the RGBA path by no more than 1 level per channel on a colour-bar reference; a full render still passes G2b.
- *Measure:* kernel time before and after with `/usr/bin/time -l`. Keep it only if kernel time falls and nothing else rises.

**B5. Reuse buffers.** Size M. Frame buffers come from a pool instead of fresh allocations (761,000 page reclaims measured). Target: peak ≤ 400 MB, page reclaims at least halved, frames identical. *(2026-11-13, owner: closed with page reclaims at least 20 percent lower, not halved; see `PROGRESS.md`.)*

**B6. Benchmark harness.** Size M. `bench/` with task definitions, a runner that records machine, date, versions and results as JSON, and tables generated from that data. First entries: this engine and FilmCraft's CLI from `docs/phases/measurements-2026-11-12.md`.

**B7. Record.** Size S. Write `docs/phases/phase-b-exit.md` with before and after numbers and add a golden case G8 for the edit re-render time (generous limit: ≤ 6 s in `golden.sh`).

### Phase C. Agents and providers

**Goal:** an agent can drive the whole flow safely, and one provider retiring a model cannot break us. **Exit test:** a scripted MCP session does estimate → approve → run → status; three path-escape attempts are refused; a retired model name fails at start with a clear message; a run completes on the second provider.

**C1. One command list.** Size M. `topslate commands --json` lists every command with its parameters, generated from the clap definitions. Test: the list matches the CLI's own help for every subcommand.

**C2. MCP server.** Size L. New crate `topslate-mcp` on `rmcp` (Apache-2.0). Tools: `status`, `estimate`, `generate` (requires an `approve_dollars` argument; refuses without it when the estimate is above zero), `render`, `spec_read`, `spec_write`, `commands`. `topslate mcp --root <dir>` limits every path to that folder: make the path absolute, resolve links, compare by whole components, and check again at the moment of use.
- *Tests first:* `../` escape, a symlink pointing outside, and an absolute path outside are all refused; `generate` without approval returns the price and does nothing.
- *Do not:* add any tool that can delete projects, change caps, or read the key.

**C3. Files users' agents read.** Size S. `skill/SKILL.md` and `skill/AGENTS.md` (not the repo root: the root `CLAUDE.md` and `AGENTS.md` are for agents working on this code) for *users'* agents: how to install, the six commands, the rule that spending needs the user's approval. Written by us; copy nothing from other projects' skill texts.

**C4. Provider facts as data, checked at start.** Size M. Each `data/providers/*.toml` lists models with what they can do (sizes, languages, limits). `topslate doctor` and the start of `generate` compare with the provider's model list; a missing model stops the run with the name and the alternatives.

**C5. Mismatch policy.** Size S. Option `--if-unavailable upgrade|downgrade|stop` (default `stop`) for a requested size or model the provider does not offer; the estimate shows the effect.

**C6a. "Own pictures" provider.** Size M. A folder of images the creator supplies; free; proves the trait. Test: the same spec completes with it and no other crate changes.

**C6b. OpenAI-compatible text provider.** Size M. One adapter for any endpoint that speaks that protocol, cloud or a local server. Recorded fixtures, contract tests, prices as data. Write `docs/dev/adding-a-provider.md` from this task.

**C6c. One aggregator for pictures and short AI video clips** (widened 2026-12-03, Question 64). Size L. **Owner chooses which and approves a spend limit.** Same recipe, through E12b's async jobs for video. *First step:* re-read the candidate services' own pages (models, prices, terms, whether output may be used commercially) and bring the owner a comparison; nothing is chosen from memory. *Test first:* against a fake server, a video job is priced before it runs, refused without an approval, survives a restart while waiting, and lands on the Studio timeline as a clip; a model with no price on file cannot run. *Measure:* one real 5-second clip, priced first, its bill equal to the estimate (owner's yes).

**C8. Publish the spec.** Size M. `spec/` with the written format, a JSON Schema, five examples (including Hindi and Marathi) and `topslate spec check`. Old files must always open.

### Phase D. Footage and clipping

**Goal:** a creator can bring their own video and get captioned clips. **Exit test:** a 30-minute talk becomes five 9:16 clips with captions, each passing the output checks; the project exports to OTIO and opens in DaVinci Resolve and Kdenlive with cuts within one frame and no relinking.

Required tasks (D0 writes the detailed list): D1 import video files (probe, proxy if large); D2 a scene can be a clip with in and out points; D3 render video frames through the helper; D4 trim and cut commands with inverses; D5 transcribe footage and edit by transcript (remove pauses and fillers, including Hindi fillers); D6 OTIO and EDL export; D7 highlights from a transcript against a fixed schema; D8 reframing to 9:16 with smoothed crop paths; D9 keyframe-aware cutting without re-encoding where possible.

#### Phase D detailed task list (D0; written 2026-11-15 by Claude Code / Opus 5.5; **approved by the owner on 2026-11-15**, Question 38)

Facts this list rests on.

*Measured or read in the code on 2026-11-15:*
- **The media helper** (`tools/ffmpeg/build.sh`) reads MP4 and MOV files (the `mov` reader). It decodes H.264, HEVC and ProRes video and AAC, MP3 and PCM sound. It **cannot read WebM or MKV** (no reader, no VP9 or AV1 decoder). Its filters are `scale`, `format`, `fps` and the sound filters, with **no `crop` or `trim`**. It has the bitstream filters and the `concat` reader that copying without re-encoding needs.
- **The edit commands exist with inverses** in `crates/topslate-core/src/command.rs`: split, trim, roll, move, delete, splice and add or remove a clip. `apply` returns each one's undo. They are used by the spec converter and the store's tests, but **no command-line command reaches them**.
- A scene is 1.2 to 600 s and holds a picture and a voice, not a video. Free tracks have clips with `source_in`. Assets are copied into the project and named by their hash.
- **On this Mac:**
  - neither DaVinci Resolve nor Kdenlive is installed;
  - the repository has no long footage (the longest video is an 80-second sample this program made);
  - 17 GB of disk is free;
  - the release program has 3.64 MB of room under `GS10`.

*From memory, NOT checked in this session:*
- OTIO's file format (JSON, Apache-2.0, schema names such as `Timeline.1` and `Clip.2`);
- that Resolve imports OTIO, and Kdenlive through an adapter;
- CMX3600 EDL details.

Each is read from its own documentation inside its task, before code is written.

Rules for the whole phase:
- **Footage is the creator's.** It is never sent to a cloud service unless the step says so and the person approved its price. Transcribing 30 minutes in the cloud costs money; the local recogniser (F3) is free and is the default suggestion.
- No new video library is linked. Video is decoded and encoded by the helper, and cropped and drawn in Rust.
- The program must stay under `GS10`, and its size is measured in every task that adds code.
- Downloads (a test talk, the two editors, any model) need the owner's yes for the named thing.

Order: D1, D2, D3, D4, D5, D7, D8, D6, D9, D10, D11.

**D1. Import video files.** Size M.
- *Do:*
  - `topslate import PROJECT FILE...` copies a video into the project's assets, after checking there is room on the disk for it and its proxy. It probes the file: container, codecs, size, frame rate (constant or variable), rotation (phone videos), sound tracks, length. It records what it found.
  - A file the helper cannot read is refused with what it is and what is accepted (MP4 or MOV, H.264, HEVC or ProRes). The refusal suggests converting it with another program; this one does not convert.
  - A **proxy** (960×540 H.264, constant frame rate) is made when the file is larger than 1080p, has a variable frame rate, or is ProRes. Previews and analysis read the proxy; the final render reads the original.
  - `topslate assets PROJECT` lists what was imported.
- *Test first:*
  - a made test video imports with the right length, size and rate;
  - a phone video with rotation is recorded as portrait;
  - a variable-rate file gets a proxy with the same length within one frame;
  - a WebM, a text file named `.mp4`, and a file larger than the free disk are each refused before anything is copied;
  - the same file twice is stored once.
- *Do not:* read from or write to anywhere but the project; add a decoder library.

**D2. A scene can be a clip with in and out points.** Size M.
- *Do:*
  - `Scene` gains an optional `footage` (asset, `source_in`). The scene's `duration` is the out point minus the in point.
  - A scene with footage plays the footage's own sound in place of a made voice. Narration is optional and, when given, is its caption text; otherwise the captions come from the transcript (D5).
  - The spec gains `footage: { file, in, out }` per scene. This is minor version `1.1.0`: every old file still opens (C8), and the schema and `SPEC.md` follow.
  - In and out must lie inside the file. The 1.2 to 600 s limits stay.
- *Test first:*
  - a spec mixing a made scene and a footage scene converts both ways with nothing lost;
  - an out point past the end, an in point after the out point, and a missing file are refused, naming the scene;
  - every existing example and golden spec still opens unchanged.

**D3. Render video frames through the helper.** Size L.
- *Do:*
  - For a footage scene, the helper decodes frames from the in point at the project's rate and size (`fps` and `scale`, rotation applied). They become the picture under the captions and callouts. The footage's sound goes through the existing mix and loudness.
  - The segment cache keys a footage piece by asset, in, out, size and rate.
  - Measure the speed. The target is at least real time for 1080p (24 frames a second of video made per second). Golden case "D3 a footage scene renders at least in real time and passes its checks".
- *Test first:*
  - a made test video (numbered frames) rendered from in = 2 s shows frame 48 first at 24 fps, and its last frame is the out point's;
  - sound and picture stay in step within one frame over 60 s;
  - a portrait file in a 9:16 project fills the frame;
  - an unchanged footage scene is reused from the cache.

**D4. Trim and cut on the command line, with undo.** Size M.
- *Do:*
  - `topslate edit PROJECT split|trim|roll|slip|delete|move …`, with times as seconds or as frames. Each command is stored in the project's history.
  - `topslate undo` and `topslate redo` apply the inverses that already exist.
  - New for footage: **slip**, which moves the in point and keeps the length. Splitting a footage scene gives the right half the matching in point; trimming the head moves the in point.
  - The same commands become agent tools through the one command table (effects: writes the project; spends nothing).
- *Test first:*
  - for every command on a footage scene, apply then undo gives the same project byte for byte (a property test over random edits, as in Phase 1);
  - split then render gives the same frames as before the split;
  - slip past the file's start or end is refused;
  - `undo` with nothing to undo says so.

**D5. Transcribe footage and edit by transcript.** Size L.
- *Do:*
  - `topslate transcribe PROJECT` hears the footage's words with word times. It uses the local recogniser by default (`whisper-small`), or the cloud recogniser with a price shown and the person's approval.
  - Long footage is sent in pieces at quiet points, so a 30-minute talk fits the sidecar's limits. The times are joined back exactly.
  - `topslate transcript PROJECT` prints numbered words with times (`--json`).
  - `topslate cut PROJECT --words 120-145`, `--pauses-over 0.8`, and `--fillers` remove ranges as **one** splice, so it is one undo. Footage scenes are split at the remaining word boundaries, with a short handle so a cut never clips a word.
  - Fillers are a data file, `data/fillers.toml`, for English and Hindi: "um", "uh", and Hindi ones such as "मतलब", "अच्छा", "तो" **only when standing alone**. **The Hindi list is checked by the owner** before it ships; a Marathi list is added only if the owner gives one.
- *Test first:*
  - a recorded whisper output of a talk with pauses and fillers (fixture) gives the expected cut list;
  - removing words 3 to 5 leaves the others' times shifted exactly;
  - pieces joined back give the same words as one long run on a 3-minute fixture;
  - a word that is part of a sentence ("तो" in "तो फिर") is not removed;
  - one `undo` restores everything.
- *Measure:* time and memory to transcribe 30 minutes with `whisper-small` on this Mac. Recorded in `bench/`.

**D7. Highlights from a transcript against a fixed schema.** Size M.
- *Do:*
  - `topslate highlights PROJECT --count 5 --seconds 30-60` asks a text model (Gemini, or `--text-provider local`) for the best moments.
  - The answer must fit a fixed JSON schema: for each highlight, the first and last word numbers, a title, a one-sentence reason, and a hook line. The prompt is `data/prompts/highlights.v1.txt`.
  - The program checks every answer: inside the transcript, within the length, no overlap, starting and ending at a sentence boundary (or it moves to the nearest one and says so).
  - A bad answer is refused, not repaired, as in C3.
  - `topslate clips PROJECT` makes one new project per highlight, 9:16, with the footage scenes and the transcript's words as captions.
  - Price shown and approved before a cloud call. A stand-in picks evenly spaced moments for free.
- *Test first:*
  - recorded model answers (fixtures): a good one gives five projects; overlapping, out-of-range, too-short, and extra-field answers are each refused, naming why;
  - the stand-in run spends nothing and makes five projects that pass their checks.

**D8. Reframing to 9:16 with smoothed crop paths.** Size L. **Owner chooses how the subject is found** (Question 38 (c)).
- *Do:*
  - For each footage scene in a 9:16 project, a crop path: where the 9:16 window sits in the 16:9 frame over time. It is smoothed so the window moves slowly and never jumps (a speed limit, plus a dead zone so small movements do not move it). It is cropped and scaled in Rust from decoded frames, since the helper has no crop filter.
  - The person can pin the window with keyframes in the spec (`reframe: [{at, x}]`), which always win.
  - Where the window wants to be comes from one of two sources, the owner's choice:
    - (i) **built in**: a simple estimate from the proxy's frames, where the picture moves and has detail. No model, free, rough;
    - (ii) **face finding by a sidecar**: a model, a download, and its licence read first.

    The recommendation is (i) first, and (ii) only if (i) is not good enough on the exit test's talk.
- *Test first:*
  - a made video with a square that moves left to right gives a path that follows it with no step larger than the speed limit;
  - a still frame gives a still window;
  - keyframes override the estimate;
  - the window never leaves the frame.

**D6. OTIO and EDL export.** Size M.
- *Do:*
  - First read OTIO's own format documentation and one CMX3600 description, and note them in the ledger.
  - `topslate export-timeline PROJECT --otio FILE` writes footage scenes as clips referencing the original files, with exact in and out points as rational times at the project's rate. Made scenes are written as the program's rendered pieces, written beside the file.
  - `--edl FILE` writes a CMX3600 EDL for the footage-only cases EDL can express (one video track); the rest is refused with a reason.
  - Our own writer: no OTIO library, and no code copied from GPL projects.
- *Test first:*
  - a project with three footage scenes and one made scene gives an OTIO file whose every clip's in, out and record times equal the project's in frames (read back by our test);
  - an EDL's timecodes for 24, 25 and 30 fps;
  - a project with a made scene refuses EDL with the reason.
- *Owner check (D10):* the file opens in DaVinci Resolve and Kdenlive with no relinking and cuts within one frame.

**D9. Cutting without re-encoding where possible.** Size L.
- *Do:*
  - `studio export PROJECT --copy` for a clip whose picture is untouched: footage only, no captions burned in, no reframing, same codec and size as the preset.
  - The helper copies the video from keyframe to keyframe. Only the start, up to the first keyframe after the in point, is re-encoded, and the pieces are joined with the `concat` reader.
  - Captions go in the separate SRT and VTT files.
  - When a clip cannot be copied, it is re-encoded as usual, and the program says why.
- *Test first:*
  - a made H.264 file with a keyframe every 2 s, cut at 3.5 s to 9.0 s, gives a file that starts at the right frame (numbered frames) within one frame;
  - most of its video bytes are identical to the source's (copied, not re-encoded);
  - it passes the output checks;
  - a clip with burned-in captions is re-encoded and says so.
- *Measure:* time for a 60 s clip, copied against re-encoded.

**D10. The exit sample: a 30-minute talk to five captioned 9:16 clips.** Size S. **Owner's yes for downloads.**
- *Do:*
  - A talk of about 30 minutes under a licence that allows reuse (for example CC BY), chosen by the owner or proposed with its page and licence. Downloaded with the owner's yes, kept out of the repository.
  - Import, transcribe (local), highlights (five), reframe, render.
  - Export OTIO of the full edit.
  - The owner opens the OTIO in DaVinci Resolve and Kdenlive. Both are free programs the owner installs; Resolve's download asks for a form, and Kdenlive is GPL, which is fine because it is only used to open the file.
  - Record the result.
- *Exit test (fixed):* five 9:16 clips with captions, each passing the output checks; the OTIO opens in both with cuts within one frame and no relinking.

**D11. Phase D exit and documents.** Size S.
- *Do:*
  - `docs/phases/phase-d-exit.md`;
  - the documents due (`DOCS-PLAN.md`): the footage tutorial ("From your own footage to five clips") and the platform export how-tos;
  - the threat model updated for imported footage (a hostile video file goes only to the helper, already T5; size and disk limits);
  - the risk register reviewed.

**What can be done with no download and no spending:** D1 to D9 entirely, with videos the helper makes (numbered frames, tones) and recorded outputs, using local transcription and the stand-in or local text model.

**What needs the owner:**
- the Hindi filler list (D5);
- how the subject is found (D8);
- the talk, Resolve and Kdenlive (D10);
- any cloud spend for transcription or highlights.

### Phase E. Desktop app

**Goal:** a person who never opens a terminal goes from install to a finished video. **Exit test:** a new user does it unaided in under 15 minutes on a clean Mac account; every screen works with the keyboard alone; a VoiceOver walk-through by the owner passes; first run works with no key (stand-in video).

Required tasks: E0 detailed list; E1 preview spike (24 fps at 960×540, one compositor source); E2 `topslate-api` (queries and commands, no state in the UI); E3 screens Story, Assets, Edit, Review and Export; E4 cost board (what the run is doing and what it costs); E5 script beside heard words with differences marked; E6 first run and key setup; E7 accessibility pass. Interface: Dioxus on the system web view (decided; do not change toolkit).

#### Phase E detailed task list (E0; written 2026-11-17 by Claude Code / Sonnet 5.5; revised the same day after a review of Phases A to D, F and I; **the owner delegated the approval ("decide yourself ... continue with the development"), Question 56**)

*Measured or read in the code on 2026-11-17:*
- **No line of the desktop app existed before E1.** There was no `dioxus` dependency in the workspace. ADR 0006 (accepted) rests on one phase 0 experiment: 60 frames a second at 960×540 with no frame slower than 24 a second. The Dioxus command-line tool `dx` is installed at `/opt/homebrew/bin/dx`.
- **This Mac:** Apple M4, 16 GB of memory, macOS 26.6.2, **12 GB of disk free**; a cleaning app removes the build folder now and then (Questions 42, 45, 53). The build folder is 9 GB without any interface code.
- **The release `topslate` program is 22.40 MB of the 25 MB `GS10` limit**, so the app is its own program and crate; `GS10` stays about the command-line program.
- **What an interface can stand on:** `Engine` in `topslate-pipeline` (estimate, generate, render, highlights, transcribe, jobs, a broadcast of job events, `problems()`); the project folder in `topslate-store` (with `spec_status`, which says when the spec file was changed by hand); one frame function (`CpuCompositor`, with a `guides` option for the safe zones, preview only); one policy function `decide` that the command line and the agent server both pass through, and a registry of every command's effects with a test that none lacks one; edit commands with inverses (`undo`/`redo`).
- **Not known:** how large a Dioxus desktop build is here (from memory 3 to 6 GB; measured in E1); whether Dioxus's macros pass the workspace's ban on `unsafe` in our own crates; whether its dependencies' licences are all in `deny.toml`'s list; how fast frames reach the web view beyond the phase 0 figure; whether the web view's own audio element stays in step with the picture.

##### What the earlier phases ask of the interface (the review behind this revision)

| From | What the interface must do | Where |
|---|---|---|
| Phase A, trust | Show problems by their severity in plain sentences, flagged or mismatched voices included; never hide a "blocking" one; an approval is dropped when the script changes | E3d |
| Phase B, speed | Never block on the engine; show progress from job events; cancel; a re-render after one change must feel quick | E2, E4, budgets below |
| Phase C, providers and money | One cost board; caps cannot be raised from the screen; an approval names an amount; keys only in the Keychain; choose provider and model by name; stand-in mode for free | E4, E6 |
| Phase I, agent | The interface is one more client of the same door and the same `decide`; it holds no state, so an agent's change shows at once and the interface cannot do what the agent server could not be allowed to; hooks for an assistant panel later | E2 |
| Phase D, footage | Import with the disk guard, a transcript to cut by words, highlights, clips, 9:16 window pins, copy-without-redrawing, hand-off to an editor, the long-talk limits (a scene is at most 10 minutes; clips copy the video; the local model's window) | E3b, E3c, E3f, E3e |
| Phase F, Indian languages | Devanagari everywhere text is shown and tested; Hinglish caption mode; choose the local voice and recogniser; the model registry check; offline mode; "invented facts" warning for the local text model | E3a, E5, E6 |
| This project's own history | A person edits the spec file by hand: the app must notice (`ChangedOnDisk`) and never overwrite it; a disk that is nearly full and a cleaner that deletes caches are real (a storage panel); long jobs resume after an interruption | E2, E6 |
| Rules 2.4 and 2.3 | No telemetry, no hidden network call, no auto-download; the product name only from `brand.toml`; text and strings in `data/`, not in code | rules below |

Rules for the whole phase:
- **The interface holds no state of its own.** Everything it shows comes from the project folder and the engine, and every action goes through the same `decide` as the command line and the agent server. A screen cannot spend, delete, or publish in a way the command line could not. A change made outside the app (a hand edit, an agent) is noticed and shown, never overwritten.
- **Money is shown before it is asked for**, in a person's words; nothing is approved by default.
- **Every screen has its keyboard path, its labels and its focus order when it is built**, not in a pass at the end. E7 checks and fixes; it does not introduce.
- **Strings are data.** Every sentence the interface says is in `data/ui/en.toml` (keys, not literals in code), so Hindi and Marathi can be added later without touching code (Phase K); the engine's own messages are shown as they are. The look is in `data/ui/theme.css` as tokens.
- A new crate needs a licence `cargo deny` accepts, and a reason in the commit. Nothing is downloaded except ordinary `cargo` dependencies. No model is fetched. The app makes no network call of its own: the engine alone talks to a provider, and only after `decide`.
- The app is a separate program (`topslate-app`); the `topslate` program does not link the interface. macOS only for now.
- The app's name in the window, menus and about box comes from `brand.toml` through `topslate-brand`.
- **Budgets, each measured and each a test or a golden case where it can be:** first window in 2 s or less after launch; the interface never takes more than 16 ms to answer a key press (long work runs off the screen's thread); scrub to a shown frame in 100 ms or less on a 1080p proxy; idle CPU under 2%; memory under 1.5 GB with a project open and the preview playing; preview 24 frames a second at 960×540 with no frame slower than 41 ms.

**Decisions taken by Claude Code on the owner's delegation (2026-11-17; each can be reversed by saying so):**
- **Look and feel:** a native-feeling three-part window: a left list of the five screens, the work in the middle, a right panel for details and problems; the system font (SF Pro; the system's Devanagari font for Hindi and Marathi); light and dark follow the system; one accent colour; 8-point spacing; text contrast at least 4.5 to 1 and controls at least 3 to 1; a visible 2-point focus ring; targets at least 28 points; reduced motion respected; text scales to 200% without losing anything. The tokens are in `data/ui/theme.css`.
- **App size limit:** what E1 measures plus 20%, as a golden case.
- **Audio in the preview:** the web view's audio element plays the program's own mix of the project, started and kept in step by time; no native audio library is added unless E1 shows the web view cannot keep step.
- **Packaging:** an unsigned `.app` bundle built with `dx bundle` is enough for Phase E; signing and notarising belong to Phase H and need the owner's Apple developer account.
- **UI tests:** components are rendered to text in tests (no window) and checked for roles, names and tab order; the api is tested end to end; the window itself is looked at by screenshot and recorded.
- **Not in Phase E, but the api leaves room for it:** an assistant panel (`topslate chat`), the operator's mission view (J), versions and review links (L), receipts (L), translation and dubbing (K). None of them may need the interface to hold state.

**REVISED 2026-11-17 (version 3): the screens E3a to E5 below are superseded.** The owner asked for a creative
studio in the family of Higgsfield, CapCut, InVideo, Kling, TopView and OpenArt, with many model providers.
The product and interface plan is `docs/plan/STUDIO-UX-PLAN.md` and the provider design is
`docs/plan/PROVIDER-FRAMEWORK.md`; they are binding for Phase E. Done and kept: E1a, E1b, E2, E6. The new order:

Order: E10 (design system and app shell), E11 (Home and projects), E12a, E12b, E12c (provider framework), E13
(Models screen), E14 (Generate workspace), E15 (Create: idea to video), E16a (timeline measurement spike), E16b
and E16c (the Studio editor), E17 (queue and cost board), E18 (export and share), E19 (Library: assets,
characters, voices), E20 (plain-words commands and the palette), E21 (polish tools, templates, brand kits), E7
(accessibility, the owner's VoiceOver walk), E8 (exit). The milestones M1 to M6 in the UX plan say which tasks
end each shippable stage and how each is measured. Each task is detailed (the test first, the measure, the
owner's part) in the ledger entry when it starts, as the plan's rule 2.2 requires.

Older order, kept for the record: E1a, E1b, E2, E6, E3a, E4, E3b, E3c, E3f, E3d, E3e, E5, E7, E8.

**REVISED 2026-12-03 (the owner approved ledger Question 64; reasons in `SCOPE-PROPOSAL-2026-12-03.md`).** New order after E17: E18, **E22**, **E25**, C6c (widened to video clips, once the owner has chosen a service; until then it stays waiting), **E23**, E19, E20, E21, E7, E8. E24 belongs to the first release (Phase H). The new tasks:

**E22.** Checks on GitHub for every push and pull request (S)

- **Do:** a GitHub Actions workflow on a macOS runner: formatting, lints, `cargo deny`, and the tests
  that do not need the media helper; the FFmpeg helper built once and cached; a "checks" badge in the
  README. Pull requests from forks run with no secrets.
- **Test first:** a pull request that breaks formatting is marked failed; one that does not is marked
  passed (shown on a test branch, both results recorded).
- **Measure:** minutes per run (free for public repositories; recorded).
- **Owner's part:** a yes for the workflow file (it runs on GitHub's machines).

**E25.** Tests never write to a person's own folders (S)

- **Do:** every place a test reaches the data folder, the projects folder, the spending file or the
  Keychain goes through a setting the test points at a temporary folder.
- **Test first:** a check that runs the whole test suite with `HOME` pointed at an empty temporary
  folder and fails if anything appears under the real one's `Library/Application Support/TopSlate`
  (the Parler `sidecar.py` write is the known case).
- **Owner's part:** none.

**E23.** A Mac app anyone can download (M)

- **Do:** each release builds the app with `dx bundle`, puts the FFmpeg helper inside it, and
  attaches an unsigned `.dmg` to a GitHub Release, with the steps to open an unsigned app written on
  the release page. Signing and notarising stay in H1 (they need an Apple developer account).
- **Test first:** on a clean user account on this Mac, the downloaded `.dmg` opens, the app starts,
  and the stand-in video is made with no Rust and no build.
- **Measure:** the download's size, and the time from download to the first video.
- **Owner's part:** a yes for each release (a release is a publication).

**E24.** The open benchmark, first public version (M)

- **Do:** turn `bench/` into a page anyone can reproduce: cost per finished minute, time to the first
  video, time and cost of a one-line change, caption timing accuracy, loudness, memory, with the
  machine, date and method of every row. Our own numbers first; other tools only where their output
  was measured on the same machine.
- **Test first:** `bench/run.py --check` fails when a row has no machine, date, method or source.
- **Owner's part:** a yes before any other tool's numbers are published.


**REVISED 2026-12-04 (the owner: "add the to do priorities that you told in the plan as well", after the
review of whether TopSlate is ready for production).** Five tasks are added; the order becomes H13, E23,
E26, E27, E19, E20, E21, E7, E8, then the first release: H0, H14, E24, H15. Reason: a public app or sample
needs the models behind it read and its languages checked by native readers first; the two gaps the
showcase found (no music of your own, silent clip scenes) are what a creator meets first; and nobody outside
the project has used TopSlate yet.

**H13.** Licences read for every model behind something we publish (S)

- **Do:** TopSlate's own models already carry a read licence in `data/models.toml`. This task covers the
  models that made the showcase samples and were measured on Colab (`tools/colab/tests/`, `samples/showcase/
  showcase.json`): for each, the licence read on the model's own page, whether its outputs may be used and
  shown commercially, and any credit it asks for, written with the date in `THIRD_PARTY_NOTICES/models.md`.
  A sample made with a model whose licence does not allow that is not published.
- **Test first:** a check that fails when `samples/showcase/showcase.json` or a Colab test names a model with
  no entry in `THIRD_PARTY_NOTICES/models.md`.
- **Owner's part:** decides on any licence that is unclear; the lawyer's review stays H6.

**E26.** Music of your own (M)

- **Do:** `topslate run --music-file FILE` (and the same choice in the app) uses the creator's own audio
  file as the music: trimmed or looped to the video's length, lowered under the voice, mixed to the loudness
  target, spending nothing; a project remembers it like any other asset.
- **Test first:** a run with a music file passes the render checks, spends nothing and meets the loudness
  target; a file that is not audio is refused, naming it.
- **Owner's part:** none.

**E27.** Clip scenes that have no sound of their own (M)

- **Do:** a footage scene whose clip is silent gets the music under it, and its line, if the script says so,
  is spoken by the voice and captioned like any other scene; a clip with its own sound keeps it as now.
- **Test first:** with a silent clip as a scene, the render's sound over that scene is not silent and the
  caption file holds its line; with a clip that has sound, that sound is kept.
- **Owner's part:** none.

**H14.** Native readers check what we publish in their language (S)

- **Do:** each Hindi, Marathi and Spanish sample (the showcase and the README demo) is checked by a native
  reader: the words, the captions and the voice. Their corrections are made; the Marathi voice is replaced if
  the reader finds it flat (a better voice measured on Colab first). What each reader said goes in the ledger.
- **Test first:** `showcase.json` records the reader and date for each language; a check fails when a
  non-English sample in the gallery has none.
- **Owner's part:** finds the readers.

**H15.** An early preview with five creators (M)

- **Do:** with E23's download, labelled "early preview", five creators from outside the project (at least
  two writing in Hindi or Marathi) each make one video of their own idea without help. Every place someone
  got stuck is written down and becomes a fix or a task before the first release.
- **Measure:** how many finished, the time to each first video, and what each one hit.
- **Owner's part:** finds the creators; a yes before the preview is shared.

**E1a. The preview feeder (no window).** Size M.
- *Do:* new crate `topslate-app` (its library has no Dioxus in it): a feeder that, for a project and a time, hands over a 960×540 frame from the one frame function, plays a range at 24 frames a second, and records every frame's time. Footage scenes come from a proxy when the file has one (D1). The safe-zone guides can be switched on.
- *Test first:* the same bytes as the render's frame at that time; 24 frames a second sustained for ten seconds on the seed project with no frame slower than 41 ms (measured, with no window); a footage scene scrubs to any time in 100 ms or less; a time past the end gives the last frame, never a panic.
- *Do not:* link the feeder into `topslate`; keep any state beyond the project handed in.

**E1b. The window, the sound, and what it costs.** Size M.
- *Do:* a Dioxus desktop window that shows the feeder's frames as raw pixels over a custom protocol and plays the mix through the web view's audio element in step.
- *Measured and recorded even if bad:* the build's disk and time; whether the macros pass the `unsafe` ban; the licences of every new dependency against `deny.toml`; the app's size; the first window time; memory and idle CPU; the audio's drift after 60 seconds. *If a figure fails:* stop and ask; the fallback in the ADR (a renderer without the web view) is the owner's decision.
- *By hand:* it opens and plays; a screenshot is kept.

**E2. The interface's one door (`topslate-api`).** Size L.
- *Do:* a crate of queries (project status and problems, scenes, assets, jobs and their events, cost, finished videos, disk free and what each project and cache takes) and commands (every command in the registry), each a plain function returning data and none holding state. Commands go through `decide`; one that would spend or delete returns "needs the person's yes" with the figure and does nothing. A change of the spec file by hand is reported as a change, with a way to take it in.
- *Test first:* every command in `topslate commands --json` is reachable through the api and nothing else is (the two-way test used for effects); an unapproved spend is refused and nothing is spent; two calls in a row on a changed project see the change; a spec changed on disk is reported and not overwritten; every error is a sentence a creator can act on.
- *Golden case to add:* "the api refuses an unapproved spend".

**E6. First run, settings and health.** Size M.
- *Do:* a first-run screen that says what the program needs in words ("a Gemini key, or nothing at all to try it"), stores a key in the Keychain through the existing code (never shown again, never logged) and finishes a stand-in video with no key. A settings and health screen: the checks of `topslate doctor` in words, providers and models by name, offline mode, the caps (shown, not raised), the recogniser and voice sidecars and the model registry check, free disk and what each project and cache takes with a safe "clear the cache" for what can be made again.
- *Test first:* with no key stored, first run reaches a finished stand-in video that passes the output checks and spends nothing; a key typed in is in the Keychain and in no file or log (a search of the project folder and logs finds none); a wrong key says so in a sentence; the storage figures equal what `du` finds, and clearing the cache removes only what can be made again.
- *The owner's part:* the Keychain prompt is the system's; it is tried once by hand.

**E3a. Story.** Size M. The script as scenes with narration, camera, callout, in any of the shipped scripts (Devanagari included); a new project from a brief (title and thesis) with the research step shown with its price first; the problem list; the warning that a local text model invents facts. *Test first:* an edit on the screen is the same change as the command line's; undo and redo from the keyboard; a script in Marathi is shown whole and edited without damage.

**E4. Cost board.** Size M. What the run is doing, what it has cost, what is left of each cap, and an approval that names an amount. *Test first:* the amount shown equals the ledger's; approving needs an amount, not a click on "yes"; the caps cannot be raised from the board; an interrupted run shows where it will resume.

**E3b. Assets.** Size M. Pictures, voices, imported footage with what each is and where it came from; drop a file or a folder in; your own pictures and voices folders; the import's disk guard in words. *Test first:* a file that is not media is refused with the same sentence the command line gives; an import with too little disk says so before copying.

**E3c. Edit.** Size M. The timeline of scenes and clips; trim and split with the keyboard (arrow keys by a frame); undo and redo. *Test first:* a trim by keys equals `topslate edit trim` by frames; every edit keeps a clip inside its video.

**E3f. Footage.** Size L. The heard words beside the picture to cut by selecting words, pauses and fillers (D5); highlights and the clips made from them (D7), with the long-talk limits said in words (the 10-minute scene, the copy per clip, the model window); the 9:16 window pins (D8) dragged on the preview. *Test first:* a cut by words equals `topslate cut`; a pin dragged equals the spec's `reframe` entry; a word is never cut in half.

**E3d. Review.** Size M. Play with captions and the safe-zone guides, the problems that stop an export, approve the script. *Test first:* an approval is dropped when the script changes after it.

**E3e. Export.** Size M. Pick sizes (including Moj and ShareChat, with what each platform publishes and what it does not), see the price and the checks, choose copy-without-redrawing with its reason when it cannot, hand off to an editor (OTIO, EDL) with the relink caveat. *Test first:* the finished file passes the same checks as a command-line render; a check that fails is shown with its sentence; the files the screen writes equal the command line's.

**E5. Script beside heard words.** Size M. The script on one side, the words heard on the other, differences marked (the code for differences is in `topslate-core/src/diff.rs`); the Hinglish caption choice. *Test first:* a script word the voice did not say, and a heard word not in the script, are marked; Hindi and Marathi line up.

**E7. Accessibility pass.** Size M. **Owner's part.** Every screen reached and used with the keyboard alone, text at 200%, reduced motion, high contrast; VoiceOver reads each control and each state. *Test first:* an automated check that every interactive element has a name and a tab stop; a script that walks every screen by keyboard. *The owner:* a VoiceOver walk-through of the whole path (the exit asks for it).

**E8. Phase E exit and documents.** Size S. **Owner says yes here.** `docs/phases/phase-e-exit.md`; the install and first-run tutorial; troubleshooting (`DOCS-PLAN.md`); an about box with the third-party notices; the threat model for the interface (a person's input is trusted; text in a script is data); the risk register reviewed. *Exit test (fixed):* a new user, unaided, goes from install to a finished video in under 15 minutes on a clean Mac account; every screen works with the keyboard alone; the owner's VoiceOver walk-through passes; first run with no key makes a stand-in video.

**What still needs the owner:** a clean Mac account and a new user for the exit test; the VoiceOver walk-through; the Apple developer account for signing (Phase H); a yes on any decision above they want changed.

### Phase F. Indian languages and local models

**Goal:** Hindi and Marathi a native speaker would publish, with a path that needs no cloud voice. **Exit test:** native readers rate Hindi ≥ 4 and Marathi ≥ 3.5 for voice and captions; a local voice and a local recogniser each complete a run through the sidecar protocol.

Required tasks: F0 list; F1 sidecar protocol (JSON in and out over stdin/stdout, health check, declared cost and memory; never auto-download a model); F2 local Indic voice sidecar; F3 local recogniser sidecar; F4 Hinglish caption mode; F5 Moj and ShareChat presets and per-platform safe areas, each value checked against the platform's own page.

#### Phase F detailed task list (F0; written 2026-11-14 by Claude Code / Fable 5.2; **approved by the owner 2026-11-14 ("Approve F list")**)

Facts this list rests on. *Measured:* this Mac is an Apple M4 with 16 GB of memory and 37 GB of free disk; the release program has 0.44 MB of room under `GS10`; the cloud Hindi and Marathi voices scored 2/5 (A8). *Read in the code:* voices and word timings go through the traits `SpeechSynthesizer` and `Transcriber` (`crates/topslate-providers/src/types.rs`), so a sidecar is one more implementation of each; local text already works through `--text-provider local` (C6b), never run against a real server. *From memory, NOT checked in this session:* every model name, licence and size below. Each is read from the project's own page, on a stated date, inside its task, before anything is downloaded.

Rules for the whole phase: nothing is downloaded and no model is fetched without the owner's yes for that named thing, with its size and licence stated first. No model code is linked into `topslate`: a sidecar is a separate program. GPL or non-commercial models and runners are not used (read `THIRD_PARTY_NOTICES/README.md`). The program must not grow past `GS10`; the size is measured in every task that adds a dependency.

Order: F1a, F1b, F8, F2a, F3, F2b, F10, F4, F5, F6, F9, F7 (optional), F11, F12.

**F1a. The sidecar protocol, as a crate with a stand-in sidecar.** Size M.
- *Why:* a model that crashes, hangs or eats memory must not take the studio down, and models change faster than releases (ADR 0008).
- *Do:* new crate `topslate-sidecar`. A sidecar is a program started by the studio that reads one JSON request per line on standard input and writes one JSON answer per line on standard output. Messages: `hello` (name, protocol version, what it does: `speech` or `transcribe`, languages, the model file it needs with its hash, declared peak memory, declared seconds per minute of audio, cost: always 0 for local), `health`, `speech` (text, language, voice, output path inside the project) and `transcribe` (audio path, language) with word timings in the answer, `shutdown`. Limits enforced by the studio, not trusted from the sidecar: a start timeout, a per-request timeout from the declared speed, a cap on answer size, output files only under the path the studio gave, kill on timeout. A sidecar that declares more memory than the machine has free is refused before it loads. Write the protocol in `docs/dev/sidecar-protocol.md` with a version number.
- *Files:* `crates/topslate-sidecar/` (new), a stand-in sidecar as an example program in that crate (writes a tone, returns evenly spaced word timings).
- *Test first:* the stand-in completes hello, health, speech and transcribe; a sidecar that hangs is killed at the timeout; one that prints rubbish, exits early, writes outside its folder, answers too much, or speaks another protocol version is refused with a clear message; nothing is left running after any of these.
- *Do not:* download anything; let a sidecar choose its own output path; add a network call.

**F1b. Sidecars behind the existing voice and recogniser traits.** Size M.
- *Do:* `SidecarSpeech` and `SidecarTranscriber` implement the two traits. Sidecars are declared in `data/sidecars/*.toml` (name, command, kind, languages, model registry entry). `--voice-provider NAME` and `--recogniser NAME` on `estimate`, `generate` and `run`, remembered by the project like other options; `topslate doctor` lists each declared sidecar and whether it starts. The estimate shows 0 cost and the declared time. The MCP and chat tools get the two options through the one command table (effects unchanged).
- *Test first:* a stand-in project made end to end with the stand-in sidecar for voice and for word timings spends nothing and passes the output checks; a sidecar that is declared but not installed stops the command before anything is made, naming what to install; the option is remembered.
- *Golden case to add:* "F1 a run with stand-in sidecars makes a video and spends nothing".

**F8. The model registry.** Size M.
- *Why:* a creator must know what a model is, what its licence allows and that the file is the right one, before it runs.
- *Do:* `data/models/*.toml`: name, what it is for, languages, licence (SPDX name and the URL it was read from, with the date), whether commercial use is allowed, whether it is gated, file size, SHA-256, where the creator can get it. `topslate models list` and `topslate models check FILE` (hashes the file and says which entry it is, or that it is unknown). A sidecar refuses to start with a model file whose hash is not in the registry unless `--allow-unlisted-model` is given by the person.
- *Test first:* a file with a registered hash is accepted; a changed byte is refused; an entry without a licence, a size or a hash fails to load; a non-commercial licence is refused for registration.
- *Do not:* download; add an entry whose licence page was not read.

**F2a. Your own voice recordings.** Size M. *(Not in the required list; proposed because it is free, needs no model, and is the surest way to a voice a native speaker would publish.)*
- *Do:* `--voices FOLDER`, like `--pictures` (C6a): one recording per scene, named by scene id, title or number (`wav`, `mp3`, `m4a`). Each is converted by the media helper, measured, and used as the scene's voice; word timings come from the recogniser or the estimate. A missing or doubled scene stops the command before anything is spent. The existing checks apply (a voice longer than its scene stops the render; strict voice check compares the recording with the script).
- *Test first:* the sample spec completes with recorded stand-in tones and spends nothing on speech; a missing scene stops it; a recording longer than its scene is reported.

**F3. A local recogniser sidecar.** Size L. **Owner's yes needed for two downloads.**
- *Do:* first a half-day reading step, recorded in the ledger: read whisper.cpp's and one Indic recogniser's (AI4Bharat IndicConformer) own pages for licence, model sizes, Hindi and Marathi support and word-timestamp support, and propose one. Expected, not verified: whisper.cpp (MIT, a C++ program run as a helper like FFmpeg, a model file of about 1.5 GB). Then a small Rust sidecar program that runs the recogniser's own command-line program and translates its output to the protocol. Register the model in F8.
- *Measure (free):* word accuracy on the two A8 recordings (`samples/real-run/language-test/`) against their scripts, and on the English sample, next to the cloud recogniser's result already on disk; time and peak memory on this Mac. Recorded in `bench/`.
- *Test first:* with the real program absent, the sidecar says exactly what to install; with a recorded fixture of the recogniser's output, word timings in Devanagari come back in order and inside the audio's length.
- *Do not:* build the recogniser into `topslate`; download without the yes; claim an accuracy that was not measured.

**F2b. A local Indic voice sidecar.** Size L. **Owner's yes needed for the choice and the downloads; see Question 25.**
- *Do:* first a reading step, recorded in the ledger: for each candidate, from its own page: licence (commercial use?), gated or not, model size, memory, what it needs to run, Hindi and Marathi voices. Candidates to read, none verified: AI4Bharat Indic Parler-TTS and IndicF5 (need Python and PyTorch, several GB), and voices that run through a native runner such as sherpa-onnx (no Python). The owner picks. Then the sidecar for the chosen one, a registry entry, and three sample lines in Hindi and Marathi for the owner to hear before anything else is built on it.
- *Test first:* as F3: absent model says what to install; a fixture run produces a file the media helper accepts, of plausible length for its text; a number, a date and an English word inside a Hindi sentence are in the sample set.
- *Stop rule:* if no candidate with a usable licence reaches 3/5 by the owner's ear on the three lines, stop and report; the alternatives are F2a (own recordings) and an alternative cloud voice chosen by the owner (roadmap section 5), which would be a new task.
- *Do not:* use a non-commercial or unlicensed voice; ship a model.

**F10. Reading rates per script, from native readers.** Size S. *(Deferred from A3.)*
- *Do:* move the rate (23.5 visible characters a second, `crates/topslate-core/src/captions.rs`) into `data/captions.toml`, one value per script, passed into `validate`. Calibrate Devanagari with the owner or a reader they name: five captions at three speeds, the reader says which is comfortable; record the method and answers in `docs/phases/`.
- *Test first:* a Hindi caption that is too fast at the Devanagari rate and fine at the Latin rate is reported; a missing script falls back to the Latin rate with a note.

**F4. Hinglish captions.** Size M.
- *Why:* many Hindi viewers read Hindi in Roman letters.
- *Do:* `--captions hinglish` for a Hindi script: the voice stays Hindi, the captions are shown in Roman letters, English words in the script kept as written. A rule table in `data/` (Devanagari to everyday Roman spelling, not the scholarly one) plus a per-project list of fixed spellings. Word timings stay attached to the same words. Burned-in captions and the SRT and VTT files both follow the choice.
- *Test first:* a table of 40 common words and 5 sentences with the expected Roman form; conjuncts, nasal marks and the dropped final vowel; an English word in Devanagari context is left alone; timings count equals word count.
- *Owner check:* the owner reads the 5 sentences and one finished sample. *Do not:* use a model for this; send text anywhere.

**F5. Moj and ShareChat presets and safe areas.** Size S.
- *Do:* read each platform's own help or creator pages for size, length, file limits and the screen areas their buttons cover; add presets to `data/presets.toml` with the URL and date beside each value; the caption and callout placement respects the safe area.
- *Test first:* a caption at the default position lies inside each preset's safe area; each new preset passes the output checks.
- *Do not:* guess. A value the platform does not publish is recorded as "not published" and the preset uses the 9:16 default with that said.

**F6. Local text, for real.** Size S. **Owner's yes for one download (a local text server and one model).**
- *Do:* run `--text-provider local` (built in C6b, never run live) against a real local server for research and the script, in English, Hindi and Marathi. Record what works and what does not; fix what breaks. The owner reads the Hindi and Marathi scripts.
- *Do not:* promise quality; a local model that writes poor Hindi is a finding, not a failure of the task.

**F9. One whole video with no cloud call.** Size M.
- *Do:* a Hindi and a Marathi video made from a brief with local text (F6), own pictures (C6a) or local pictures (F7 if built), the local voice (F2b) or own recordings (F2a), the local recogniser (F3), and no music (there is no local music). `topslate run --offline` refuses to start if any step would call a cloud service, and a test proves no network connection is opened.
- *Golden case to add:* "F9 an offline run with stand-in sidecars opens no connection and spends nothing".

**F7. Local pictures through ComfyUI over HTTP.** Size L. **Optional: first in the roadmap's cut list after Windows and video clips. Recommended: decide after F9.**
- *Do, if approved:* an `ImageGenerator` that sends a workflow to a ComfyUI server the creator runs (a separate GPL program, never linked or shipped), polls, and saves the picture. Needs the owner to install ComfyUI and a picture model (several GB); on 16 GB it will be slow.

**F11. Samples and the native readers' rating.** Size S. **Owner.**
- *Do:* the same two scripts as A8, made with the best path from this phase; the owner and any reader they name rate voice and captions 1 to 5. Bars: Hindi at least 4, Marathi at least 3.5. Recorded like A8.

**F12. Phase F exit and documents.** Size S.
- *Do:* `docs/phases/phase-f-exit.md`; the documents due (`DOCS-PLAN.md`): Hindi and Marathi tutorial, local-model how-to, sidecar guide, model registry page; threat model updated for sidecars (a hostile sidecar, a hostile model file); risk register reviewed.

**Phase F exit test (fixed, from above):** native readers rate Hindi at least 4 and Marathi at least 3.5 for voice and captions; a local voice and a local recogniser each complete a run through the sidecar protocol. Roadmap addition: one full video made with no cloud call (F9).

**What can be done with no download and no spending:** F1a, F1b, F8, F2a, F10 (code), F4, F5, and the stand-in halves of F3, F2b and F9. **What cannot be finished without the owner:** the downloads in F3, F2b, F6 (and F7), the choice of voice model, the listening and reading in F2b, F4, F10 and F11.

### Phase G. Ecosystem

**Goal:** someone adds a voice, a style or a preset with one small file. **Exit test:** a style and a voice are added by pull request with no Rust change.

Required tasks: G0 list; G1 plugin manifest (tool, style, preset) with a schema; G2 style packs written by us; G3 registry index; G4 official publishing APIs only (YouTube Data API), behind explicit user action.

Added 2026-11-15 (idea 20, the owner's word "Add all"): G2's style packs grow into **video recipes**. One small file reproduces a whole channel format: style, pacing, captions, voice and presets. Recipes are shared by pull request, and the registry index (G3) lists them.

Added 2026-11-15 (idea 18, the same word): Phase J's missions (J1, in `ROADMAP-6-MONTHS.md` section 4) may take their topics from the creator's comments, read only through the platform's official interface with the creator's sign-in, and the week's drafts wait in J4's review queue for approval. Nothing is published without J5's standing permission.

### Phases K to N. What makes the studio different (added 2026-11-15)

**Where these come from.** On 2026-11-15 the owner asked for ideas to make the studio stand out in a crowded field: problems people pay several apps to solve today, and what made open-source projects spread on GitHub in 2025 and 2026. Twenty ideas were proposed, and the owner said: "Add all in the last phase maybe or choose what seems best". The competitor names and what made other projects spread were written **from memory, not checked in this session**. Each phase's first task re-reads what it relies on from the sources themselves.

**Where each idea went:**
- Ideas that extend an existing phase were added there: 18 to J (ideas from your comments), 20 to G (recipes) and to H9 (a public leaderboard). Idea 4's text editing is D5; its "fix a word in your own voice" part is in M.
- The rest form four new phases, placed **before release (H)** so the public release has them. The order is K, L, N, M.
- If time presses, M moves to after release first, then N; K and L stay.

**Rules for all four phases:**
- Each phase starts with a detailed list (K0, L0, N0, M0) that the owner approves, as D0 did. The goals below are fixed; the exit tests are proposed here and settled in that list.
- Part 1's out-of-scope list holds:
  - chat apps only through their official bot interfaces, never by reusing a personal sign-in;
  - review without a hosted service or accounts;
  - a cloned voice only of the person themselves, with recorded consent, and no avatars;
  - viewer data only through the platform's official interface, with the person's sign-in.
- Every model, download and spend needs the owner's yes, as in Phase F.

### Phase K. Indian languages, everywhere

**Goal:** a creator reaches viewers in ten Indian languages with captions native readers would publish, and can dub a video into them in their own voice. **Exit test (proposed):**
- native readers rate captions at least 4 for each language added;
- mixed Hindi-English speech is written word by word in the right script, measured on a fixed set;
- a 60-second video is dubbed from Hindi to Marathi in the creator's own consented voice and rated at least 3.5.

Tasks (K0 writes the detailed list):
- K1 **ten scripts shaped and checked** (idea 2): Tamil, Telugu, Bengali, Gujarati, Kannada, Malayalam, Punjabi and Odia beside Hindi and Marathi, each checked by a native reader before it is called supported; Roman-letter captions per language, as F4 did for Hindi;
- K2 **mixed-language recognition** (idea 3), each word kept in the script it was said in;
- K3 **translation** of a script, with a native reader's check;
- K4 **dubbing in your own voice** (idea 1), cloned only from the creator's own recording, with consent recorded in the project; a local model behind the sidecar protocol, its licence read first.
- K6 **Arabic, Chinese, Japanese and Korean scripts** (added 2026-12-03, Question 64): Noto fonts for the four scripts (pinned and checked by SHA-256, like A7); caption line   breaking for languages without spaces; right-to-left layout for Arabic (captions and callouts);   reading speeds per script in `data/captions.toml`, marked "not yet calibrated by a reader".; **Test first:** one-line scripts in each language: today refused with the characters named; after,   drawn, with Arabic read right to left (checked on images).; **Measure:** the program's size (GS10's 25 MB limit) and render speed with the new fonts.; **Owner's part:** a yes for the font downloads; a native reader for each language before the   README calls it "checked".

### Phase L. Trust: sources, safety and versions

**Goal:** a creator can show where every claim came from, knows before publishing what could get a video struck, and can compare and undo any version. **Exit test (proposed):**
- in a fixed set of scripts with planted invented sources and figures (including the F6 cases), every one is flagged before render;
- the pre-publish report catches each planted problem in a fixed set;
- two versions of a project are compared scene by scene and either can be restored exactly.

Tasks (L0 writes the detailed list):
- L1 **receipts** (idea 13): each claim in a script tied to a research source; a named source that is not in the research is flagged; sources added to the description and optionally on screen;
- L2 **pre-publish check** (idea 14): music rights risk, the AI-content label (C2PA), sameness against the creator's own recent videos (with J6), and consent for faces and voices, in one green, yellow or red report;
- L3 **versions** (idea 15): named versions of a project, a scene-by-scene difference of two versions (possible because the spec is text), and restoring any version;
- L4 **review without a server** (idea 15): a review page written as a file, timestamped comments brought back as a file, and the assistant proposing each comment as an edit for the person to accept.

### Phase N. Reach: from what you have to everywhere you post

**Goal:** one piece of content becomes a week of posts across platforms and languages, and a creator can ask for a video from their phone. **Exit test (proposed):**
- one video becomes clips for four platforms, a carousel, a post, chapters and descriptions in three languages, each passing its checks;
- a video is asked for from a phone chat, priced, approved there, and delivered, with every step in the audit log and the policy engine deciding.

Tasks (N0 writes the detailed list):
- N1 **ask from your phone** (idea 19): through Telegram's official bot interface first, and WhatsApp's official business interface only with the owner's account and yes. The studio runs on the creator's own computer; a price must be approved in the chat; the same policy engine and levels as `topslate chat`;
- N2 **one video, a week of posts** (idea 9);
- N3 **lessons from slides or notes** (idea 10), in Hindi and Marathi;
- N4 **an explainer from an article or PDF, with sources on screen** (idea 11, with L1);
- N5 **thumbnail and title lab** (idea 16): several versions, checked for readability at phone size, contrast and length;
- N6 **learn from your viewers** (idea 17): retention read through YouTube's official interface with the creator's sign-in; where viewers left, and why, fed into the next script.

### Phase M. Footage, further

**Goal:** footage work that creators pay for today, done on their own computer. **Exit test (proposed):**
- a noisy recording is cleaned and passes the loudness check, rated better by the owner;
- a screen recording gets zooms on clicks and its dead time removed;
- a two-person podcast switches to whoever is speaking, within half a second;
- a spoken question finds the right moment in an hour of footage.

Tasks (M0 writes the detailed list):
- M1 **clean up bad audio** (idea 5) with a local model behind the sidecar protocol;
- M2 **polish screen recordings** (idea 6): imported recordings, zooms on clicks, a smooth cursor, dead time removed;
- M3 **multi-camera and multi-speaker** (idea 7), switching to whoever is speaking;
- M4 **find any moment** (idea 8) across the creator's footage, by what was said or shown, on their own computer;
- M5 **B-roll from your own library** (idea 12), matched to script lines;
- M6 **fix a word in your own voice** (idea 4), with the K4 consent rule.

### Phase H. Release

**Split in two (2026-12-03, the owner approved ledger Question 64).** **First release, right after Phase E:**
E23's downloadable app (unsigned), the docs and gallery (H4) and launch kit (H7), the software bill of materials (H5), the
open benchmark's first version (E24, toward H9), and the Linux headless build (H2, moved forward so contributors on Linux can
build and test). Its first task, H0, lists it in detail for the owner's approval. **Second release, after Phases K, L, N, M, J
and G:** signing and notarisation (H1, needs the owner's Apple developer account), Windows (H3), the legal review (H6), the
leaderboard and report (rest of H9), the presentation (H10) and the documentation set (H11); its list is task H12. The exit
test below is the second release's; the first release's exit test is set in H0.

**Goal:** the public can install and trust it. **Exit test:** a signed, notarised Mac build installs on a clean machine; a Linux headless build passes `check.sh` and `golden.sh`; software bill of materials published; `SECURITY.md` present; the owner approves going public.

Required tasks: H0 list; H1 signing and notarisation; H2 Linux headless with a software encoder decided by measurement; H3 Windows; H4 docs and an output gallery; H5 SBOM and security policy; H6 legal review items (codec patents, model licences) answered by a lawyer, recorded by the owner. H7 the launch kit from `FUTURE-SCOPE.md` Horizon 1 (one-line install, gallery of ten videos with specs and costs, the 60-second demo, Hindi and Marathi READMEs). H8 (answered: the owner confirmed on 2026-11-12 there is no employer blocker). H9 benchmark publication and technical report, with a public leaderboard of AI video tools on cost, speed and Indian-language accuracy (idea 20, added 2026-11-15). H10 the presentation. H11 the documentation set of `DOCS-PLAN.md` complete and checked by `scripts/docs-check.sh`.

### After Phase H

Direction, goals and stop rules for what comes after release are in `docs/plan/FUTURE-SCOPE.md` (launch, reference, platform, institution). Nothing in it starts before Phase H's exit test. Two habits from it apply **now**: every measurement is kept in `docs/phases/` with machine, date and method (they become the public benchmark), and the spec file format changes only with a version and a migration.

---

## Part 6. When something goes wrong

Think in this order. Do not guess; do not patch the symptom.

| What you see | What to think | What to do |
|---|---|---|
| Your new test passes before you wrote the code | The test does not test the behaviour | Rewrite the test until it fails for the stated reason |
| The test fails for a different reason | Typo, wrong fixture, or a real second bug | Read the message fully; fix the test set-up; if it is a real second bug, write it in the ledger and finish the current task first |
| `check.sh` fails on lints | The lint is usually right | Apply the suggested fix. Never add `#[allow]` without a `Ruling:` line saying why |
| `check.sh` fails on licences | A new dependency | Remove it or pick another. Never edit `deny.toml` to allow GPL/AGPL/unknown |
| A golden case fails | You changed a promise | Undo and rethink. If the promise itself must change, stop and ask |
| A test is flaky | Timing, shared files, or real concurrency bug | Run it 20 times; find the cause. Never retry-until-green, never mark ignored |
| A provider says "slow down" | Rate limit | Honour the wait; do not loop faster; record the wait in the ledger |
| A provider refuses content | Not predictable from the prompt (seen once on music) | Report it; the run already says how to retry; do not rewrite prompts to evade |
| A provider's answer has a new shape | Their API changed | Save the answer as a fixture with secrets removed; write a failing test from it; then fix the parser |
| The media helper is "not found" | `TOPSLATE_FFMPEG_DIR` is not set or the helper is not built | `export TOPSLATE_FFMPEG_DIR=$PWD/tools/ffmpeg/out/bin`; build with `tools/ffmpeg/build.sh` (needs the owner's earlier approval; already given for 8.0.1) |
| The same fix failed twice | You do not understand the cause yet | Stop changing code. Write what you know, what you tried, and what you would test next, in the ledger. End the turn |
| The task text and the code disagree | The code is the truth about today; the task is the truth about intent | If the intent is still reachable, do it and write a `Ruling:`. If not, stop and ask |
| You ran out of context or time mid-task | The next agent must be able to continue | Commit what is green, or stash nothing and leave the tree clean; write "In progress: what is done, what is next" in the ledger |

**Simulated risks for the next phases, and the right path:**

- *B2 could make things worse* if the provider's limit is per minute across all models. Then pacing must be shared, not per model. Path: read the "slow down" answers from B1 first; decide from data.
- *B3 could silently change the picture* (a cached segment made by an older compositor). Path: the `compositor_version` in the key, and the frame-identity test.
- *A2 invalidates old pictures once.* Path: say it; do not try to keep both prompt versions alive in one project.
- *C2 is the largest new attack surface.* Path: file roots first, tools second; no tool that deletes or reads secrets.
- *D could swallow the project* (it is where editors spend years). Path: clips, cuts, captions, export. Nothing else until E.

---

## Part 7. Dos and don'ts, in one place

**Do:** read before writing; test first; one task; small commits; run both gates; write rulings; report bad news plainly; ask when money, downloads, scope or irreversible actions are involved.

**Don't:** skip ahead; batch tasks; weaken tests, caps or golden cases; hard-code models or prices; add languages or `unsafe`; copy from GPL/AGPL or unlicensed code; spend or download without a yes; touch the owner's files; push or publish; claim "done" without the output in front of you; start a subagent swarm (the owner asked for one agent at a time).

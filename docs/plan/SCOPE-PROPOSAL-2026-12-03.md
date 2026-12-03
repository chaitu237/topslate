# Scope proposal, 2026-12-03: what to add, what to move

**Status: APPROVED by the owner on 2026-12-03 ("Approve all", ledger Question 64) and applied to `MASTER-PLAN.md` and the task list in `PROGRESS.md`. This file stays as the record of why.**
On approval, the approved parts are copied into `MASTER-PLAN.md` and the task list in `PROGRESS.md`,
and this file stays as the record of why. Written by Claude Code / Opus 5.5 after a review of the whole
plan, asked for by the owner ("check the overall scope ... how can we improve the scope", then "Yes,
draft them").

## 1. Where the plan stands (measured from the ledger, 2026-12-03)

- 82 tasks done, 4 waiting for the owner (C6c, F6, D10, D11), 1 cut (F7), 44 open.
- Phases A, B, C, F, I are done; D is done apart from the owner's two items; E has 6 tasks left
  (E18, E19, E20, E21, E7, E8); J, K, L, N, M are not started; G and H are one line each in the
  ledger, and the master plan already names about 15 tasks inside them.
- The repository is public (2026-12-03) with a README that says what works today.

## 2. Gaps the plan does not close soon enough

| Gap | Why it matters | Where the plan has it now |
|---|---|---|
| **No real AI video clips.** The video capability exists in the provider framework (E12) but only the free placeholder offers it; real videos are pictures with camera moves | The tools people compare TopSlate with (Kling, Higgsfield, TopView) are known for moving AI video | Nowhere: F7 was cut, C6c (an aggregator for pictures) waits for the owner |
| **Hard to install.** A newcomer needs Rust, a 15-minute build and an FFmpeg build | Most visitors to the GitHub page stop at that step | Phase H (H7 one-line install), the last phase |
| **No automatic checks on GitHub** | Outside pull requests are not tested; no "checks passing" signal on the page | Nowhere |
| **Mac only** | Most would-be contributors cannot build it | Phase H (H2 Linux, H3 Windows) |
| **Arabic, Chinese, Japanese, Korean cannot be drawn** | The README says "multilingual"; these are among the largest creator markets | Nowhere (K is about Indian languages) |
| **A test writes into the person's real data folder** (`~/Library/Application Support/TopSlate/sidecars/parler/sidecar.py`) | Tests must never touch a person's files | Nowhere (seen 2026-12-03) |

## 3. Proposed new tasks

Each follows rule 2.2: the test first, the smallest change, `check.sh` and `golden.sh`, a commit, the
ledger. Sizes as in the plan (S, M, L).

### E22. Checks on GitHub for every push and pull request (S)

- **Do:** a GitHub Actions workflow on a macOS runner: formatting, lints, `cargo deny`, and the tests
  that do not need the media helper; the FFmpeg helper built once and cached; a "checks" badge in the
  README. Pull requests from forks run with no secrets.
- **Test first:** a pull request that breaks formatting is marked failed; one that does not is marked
  passed (shown on a test branch, both results recorded).
- **Measure:** minutes per run (free for public repositories; recorded).
- **Owner's part:** a yes for the workflow file (it runs on GitHub's machines).

### E25. Tests never write to a person's own folders (S)

- **Do:** every place a test reaches the data folder, the projects folder, the spending file or the
  Keychain goes through a setting the test points at a temporary folder.
- **Test first:** a check that runs the whole test suite with `HOME` pointed at an empty temporary
  folder and fails if anything appears under the real one's `Library/Application Support/TopSlate`
  (the Parler `sidecar.py` write is the known case).
- **Owner's part:** none.

### C6c, widened. One aggregator for pictures **and video clips** (L)

- **Change:** C6c today is "one picture aggregator; the owner chooses which and the spend limit". Widen
  it to pictures **and short video clips** from one service with one key, so models such as Kling,
  Veo or Seedance arrive as data files in `data/catalog/`, through the async jobs of E12b.
- **First step:** re-read the candidate services' own pages (models, prices, terms, whether their
  licence allows commercial use of the output) and bring the owner a short comparison. Nothing is
  chosen from memory.
- **Test first:** against a fake server, a video job is priced before it runs, refused without an
  approval, survives a restart while waiting, and lands on the Studio timeline as a clip; a model
  with no price on file cannot run.
- **Measure:** one real 5-second clip, its price shown first and its bill equal to the estimate.
- **Owner's part:** which service, a key, a spending limit, and a yes for the one real clip.

### E23. A Mac app anyone can download (M)

- **Do:** each release builds the app with `dx bundle`, puts the FFmpeg helper inside it, and
  attaches an unsigned `.dmg` to a GitHub Release, with the steps to open an unsigned app written on
  the release page. Signing and notarising stay in H1 (they need an Apple developer account).
- **Test first:** on a clean user account on this Mac, the downloaded `.dmg` opens, the app starts,
  and the stand-in video is made with no Rust and no build.
- **Measure:** the download's size, and the time from download to the first video.
- **Owner's part:** a yes for each release (a release is a publication).

### E24. The open benchmark, first public version (M)

- **Do:** turn `bench/` into a page anyone can reproduce: cost per finished minute, time to the first
  video, time and cost of a one-line change, caption timing accuracy, loudness, memory, with the
  machine, date and method of every row. Our own numbers first; other tools only where their output
  was measured on the same machine.
- **Test first:** `bench/run.py --check` fails when a row has no machine, date, method or source.
- **Owner's part:** a yes before any other tool's numbers are published.

### K6. Arabic, Chinese, Japanese and Korean scripts (L)

- **Do:** Noto fonts for the four scripts (pinned and checked by SHA-256, like A7); caption line
  breaking for languages without spaces; right-to-left layout for Arabic (captions and callouts);
  reading speeds per script in `data/captions.toml`, marked "not yet calibrated by a reader".
- **Test first:** one-line scripts in each language: today refused with the characters named; after,
  drawn, with Arabic read right to left (checked on images).
- **Measure:** the program's size (GS10's 25 MB limit) and render speed with the new fonts.
- **Owner's part:** a yes for the font downloads; a native reader for each language before the
  README calls it "checked".

## 4. Proposed order

Today's order after E17 is E18, E19, E20, E21, E7, E8, then J, G, K, L, N, M, H.

**Proposed:**

1. **E18** Export and share (as planned).
2. **E22** Checks on GitHub, then **E25** tests never touch a person's folders. Small, and they protect
   everything after them.
3. **C6c widened** (pictures and video clips), once the owner has chosen a service. Until then it stays
   `[!]` and the next task goes ahead.
4. **E23** A Mac app anyone can download.
5. **E19, E20, E21, E7, E8** as planned.
6. **A first public release** (H0 split in two): E23's app, the gallery and launch kit (H4, H7), the
   software bill of materials (H5), the benchmark (**E24**, H9), and the Linux headless build (H2,
   pulled forward for contributors). Signing (H1), Windows (H3) and the legal review (H6) stay in a
   second release.
7. Then **K (with K6)**, **L**, **N**, **M**, **J**, **G**, released as updates every few weeks.

**Why this order:** the plan's own future-scope file says release well and early, and allows M and N to
move after release "if time presses". People cannot try what they cannot install, and contributors
cannot help with what is not checked automatically. J (the operator that publishes on its own) is
moved after the features creators touch directly, because it needs the most trust.

## 5. What does not change

- Every rule in Part 2: one task at a time, the test first, never weaken a test, the owner's yes for
  every spend, download and publication.
- The goals and exit tests of phases J, K, L, N, M, G and H, apart from H's split into two releases.
- The four items waiting for the owner (C6c, F6, D10, D11).

## 6. What the owner decides

| # | Decision | Default if approved as a whole |
|---|---|---|
| 1 | Add E22, E23, E24, E25 and K6 | Added |
| 2 | Widen C6c to video clips | Widened |
| 3 | The new order in section 4 | Adopted |
| 4 | Split H into a first release (unsigned app) and a second (signed, Windows, legal) | Split |

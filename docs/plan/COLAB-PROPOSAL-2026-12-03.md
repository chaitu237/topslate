# Using a free Colab GPU for TopSlate's development: proposal, 2026-12-03

**Status: PROPOSED (ledger Question 65). Nothing here is binding until the owner approves it.**
Written by Claude Code / Opus 5.5 after the owner asked how a 16 GB Colab GPU (free tier: T4 or TPU,
no Pro, two accounts) could be used for development, rendering and the plan, pointing at
`github.com/alesha-pro/tools/tree/main/colab-g4-glm53` as one method.

## 1. What Colab allows (read on Google's FAQ, 2026-12-03)

From "Which activities are restricted in Colab?" on `research.google.com/colaboratory/faq.html`:

- **Disallowed on every Colab runtime, free or paid:** file hosting, media serving or other web
  services not related to interactive compute; connecting to remote proxies; **using multiple
  accounts to work around access or resource usage restrictions**; **creating deepfakes**;
  containerization to get around anti-abuse policies (and others not relevant here).
- **Disallowed on free runtimes** (no positive compute-unit balance), which may be stopped without
  warning: **remote control such as SSH shells and remote desktops**; **bypassing the notebook UI to
  interact mainly through a web UI**; running distributed computing workers.
- Colab **prioritises people actively programming in a notebook**; resources are not guaranteed.

**What that means here:**

| Idea | Free tier |
|---|---|
| The `colab-g4-glm53` method (SSH port-forward from the Mac to a model server on a 96 GB G4) | **Not allowed** on free runtimes (SSH, a web service), and it needs paid compute units and a G4 anyway |
| TopSlate on the Mac calling a server on Colab as a "provider" | **Not allowed** on free runtimes (a web service reached remotely) |
| Two Google accounts used by one person to get more free GPU time | **Not allowed** on any runtime |
| Two accounts used by two different people, each for their own notebook work | Allowed |
| A person running a notebook by hand that makes files, then downloading them | **Allowed** (interactive compute) |
| Lip-sync or voice cloning of a person | **Risky:** Colab bans deepfakes. Even with the person's consent (K4, M6), keep these off Colab |

The official `google-colab-cli` (announced by Google on 2026-06-05) runs code on Colab from a terminal.
Whether its free use counts as "bypassing the notebook UI" is **not stated** on the FAQ; this plan does
not depend on it.

## 2. What a free T4 is good for in this project

A T4 has 16 GB of memory and is several times slower than current cards; a TPU suits JAX training,
not the PyTorch models used here, so **the TPU is left out**.

### A. Measuring models before we build on them (the main use)

Short, hand-run notebooks that answer a question the plan has, with numbers written into the ledger
and the benchmark (E24). Each one: the model's licence read first; its download and the notebook
named in the ledger with the owner's yes (rule 3).

| Question the plan has | What the notebook measures | Task it serves |
|---|---|---|
| Can a free model make our video clips? | Wan 2.1 T2V 1.3B and LTX-Video: seconds per 5-second clip at 480p, memory, a look by eye, the licence | C6c (the alternative to a paid aggregator) |
| Is a bigger recogniser worth it for Hindi and Marathi? | Whisper large-v3 against small on our D10 Marathi talk and the Hindi samples: word error rate, timing error | K2, D5 |
| Is a bigger script writer good enough in Hindi and Marathi? | A 14B-class model (4-bit) against Qwen3-8B on the F6 briefs: invented figures counted, native reader's score | F6, K1 |
| Can we translate scripts? | IndicTrans2 on ten scripts, read by a native reader | K3 |
| How fast is the Indic voice on a GPU? | Indic Parler-TTS: seconds of work per second of speech on a T4 against this Mac (about 3 to 1 measured) | F2b, K |

### B. Making heavy pieces in batches (no server, no tunnel)

TopSlate already takes pictures and footage made elsewhere (`--pictures FOLDER`, `topslate import`).
So a clip can be made on Colab **by hand** and brought back:

1. TopSlate writes a small **job file** for the scenes that need clips: the scene id, the prompt, the
   size and length (new, small).
2. A person opens the TopSlate notebook on Colab, uploads the job file, runs it; the notebook makes
   each clip with the chosen model and gives one `.zip` to download.
3. TopSlate imports the clips as footage scenes; the rest (voice, captions, music, checks, the final
   video) is done on the Mac as today.

Nothing listens on Colab, nothing connects to it from the Mac, and the cost in TopSlate's board is
"free, made on your Colab". This is the allowed way to use the free tier for the C6c gap.

### C. What stays on the Mac

- **Rendering the final video.** The Mac draws and encodes 7 to 20 times faster than real time with
  Apple's hardware encoder; Colab (Linux) has no such encoder, and a software H.264 encoder (x264) is
  GPL, which the shipped helper avoids. There is nothing to gain.
- **The checks** (`check.sh`) run on GitHub (E22). **The golden evals** stay on this Mac and GitHub.
- **Anything with a person's own voice or face** (K4, M6): local models or a paid service, never Colab.

## 3. Proposed tasks (into the plan only with the owner's yes)

| Task | Size | What | Owner's part |
|---|---|---|---|
| **C6d** Clips made on Colab, brought back by hand | M | The job file out, the notebook (in `tools/colab/`, run by a person), the import of the `.zip` back as footage scenes; tested with the stand-in clip maker so the tests need no GPU | A yes for each model the notebook downloads; running it on Colab |
| **E24b** Model measurements on a T4 | S each | The five notebooks of section 2A, each a row in the benchmark with machine, date and method | A yes for each download; running them |

Both sit after C6c in the order. If C6c's paid aggregator is chosen, C6d stays as the free route.

## 4. Two accounts

Use **one** account for the project's Colab work. A second account is fine for a **second person**
doing their own notebook work (for example a collaborator measuring a model). Switching between two
accounts to get more free GPU time is against Colab's rules and can get both accounts stopped.

**If more GPU time is needed later, the allowed routes** (each a spend, so the owner's yes): Colab's
paid plans (pay-as-you-go compute units, which also lift the free-tier restrictions above), or
another provider's free GPU allowance under its own rules (read before use; not checked here).

## 5. What the owner decides

| # | Decision |
|---|---|
| 1 | Use the free T4 for the measurements in 2A (each download with a yes) |
| 2 | Add C6d (clips made on Colab, brought back by hand) |
| 3 | One account for Colab work; no switching to stretch the free time |

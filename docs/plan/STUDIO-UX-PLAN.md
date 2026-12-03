# The studio: product and interface plan (Phase E, version 3)

Written 2026-11-17 by Claude Code / Sonnet 5.5, after the owner said the first screens "look quite basic" and
asked for something in the family of Higgsfield, CapCut, InVideo, Filmcraft, TopView, Kling and OpenArt,
with "a lot of model providers and api providers", the tools and features of such software, planned
properly. This document replaces the screen list of the earlier Phase E plan (E3a to E5). What is already
built and stays: the preview and its sound (E1), the door `topslate-api` (E2), the welcome, key and settings
(E6).

## 1. What I looked at, and how far to trust it

I searched the web for each product on 2026-11-17. The results are mostly the products' own marketing pages
and third-party review sites, which disagree on prices and limits. So **this plan takes patterns (what the
products offer and how they are laid out), not figures**, and copies no product's look, wording, icons or
assets: a similar kind of tool, not a lookalike. I could not look at the products' screens, only read about
them; the layouts below are my reading of descriptions plus what I know of such editors, and the owner should
treat them as a proposal to react to.

| Product | What the sources say it offers | The pattern worth taking |
|---|---|---|
| **Higgsfield** | A "cinematic" studio: Cinema Studio picks lenses, sensor type and camera movement before generating, stacking up to three camera axes; Soul ID fixes a character from reference photos across shots; an "AI Director" turns a brief into shots; Marketing and LipSync studios | Directing, not prompting: camera presets and a shot list; a reusable character identity |
| **CapCut (desktop)** | A multi-track timeline, keyframes, a graph editor for curves, colour grading; auto captions, background removal, noise reduction, text to speech, script to video, filler-word removal, motion tracking; a very large template library | A real timeline editor with one-click AI tools and templates |
| **InVideo AI** | Prompt, generate, edit, publish: pick a workflow, fill a short brief (audience, platform), get a script, footage and voice; edit by typing commands ("delete scene 3", "change the voice") or in Edit Script and Edit Media tabs; a newer timeline editor | A guided brief, then editing by words as well as by hand |
| **Kling** | Text to video, image to video, first and last frame, motion brush (draw where things move), camera control, lip sync, video extension, many model versions, a credit price per clip | Rich per-model controls, and a price shown for each generation |
| **TopView** | E-commerce: paste a product link and an agent extracts the product, writes a script, assigns an AI avatar and voice (30+ languages) and assembles an ad; avatars with lip sync; batch variants for A/B tests | Link to video; avatars; batch variants |
| **OpenArt** | About 100 image and video models from many makers in one credit system; characters from up to four reference images; training your own style or character; a one-click story that goes from idea to script, storyboard, key images, clips, stitched video | One place for many models; characters; story to storyboard to clips |
| **Filmcraft** | I could not tell: the results describe at least three different products (an open-source editor, a browser studio with a timeline, a short-video generator). I have **not** used it as a reference | (none; the owner may say which one is meant) |

What all of them share, and this plan therefore treats as the product's shape:
1. **A Home with several ways to start** (an idea, a script, a link, an image, your own footage, a template).
2. **A prompt-first generation workspace** with a model picker, reference inputs, a handful of controls
   (shape, length, quality, camera, seed) and a price or credit cost shown before you press the button.
3. **A history of generations** to compare, reuse and drop onto a timeline.
4. **A project workspace**: preview, timeline, a panel of media and tools, and an inspector for what is selected.
5. **Characters and styles you can reuse**, and **brand kits and templates**.
6. **AI tools one click away** (captions, background removal, voice, silence removal, reframing).
7. **Many models behind one credit system**, with the list changing all the time.

What we have that they do not, and must keep visible because it is the reason to choose this product: it runs
**on your computer** and works **offline**; **nothing is spent without a price and a yes**; your **script and
project are plain files** you own; **Hindi and Marathi** are first class; you can **edit by the words you hear**
in your own footage; **an agent can drive the same door** a person uses; every claim and cost has a record.

## 2. Information architecture

```
┌ left rail ┐
│ Home        projects, recent, "Create" entry points, templates
│ Create      the guided flows: Idea → video · Script → video · Footage → clips · (later) Link → video · Image → video
│ Generate    the model workspace: run any model, see history, send results to a project
│ Studio      the project: preview, timeline, panels, inspector, export   (opens a project)
│ Library     assets · characters · voices · brand kits · templates
│ Models      providers and models: keys, what each can do, what it costs, health
│ Queue       what is running, what it costs, what is waiting for your yes
│ Settings    health, keys, limits, folders, language, storage
└───────────┘
```
A top bar shows the project name, undo and redo, the cost chip (spent today / this project), the queue
indicator and **Export**. A command palette (Cmd-K) reaches every command and screen; it is also where a
person types a plain-words instruction ("make scene 3 shorter", "add Hindi captions"), which runs through the
same door as the agent (E20).

### The Studio layout (the editor)
```
┌ top bar: project · undo redo · cost · queue · Export ──────────────────────────────┐
├ tool rail ┬ panel (Media / Generate / Text / Audio / Effects / Templates) ┬ preview ┬ inspector ┤
│           │                                                               │         │ (what is │
│           │                                                               │         │ selected)│
├───────────┴───────────────────────────────────────────────────────────────┴─────────┴──────────┤
│ timeline: tracks (video · overlay · captions · voice · music), ruler, zoom, snap, playhead        │
└────────────────────────────────────────────────────────────────────────────────────────────────┘
```
Narrow windows fold the inspector and the panel into drawers.

### The Generate layout
Left: **model picker** (search, filter by what it can do: image, video, voice, music, lip sync, upscale;
favourites; each row shows the maker, a cost hint and a health dot). Centre: **prompt** and **references**
(drop images, a first and last frame, a character, a video to extend), then the **controls the chosen model
declares** (shape, length, resolution, camera preset, seed, count) drawn from its schema. Right: **the price**
for exactly these settings, a "Generate" button that asks for a yes when it will spend, and the **queue**.
Below: **history**, a grid of results to compare, favourite, reuse the settings of, and add to the project.

## 3. The tools and features, and what already backs each

Phases: **M1** first shipped slice, **M2** and later as listed in section 6. "Backed" means the engine part
exists today.

| Area | Feature | Backed by | When |
|---|---|---|---|
| Start | Idea to video (brief → script → storyboard → shots → voice → music → timeline) | research, generate, render (text model, stand-ins) | M1 |
| Start | Script to video; footage to clips | spec file; D1 to D9 | M1, M2 |
| Start | Link to video (a product page → script, shots, voice) | none | later |
| Start | Templates and brand kits | none | M5 |
| Generate | Image, video, voice, music, lip sync, upscale, background removal by any listed model | image, speech, music exist; **video, lip sync, upscale need the framework (section 4)** | M3 |
| Generate | Camera presets, first/last frame, reference images, character, seed, count | schema in the framework | M3 |
| Generate | Price before running; history; compare; reuse settings | jobs, estimate, caps | M3 |
| Characters | A reusable identity from reference images, used across shots | none | M3 |
| Timeline | Multi-track, trim, split, move, snap, zoom, ripple, markers, undo/redo | edit commands with inverses (D4); tracks exist in the model | M2 |
| Timeline | Keyframes (position, scale, opacity, volume), speed | model has fields for fades, gain; keyframes are new | M4 |
| Captions | Auto captions (heard words), styles and animation, Hindi, Marathi and Hinglish | transcribe, captions, Hinglish (F4) | M2 to M4 |
| Audio | Voiceover, music, ducking, loudness, noise reduction | mixer, ducking, loudness; noise reduction is new | M2 |
| Footage | Edit by transcript, remove silence and fillers, highlights, clips, 9:16 reframe | D5, D7, D8 | M2 |
| Effects | Transitions, filters, colour, text and sticker overlays | new | M4 |
| Export | Sizes per platform (incl. Moj, ShareChat), copy without redrawing, hand-off to an editor, batch variants | presets, D6, D9 | M2, M5 |
| Words | Edit by typing a plain-words command | the door and the agent | M3 |
| Trust | Price shown first, caps, receipts, review, versions | caps, jobs, history | all |

## 4. Many providers: how the app can have "a lot" of them

The current provider layer has one fixed slot for each job (one image maker, one voice, one music maker).
That cannot grow to dozens of providers and hundreds of models, and it has no video, lip sync or upscaling.
**`docs/plan/PROVIDER-FRAMEWORK.md` designs the replacement**: a registry of models described in data files,
each with the capabilities it has, the controls it accepts, its price rule and its job style (instant or
submit-and-wait); a generic adapter that talks to a service from a data "recipe" so that adding a provider
is mostly a data file; and the same spend gate in front of every call. The Models screen and the Generate
screen are drawn from that registry, so a new model appears without new screen code.

## 5. The look

Dark first, because the products in this family are dark and because video is judged on a dark surround; a
light theme follows the system. Not a copy of any of them.
- **Tokens, not styles**: colour, space, radius, type, motion and shadow are tokens in `data/ui/theme.css`.
  Surfaces step in three greys; one accent colour (a violet-blue) and a second for "generating" (a warm tone);
  success, warning and danger colours; every text colour at 4.5 to 1 against its surface, controls at 3 to 1.
- **Type**: the system font (SF Pro) for Latin and the system Devanagari font for Hindi and Marathi, at a
  small set of sizes; numbers in tabular figures; no all-caps walls.
- **Density**: compact like an editor (28-point controls, 8-point grid), roomy on Home and Create.
- **Components** (each with keyboard behaviour and labels, tested): button, icon button, toggle, segmented
  control, select and searchable combobox, slider with a number field, tabs, list and grid with selection,
  card, panel, drawer, modal, popover, tooltip, toast, progress ring and bar, empty state, skeleton, badge,
  tag, drop zone, tree, context menu, command palette, resizable splitter.
- **Icons**: our own small SVG set drawn for this product (no icon pack from another product, no scraped art).
- **Motion**: short and optional (reduced motion is honoured); generation shows progress, never a blind spinner.
- **Keyboard**: Space plays, J K L shuttle, arrows step a frame, S splits, Cmd-Z and Cmd-Shift-Z undo and
  redo, Cmd-K opens the palette, Cmd-E exports, a shortcut sheet is one key away, and all are listed in Settings.
- **Language**: every sentence comes from `data/ui/en.toml` so Hindi and Marathi can follow (Phase K).

## 6. Milestones, each shippable and measured

Order follows risk: the shell and the framework first, because everything stands on them; the timeline next,
because it is the largest piece of work.

| M | What a person can do at the end | Acceptance (measured) |
|---|---|---|
| **M1 Shell and the first creation** | Open the app to a Home; create a project from an idea; get a script and a storyboard of shots with stand-ins; see them in the preview; export | A new user goes from launch to an exported stand-in video in under 5 minutes with no key; every screen audited (E7 method); the look is reviewed by the owner on screenshots |
| **M2 The editor** | Open a project in the Studio; trim, split, move, ripple, snap; captions from heard words; voice and music tracks; undo and redo | The timeline holds 200 clips and scrolls and zooms at 60 frames a second; every edit equals its `topslate edit` command; no edit takes the project past what the file allows |
| **M3 Generate and many providers** | Pick any model from the registry; run it with its own controls and see its price first; results land in history and on the timeline; reuse a character | Two image, two video, two voice and one music provider listed from data files; a new provider added with a data file and no screen code (shown by a test); an unapproved spend is refused in every path |
| **M4 Polish tools** | Keyframes, speed, transitions, filters, text and sticker overlays, noise reduction, background removal | Each tool has an undo, a keyboard path, a test; effects are the same in preview and export (byte for byte at the test points) |
| **M5 Library, templates, brand kits, batch** | Save and reuse characters, voices, brand kits and templates; export several variants at once | A template made in one project opens in another with the brand swapped; a batch of 5 variants renders and passes the checks |
| **M6 Release readiness** | A VoiceOver walk-through; a clean-account install; the Phase H work | The Phase E exit test in the master plan |

## 7. Decisions taken now (each can be reversed by the owner)

- **The look**: dark first, one violet-blue accent, system fonts, our own icons (section 5).
- **Layout**: the left-rail and Studio layouts in section 2.
- **Order**: M1 to M6 as above; the shell (E10) first.
- **Providers**: the framework is built and tested with the free stand-ins and the providers already in the
  program (Gemini, OpenAI-compatible, Anthropic, local sidecars); **a real video or lip-sync provider is added
  only with the owner's yes, a key and a spend limit** (rule 2.5). Which one first is the owner's choice;
  my suggestion is the one the owner already has a key for.
- **Editing by plain words** goes through the door, never around it.
- **No telemetry, no account, no cloud sync** (rule 2.4): these products need accounts and credits because
  they are services; this one is software.

## 8. Risks

- **Scope.** This is months of work, not weeks. The milestones are ordered so each one is usable.
- **Cost.** Video generation is expensive per clip. The price-first rule, the caps and the free stand-ins are
  what keep development and testing free; a real provider is never called in a test.
- **Provider churn.** Models and prices change weekly. Data files with a "read on" date, health checks and a
  recorded-response test for each adapter limit the damage (framework document, section 7).
- **Terms and safety.** A provider's terms may forbid some uses; likeness and consent matter for characters
  and lip sync (Phase K rule: your own voice only); the pre-publish check (L2) is where labels live.
- **Web view limits.** A timeline with hundreds of clips and thumbnails needs a canvas or a virtual list, not
  one element per clip; E15 starts with a measurement spike (E1's method) before the design is fixed.
- **Look-alike risk.** The plan copies patterns and no one's trade dress.
- **Disk.** Builds are large (the debug build is 12 GB) and this Mac has been near full all day: Question 59.

## 9. What I need from the owner

1. A look at the proposal (section 2 and 5) and a word on what to change; screenshots will follow from M1.
2. Which of the reference products matters most for **Create** (idea to video, link to video, or avatars).
3. Which **Filmcraft** is meant.
4. For M3: which video provider first, and a key and a spend limit when we get there.
5. Free disk space (Question 59).

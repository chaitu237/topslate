# 04 - Open source and the Rust ecosystem

Research date: 2026-11-11. Status: IN PROGRESS (checkpoint 1; sections below marked "pending" are not yet researched).

## Summary

Pending final synthesis. Findings so far:

- ArtCraft (storytold/artcraft) is real: a Rust + TypeScript desktop app on Tauri 2 for AI image and video creation, where a 2D canvas or 3D staged scene is the control signal sent to hosted models. It is dual MIT / Apache-2.0 since a relicence in October 2026 (previously "fair source").
- FilmCraft and SoundCraft are real names. They are separate repositories in the same GitHub organisation, part of a family of roughly 13 "Craft" apps (clean-room Rust reimplementations of well-known creative tools). Most are early alpha or in development.

## ArtCraft findings

### What it actually is

- Repository: github.com/storytold/artcraft. Self-described as an "IDE for artists": an interactive desktop tool for AI image and video creation with 2D compositing (layers, background removal, drawing), 3D staging (backdrops, props, posed mannequins, camera placement, kitbashing), image-to-3D-mesh, image-to-location (consistent environments for multi-shot work), masking and inpainting, and image-to-video. [1][2]
- The core idea: the composed scene, not a long text prompt, is the control signal for the generative model. [3]
- Stack: Rust and TypeScript on Tauri 2. Building needs Rust, Node.js 20+, and the Tauri 2 CLI. Repository folders include `artcraft-native`, `crates`, `frontend`, `packaging`. [1][3]
- Providers: its own hosted catalogue (62 models: 16 image, 25 video, 5 music and sound, 11 3D mesh, 5 world / Gaussian splat; families include Nano Banana, GPT Image, FLUX, Seedream, Seedance, Kling, Veo, Sora, Vidu, MiniMax, Suno, Hunyuan 3D, Tripo3D, Meshy, Rodin, Marble) plus user-linked Grok, Midjourney, Sora and World Labs accounts. Kling, Google, Runway and Luma are planned. Some catalogue entries are disabled or restricted. [1][2]
- Licence: dual MIT or Apache-2.0, with a NOTICE file listing third-party material that is NOT covered (sound effects, textures, motion data, Mixamo-derived renders, meme images). [1][2][3]
- Popularity and maturity (as of 2026-11-11): about 40.6k stars, 6.3k forks; latest release v0.41.1 (2026-11-07); pre-1.0; roughly 550 open issues. The public git history was reset in September 2026 (the repository page shows only 54 commits), so earlier history cannot be audited. [1][3]

### Open versus closed

- Open: the desktop client.
- Not open or not local: generation runs on provider servers; the default path uses paid ArtCraft credits; the backend is a separate `artcraft-services` codebase that a reviewer reports as having no recognised licence; sign-in is required even to try the app; no local models yet. [3]

### The "Craft" app family (FilmCraft, SoundCraft and others)

- The organisation hosts about 80 repositories. Confirmed from the organisation page: `filmcraft` (nonlinear video editor, Rust, Apache-2.0, about 18.0k stars), `effectcraft` (motion graphics and compositing, about 8.6k), `wordcraft`, `pdfcraft`, `gridcraft`, `designcraft`, `figcraft`, `craft-libs` (shared Rust libraries, 414 stars), `craft-anything` (about 28k stars), all updated on 2026-11-11. [5]
- A reviewer lists the full family as PhotoCraft, FilmCraft, LightCraft, PdfCraft, VectorCraft, DesignCraft, EffectCraft, FigCraft, WordCraft, SoundCraft, DeckCraft, CADCraft and GridCraft, and notes most are early alpha or in development. Sceptics have called them vaporware until shown otherwise; an issue asks the team to freeze five of them. [3]
- PhotoCraft is the furthest along (v0.8.2, 2026-10-12; described as a clean-room Rust image editor); an independent test found material limitations. [4]
- So our prototype's names match reality as repository names, but they are NOT tools inside ArtCraft. They are separate, very young, largely AI-assisted clean-room apps. Detailed architecture of FilmCraft and SoundCraft: pending (page fetches failed on first attempt).

### Worth learning or integrating

Pending.

## Programmatic video frameworks

Pending.

## Open-source editors and engines

Pending.

## Open AI video pipelines and agent tooling

Pending.

## Rust ecosystem assessment

Pending. Early data: Dioxus is on the 0.7.x line (0.7.8 seen on docs.rs); Dioxus Native (Blitz, WGPU-based HTML/CSS renderer) shipped with 0.7 and has optional AccessKit support.

## Licensing pitfalls

Pending. Early data on Remotion: free for individuals and companies of up to 3 people; larger companies need a Company License (per-seat "Creators" tier at about 25 USD per seat per month, or usage-based "Automators" at about 0.01 USD per render with a 100 USD monthly minimum; Enterprise from about 500 USD per month). Figures are from search summaries of the official pricing pages and still need a direct read.

## Adopt / Interoperate / Borrow / Avoid

Pending.

## Corrections to planned internals

Pending.

## Unverified or uncertain

- FilmCraft and SoundCraft internals not yet read directly.
- `artcraft-services` licence status is from one reviewer, not checked first-hand.

## Sources

1. https://github.com/storytold/artcraft - repository page: description, licence, stars, providers
2. https://raw.githubusercontent.com/storytold/artcraft/main/README.md - README: features, model catalogue, licence
3. https://andrew.ooo/posts/artcraft-review-open-source-ai-ide-for-artists/ - independent review: stack, relicence history, open vs closed, app family
4. https://letsdatascience.com/news/artcraft-updates-photocraft-its-open-source-rust-image-edito-d80bf804 - PhotoCraft v0.8.2 news item
5. https://github.com/storytold - organisation page: repository list with licences and stars

Total distinct sources read so far: 5

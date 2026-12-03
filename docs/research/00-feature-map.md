# Competitive Feature Map

- **Date:** 2026-11-12
- **Purpose:** decide what the studio must match, what it does in its own way, what waits, and what it hands off to other tools.

## Owner direction update (2026-11-12)

The original map was written under the then-approved “product to sell” direction. The owner has since clarified that this may be an open-source project with no current paid/subscription or required-spend model. Read “before selling” and “first sellable release” below as historical priority labels, not current launch gates. Reframe Tier 1 as **before a useful public release** and measure competitors by workflow capability, reliability, rights and total user burden, not by an assumed subscription/business model. Current exact corrections to the commercial decisions and FFmpeg rationale are in [the open-source/no-current-cost audit](codex-independent-review-2026-11-12/13-open-source-cost-and-ffmpeg-decision-audit.md).

## How much research is behind this

Research was stopped early at the owner's request. Be clear about what that means:

| Track | File | Pages read in full | State |
|---|---|---|---|
| Creation suites (Canva, CapCut, Descript, VEED…) | `01-creation-suites.md` | 1 | Pricing notes only |
| Shorts and repurposing (OpusClip…) | `02-shorts-and-repurposing.md` | 0 | Policy notes from search summaries |
| Professional editors (Premiere, Resolve, Final Cut) | `03-professional-editors.md` | 3 | Version timeline only |
| Open source and Rust (ArtCraft…) | `04-open-source-and-rust.md` | 5 | ArtCraft section solid; rest pending |
| Agent-driven pipelines | `05-agent-driven-pipelines.md` | 1 | The linked YouTube video only |
| AI model landscape | `06-ai-model-landscape.md` | 16 | Gemini verified against official docs; prices for other providers noted |

About 26 pages read in full, not the 500–2,000 originally asked for. In the tables below, the **Basis** column says where each line comes from:

- **R** — from the research files above, with sources and dates.
- **K** — from my general knowledge of these products. Likely right in outline, possibly out of date in detail, and not checked this week.

Feature decisions that rest only on **K** are safe where they describe long-standing features (a timeline has trim tools). They are less safe for prices, limits and anything launched in the last year. The research can be resumed track by track at any time; each file records where it stopped.

## What the research changed

These findings alter the design and are sourced.

1. **All seven Gemini model names in the prototype are real and current**, with published prices. The prototype's choice of models was sound. One should move: `lyria-3-pro-preview` is a previous generation; its replacement is `lyria-3.5` at the same price. (R, 06)
2. **Providers remove models fast.** In the last four months Veo and Imagen were both withdrawn from the Gemini API, and OpenAI's video API is reported shut down. Three Gemini speech previews shut down this month. This confirms that model names must be data, checked at start-up, never code. It also means one provider is a risk: a second route should arrive earlier than planned. (R, 06)
3. **Cost of a video is now known.** At current Gemini prices a 60-second short made from generated stills costs roughly **$0.40–$0.60**: ten images at about $0.034, a minute of voice at under $0.02, a music clip at $0.04, plus small text and transcription costs. The same short made entirely from generated video at 720p costs about **$4.20** more (60 s × $0.07). The $20 development budget therefore covers about 35 stills-based shorts or 4 fully generated ones. (R, 06)
4. **Gemini video generation is capped** at 15 seconds per clip, 16:9 or 9:16 only, with up to six reference images, first-and-last-frame control, and no seed. Speech has 30+ voices and many Indian languages but no word timings; transcription gives word timings but is limited to 30 minutes per file with them. Captions must therefore be timed by transcribing the generated voice, and long imports must be transcribed in pieces. (R, 06)
5. **ArtCraft is real and its idea matters.** It is a Rust and TypeScript desktop app where a composed 2D or 3D scene, not a long text prompt, is what steers the model. FilmCraft (a Rust video editor) and SoundCraft are separate, very young apps from the same organisation under permissive licences. The prototype's 3D soundstage was a sketch of this idea, so it is a real technique, not decoration. (R, 04)
6. **DaVinci Resolve now ships its own agent server** (version 21.1, Studio). Hand-off to a professional editor can go beyond exporting a file. (R, 03)
7. **Dioxus is at 0.7 and now has a renderer that does not use a web view**, with optional screen-reader support. That is a possible later route to "no web view at all". (R, 04)
8. **Platform rules are tightening.** YouTube's monetisation rule against repetitive content was renamed "inauthentic content" in July 2025 and enforcement against mass-produced channels is reported through 2026. Realistic AI content must be disclosed on YouTube, TikTok and Instagram. Shorts may run up to 3 minutes. (R, 02, from search summaries)
9. **Some subscription products meter AI or collaboration features.** The original notes reported VEED credit/cap behavior and third-party reports about CapCut/Canva free limits, with prices/limits at low confidence and incomplete primary-source verification. This is competitor context only, not evidence of a validated market gap or a promise that the project will never accept optional funding. The product goal is a capable no-required-spend local workflow; cloud providers may still charge their users. (R, 01; low confidence; refresh before making comparative claims)
10. **The linked YouTube video is not a Claude workflow and is mostly out of scope.** It rebuilds a paid "AI side-hustle" bundle as six bots. Four of the six are lead scraping, cold email and partner pitching. What transfers is listed in the last section. (R, 05)

## The studio's own style

Every borrowed feature is reshaped by these rules. They are what "in our style" means.

1. **The video has a written brief.** A spec file anyone or any agent can read and edit, not state hidden in an app.
2. **Money is quoted and approved before it is spent,** and logged after.
3. **Nothing on screen is invented.** No scores without a stated basis. Reasons, not ratings.
4. **Your files stay yours.** Local projects, no watermark or expiry. The core workflow needs no key; optional user-configured providers may charge and have separate terms.
5. **Everything a mouse can do, a keyboard and an agent can do.**
6. **Recipes, not just templates.** A recipe carries the whole method: research rules, pacing, look, sound, checks.
7. **It hands off cleanly.** Anything it does not do, it exports in a form the tool that does can open.

## Feature map

**Tier 1** — must exist before the product is sold.
**Tier 2** — where the studio is distinctive; built in its own way.
**Tier 3** — after the first sale.
**Hand-off** — not built; reached through export.

### A. Starting a video

| Feature | Seen in | Basis | Tier | Our way |
|---|---|---|---|---|
| Template library | Canva, CapCut, all | K | 1 | Recipes: each bundles format, pacing, look, caption style, sound and checks |
| Brand kit (logo, colours, fonts, intro/outro, caption style) | Canva, Descript, OpusClip | K | 1 | A brand file inside the project folder; applies to every video in a series |
| Topic or script to video | InVideo, Pictory, faceless generators | K | 1 | Already the core path; adds sources and approval |
| Article, PDF or link to video | Pictory, Canva | K | 2 | Source documents become cited research in the spec |
| Guided intake to pick a recipe | The linked video's "five questions" | R | 2 | First-run asks a few plain questions and proposes a recipe |
| Bulk creation from a list | Canva Bulk Create | K | 2 | A series with a topic queue; each item is its own project |
| Stock footage, images, music | Canva, CapCut, Clipchamp | K | 1 | Free stock services through the user's own key; licence recorded per asset |
| Long video to short clips | OpusClip, Vizard, Descript | K | 2 | See section F |

### B. Research and script

| Feature | Seen in | Basis | Tier | Our way |
|---|---|---|---|---|
| AI script writing | All AI video tools | K | 1 | Structured scenes written into the spec |
| Web-grounded facts with sources | Prototype; rare elsewhere | R | 2 | Every claim carries its source; unsourced claims are flagged |
| Second-pass fact check against sources | The linked video | R | 2 | A verification job re-reads each source before approval |
| Hooks, titles, descriptions, tags | OpusClip, vidIQ-style tools | K | 1 | Generated as drafts beside the script; never auto-published |
| Thumbnail generation | Canva, the linked video | K, R | 1 | A thumbnail job using the project's look and a frame from the video |
| Reading-rate and pacing checks | Prototype | R | 2 | Kept; shown as warnings with reasons |

### C. Generating media

| Feature | Seen in | Basis | Tier | Our way |
|---|---|---|---|---|
| Image generation and editing | Canva, CapCut, ArtCraft | K, R | 1 | Per-scene, with the project's look applied |
| Image to video, text to video | CapCut, ArtCraft, Runway | K, R | 1 | Clips up to the provider's limit, placed on the timeline as real video |
| First/last frame and reference images | Gemini video, Kling, others | R | 2 | Modelled in the provider interface so any model that supports them can use them |
| Consistent characters and places across scenes | ArtCraft, Gemini (references) | R | 2 | A project "cast and locations" sheet whose images are passed as references |
| Scene staging as the control for the model | ArtCraft | R | 3 | The prototype's 3D stage returns as a staging tool once the core is solid |
| Text to speech, many voices and languages | All | K, R | 1 | Voice per project; Indian languages available through Gemini |
| Voice cloning | ElevenLabs, Descript, Gemini | K, R | 3 | Only with recorded consent from the voice's owner |
| Music generation | Canva, CapCut, Suno, Lyria | K, R | 1 | Short cues by default; rights recorded per track |
| Sound effects | CapCut, ElevenLabs | K, R | 2 | Generated or from a bundled free set; placed on markers |
| Talking avatars and lip-sync | HeyGen, Synthesia, Captions | K | 3 | Through a provider; not a first-release need for faceless video |
| Dubbing and translation | VEED, ElevenLabs, CapCut | K, R | 3 | Captions translated first; dubbed audio later |
| Upscaling, background removal | Canva, CapCut | K | 2 | As jobs on an asset, through a provider |
| Automatic supporting footage | OpusClip, Submagic, InVideo | K | 2 | Suggested per scene from stock or generation; the user accepts each |

### D. Editing

| Feature | Seen in | Basis | Tier | Our way |
|---|---|---|---|---|
| Multi-track timeline, snapping, markers | All editors | K | 1 | Scenes stay linked; free tracks beside them |
| Trim tools: ripple, roll, slip, slide; J and L cuts | Premiere, Resolve, Final Cut | K | 1 | Same names and keys editors already know |
| Standard transport keys (J K L, I O, space) | All professional editors | K | 1 | Kept from the prototype and extended |
| Transitions | All | K | 1 | A small, good set as data; more added without a release |
| Speed change; speed ramps | CapCut, Premiere | K | 1 / 3 | Constant speed first; ramps later |
| Keyframes for position, scale, opacity, volume | All | K | 1 | Simple keyframes first; curve editor later |
| Titles, text, overlays, picture-in-picture | All | K | 1 | Styles from the brand kit |
| Looks, basic colour (exposure, contrast, saturation, white balance), scopes | All | K | 1 | Prototype's looks and waveform kept; real measurements |
| Green screen | CapCut, Premiere | K | 3 | |
| Masks, tracking, stabilisation | Resolve, Premiere, CapCut | K, R | 3 | |
| Motion graphics (lower thirds, charts, callouts, progress bars) | After Effects, Remotion, CapCut | K | 2 | Motion templates as data, driven by the spec's numbers; rendered by the studio's own compositor |
| Edit by editing the transcript | Descript, Premiere | K | 2 | Delete words to cut picture and sound together; works on imported and generated voice |
| Remove filler words and silences | Descript, CapCut | K | 1 | One action, shown as a list of proposed cuts to accept |
| Automatic reframing to other shapes | Premiere, CapCut, OpusClip | K | 1 | A focus point per scene; subject tracking for imported footage later |
| Scene cut detection on imported video | Premiere, Resolve, Final Cut | K, R | 2 | Splits a long import into shots |
| Multicam, nested sequences, colour management, HDR, plug-ins | Premiere, Resolve | K | Hand-off | Export OTIO, FCPXML, EDL; later, send to Resolve through its agent server |

### E. Captions and sound

| Feature | Seen in | Basis | Tier | Our way |
|---|---|---|---|---|
| Automatic captions with word timing | All | K, R | 1 | Timed by transcribing the final voice track |
| Animated caption styles, keyword highlight | CapCut, Submagic, Captions | K | 1 | Styles as data; contrast measured against the picture |
| Caption translation | VEED, Premiere | K, R | 2 | Extra caption tracks and files per language |
| Subtitle import and export | All editors | K | 1 | SRT and VTT both ways |
| Voice clean-up (noise, room echo) | Adobe Enhance Speech, Descript | K | 2 | Local noise reduction first; provider-based isolation as an option |
| Music ducking under voice | All | K | 1 | Automatic, adjustable |
| Loudness to platform targets | Resolve, Premiere | K | 1 | Measured and reported, not just set |
| Beat detection and cutting to the beat | CapCut, Final Cut | K, R | 3 | |
| Equaliser, compressor, mixer | Premiere, Resolve | K | 3 | A simple voice preset first |

### F. Repurposing long video into shorts

A second way into the studio, beside "topic to video".

| Feature | Seen in | Basis | Tier | Our way |
|---|---|---|---|---|
| Import a long video and transcribe it | OpusClip, Vizard, Descript | K | 2 | Transcribed in pieces to stay within provider limits |
| Find the strongest moments | OpusClip, Vizard, Klap | K | 2 | Each proposed clip comes with the reason it was picked, quoted from the transcript |
| "Virality score" | OpusClip and others | K | Skip | No invented numbers; reasons instead |
| Reframe to vertical following the speaker | OpusClip, CapCut | K | 2 | Face and subject detection on the Mac itself |
| Captions, hook text, title per clip | OpusClip, Submagic | K | 2 | Same caption engine as everything else |
| Batch export of all accepted clips | OpusClip | K | 2 | One job per clip in the jobs panel |

### G. Publishing

| Feature | Seen in | Basis | Tier | Our way |
|---|---|---|---|---|
| Upload to YouTube | All | K | 1 | With captions, chapters, thumbnail and the AI disclosure flag |
| Upload to Instagram, TikTok, X | OpusClip, Canva, CapCut | K | 3 | After checking each platform's account and access rules |
| Scheduling and a content calendar | Canva, OpusClip | K | 2 | A calendar over the series queue; publishing still needs approval |
| Pre-publish checks | Prototype (partly) | R | 2 | Length limits, safe zones, captions present, disclosure set, originality prompts drawn from platform rules |
| Content credentials | Adobe tools, TikTok reads them | R | 2 | A real manifest, honestly labelled as self-signed until a certificate is supplied |
| Analytics | OpusClip, Canva | K | 3 | Read-only, from the platform |
| Deliverable pack | The linked video | R | 1 | One folder: video, captions, thumbnail, description, sources, cost summary |

### H. Automation and agents

| Feature | Seen in | Basis | Tier | Our way |
|---|---|---|---|---|
| Command-line rendering | Remotion, open-source generators | K | 1 | The first working version of the studio |
| Agent server so coding agents can drive it | Resolve 21.1, Descript, others | R, K | 2 | Reading and editing open; spending and publishing need approval in the app |
| A skills pack for coding agents | Remotion and HyperFrames skills | K | 2 | Ships with the app: how to write a spec, pick a recipe, review a cut |
| Scheduled production | Prototype | R | 2 | Runs to the approval gate, never past it |
| Workflows defined as files | Prototype's recipes | R | 2 | Recipes and series are plain files that can be shared |

### I. Working with others

| Feature | Seen in | Basis | Tier | Our way |
|---|---|---|---|---|
| Real-time collaboration, shared workspaces | Canva, Descript, Frame.io | K | Skip for now | Needs a hosted service |
| Review and comment | Frame.io, Canva | K | 3 | A reviewer opens a shared project folder or a review export |
| Project hand-off to an editor | All professional editors | K | 1 | OTIO, FCPXML, EDL with media relinked by file hash |

## What this does to the plan

1. **Two front doors.** "Topic to video" stays first. "Long video to shorts" becomes a second entry built on the same engine.
2. **A brand kit and a real recipe library** move into the first useful public release (the former “first sellable release”).
3. **Editing by transcript and animated captions** move up; they are what buyers of CapCut and Descript expect.
4. **A second AI route** (an aggregator that reaches many models through one integration) moves from "breadth" to right after the desktop app, because single-provider risk is now proven.
5. **The agent skills pack returns to scope**, as part of automation.
6. **The 3D stage returns to the later list** as a staging tool, not parked as decoration.
7. **Pre-publish policy checks** become a named feature.
8. **Professional parity is reached by hand-off**, not by rebuilding Premiere. The studio's editor aims to be credible to a creator and comfortable for an editor, and exports cleanly beyond that.

## From the linked YouTube video

**Taken:** quote the cost, wait for approval, generate, log the cost (already core); a second fact-check pass against sources; a director that chooses among a few recipes; a short guided intake; thumbnail in the same job; a deliverable pack; a "stills to walkthrough" recipe as a later recipe idea.

**Not taken:** lead scraping and scoring, cold email and inbox warm-up, partner pitching and revenue-split contracts, e-book generation, coaching bots. These are sales automation, not video making, and several carry legal and platform risk.

**Caution noted:** the video's "recreate winning concepts" approach to faceless shorts is the pattern platform rules against inauthentic content are aimed at. The studio's recipes require an original thesis and sources for that reason.

## Open research, if resumed

- User complaints and praise for each competitor (none gathered).
- OpusClip-class tools in detail (nothing read in full).
- Editor feature inventory and conventions from official documentation.
- Rust crate assessment and licensing pitfalls (FFmpeg build flags, codec patents).
- Claude-driven video pipelines beyond the one linked video.
- Speech, music, avatar and local-model comparisons beyond the notes already taken.

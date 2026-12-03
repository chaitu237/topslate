# Feature and execution map for review

2026-11-12. Proposed, not a product promise or an approval to change the code. Based on the owner's full stated ambitions, existing design and the evidence in `01-handoff.md` and `02-source-register.md`. The current 46-source register includes leads and short inspections, so prioritisation is provisional, not a complete market study.

## Starting user journeys

1. **Offline edit:** import owned video/audio/images → organise and non-destructively edit → correct captions → inspect and listen → export and reopen a working project. No key, cloud, telemetry or spend is required.
2. **Topic-to-video:** brief, claims with sources → human review of story → select owned, local-model or explicitly approved cloud assets → edit and review → export. Mark unsupported source claims and stale media.
3. **Long-to-short:** import long source → transcript, scene/audio/visual analysis → suggest moments with traceable reasons → user trims and reframes → batch export with review. Do not assert virality without demonstrated calibration.
4. **Developer/agent:** inspect a project and supported capabilities → propose typed, revision-bound operations → preview a diff and proxy render → authorise side effects at their boundaries → emit verifiable outputs/receipts. Agent can never silently bypass the same constraints as the UI.
5. **Image/audio standalone:** import or create under chosen backend → layer/adjust/evaluate → export. Plan Craft-family interoperability after the video editing foundation; do not imply the early MVP is already a full Photoshop/DAW replacement.

## Provisional capability matrix

| Capability | First useful path | Expansion | Evidence/validation needed |
|---|---|---|---|
| Projects | Local project, autosave, recovery, backup, assets and rights | Portable packaging, collections, collaboration later | crash injection, missing paths, migrations, stale spec conflict, recoverable restore |
| Timeline | Imported video/audio/stills, multitrack, trim/split, move, undo/redo, frame/sample time | transitions, keyframes, nested sequences, multicam, motion tracking | compare current engine, FilmCraft and handoff; realistic fixture and user trials |
| Preview/export | 16:9/9:16, bounded cache, picture+sound, MP4, SRT/VTT | proxies, more codecs, HDR, colour management, audio-description tracks | independently decode, sync tests, loudness and peak limits, player and visual/listening review |
| Captions | Import, edit, export; optional local transcription | speaker labels, translations, multilingual templates | language accuracy, Marathi shaping, noisy recordings, sync and accessibility tests |
| Sound | Multitrack gain, fades, ducking, loudness | cleanup, EQ/compression, MIDI, effects and SoundCraft handoff | listen and measure on real material, 16 GB peak memory |
| AI | Capability interfaces and local/no-cloud baseline | optional cloud providers and local generation | model licence, security, resource test, exact capability/quality, explicit spend consent |
| Images/design | user images, overlays, simple brand assets | layers, masks, image edit/generation, PhotoCraft/DesignCraft | formats, undo, alpha/colour, per-asset and model rights |
| Motion | titles, still transforms, simple keyframes | templates, EffectCraft, optional externally rendered motion | deterministic timing, frame-level QA, licensing and all-Rust shipping boundary |
| Research | manual notes and sources, truthful provenance | search and source-grounded draft, independent verification | source access, citation correctness, injection and date/jurisdiction tests |
| Automation | repeatable local operation with inspectable state | schedules, recipes, MCP, agent-authored workflows | shared privilege boundaries, user consent, replay/crash safety and permissions |
| Publishing | export deliverable pack, human review | platform upload/schedule only with approval | actual channel identity, rights, API limits, private state, resumable and verified status |
| Openness | clear contributor documentation and licence review | public releases and governance when owner chooses | complete copyright/secret/dependency/asset audit; no automatic publication |

## Re-sequence before continuing Phase 1

**A. Preserve and establish a baseline.** Record exact HEAD and uncommitted files; do not reset or discard. Reproduce current test/format failures and use a separate branch/worktree only if needed without altering the existing work. Capture command output and tooling version.

**B. Protect work and spending.** Reproduce and fix external spec overwrite, stale voice/captions, unsafe budget concurrency, uncertain paid outcomes, provider-specific cache key, loudness/peak checks and migration backup handling. Offline remains functional with no API key. Test cancel/failure and durability across process restart.

**C. Make the architecture choice evidence-driven.** Pin candidate FilmCraft and SoundCraft revisions, audit their licences and current API/security, and execute the three-way fixture in `01-handoff.md` on the M4/16 GB machine. Decisions: embed supported Rust libraries, invoke a constrained child process, offer external handoff, or continue local implementation. Document integration complexity, semantics, memory, user experience, maintenance and unsupported features. Do not assert folder isolation if only a wrapper validates some paths.

**D. Deliver a small genuine offline journey.** It must use imported motion video and real audio, permit a user edit and correction, produce valid playable MP4+captions, reopen the project and survive interruption. Include a usable minimal accessible UI when feasible; the CLI is a dev surface, not proof of creator usability. Use owned/licensed fixtures. Document what runs offline and what requires a download.

**E. Add trustworthy optional intelligence.** Benchmark one local speech recogniser on representative English/Marathi with corrected references, timing errors, runtime and memory; separately benchmark optional voice/image choices and inspect each weight licence. Keep paid calls disabled unless deliberately configured and explicitly approved. Provider/model availability or benchmarks cannot be inferred from generic marketing pages.

**F. Expand into repurposing, motion, creative suite and publishing.** Add features iteratively against user workflows and competitor evidence; make interchange limitations visible. Platform publishing must wait for actual OAuth, privacy and account controls and an approved package.

## Review checklist for Fable

- Independently attempt to disprove every P0/P1 issue and cite file, line, test setup and outcome. Do not call an inference a reproduced defect.
- State which old decisions are retained, changed, pending owner decision or superseded by new constraints. In particular revisit proprietary Cargo licence, mandatory paid key, trial/licence server, sellability gates and parking local models until after first sale. Keep open source and commercial sale conceptually separate.
- Review whether `studio-brand` really supports later naming without hard-coded tests, migration of bundle/keychain identifiers, existing project extension and update continuity.
- Treat the Dioxus preview measurement as a useful transport spike, not proof of real-world performance, screen-reader access or strict no-JS implementation. Benchmark the real compositor and chosen interface.
- Confirm whether cost reporting records actual provider billable usage or modelled cost. Distinguish an estimate, provider-reported usage, unknown charge, and independently reconciled invoice.
- Check asset/voice licences and sources, no implicit upload or telemetry, OAuth scope, prompt injection, path confinement and cancellation.
- Be explicit about what's done vs planned vs stubbed, stale docs, unknowns, and the next blocking test. Do not use a decision log or passing unit test as proof the feature exists end-to-end.

# Source register and research coverage

Research date: 2026-11-12. This is a targeted checkpoint, not a 500–2,000 source systematic review. The original reports `00`–`06` remain intact. The following are sources opened, searched or inspected in this review; descriptions indicate inspection level. A project README or product page is first-party evidence of what its author claims, not proof of performance. Search snippets and earlier research are not represented as full video views or hands-on tests.

## First-party product and implementation sources

1. [CapCut Desktop](https://www.capcut.com/tools/desktop-ai-power) — product feature page; feature descriptions inspected.
2. [CapCut transcript editing](https://www.capcut.com/resource/edit-video-with-text) — workflow and transcript-to-timeline descriptions inspected.
3. [Canva AI video editor](https://www.canva.com/video-editor/ai/) — product feature descriptions inspected.
4. [OpusClip ClipAnything](https://www.opus.pro/clipanything) — product feature descriptions inspected; accuracy not independently tested.
5. [OpusClip announcement](https://www.opus.pro/blog/opusclip-celebrates-30m-in-funding-and-the-launch-of-clipanything) — vendor description of feature and score; predictive validity not established.
6. [Premiere color management](https://helpx.adobe.com/premiere/desktop/correct-color/set-up-color-management/how-color-management-works.html) — product documentation searched and relevant section inspected.
7. [Premiere text editing](https://helpx.adobe.com/in/premiere/desktop/edit-projects/edit-video-using-text-based-editing/overview-of-text-based-editing.html) — documentation searched.
8. [Final Cut multicam and proxies](https://support.apple.com/en-by/guide/final-cut-pro/verb1160b2d/12.4/mac/26.6) — documentation searched.
9. [DaVinci Resolve overview](https://www.blackmagicdesign.com/products/davinciresolve) — vendor capability descriptions searched; feature claims not benchmarked.
10. [FilmCraft repository](https://github.com/storytold/filmcraft) — README, technology and maturity statements inspected; licence files noted.
11. [FilmCraft architecture](https://github.com/storytold/filmcraft/blob/main/docs/architecture.md) — exact time-base section inspected.
12. [FilmCraft agent API](https://github.com/storytold/filmcraft/blob/main/docs/agents.md) — CLI/MCP documentation and absence of filesystem root options inspected.
13. [SoundCraft repository](https://github.com/storytold/soundcraft) — README and licence files inspected.
14. [SoundCraft architecture](https://github.com/storytold/soundcraft/blob/main/docs/architecture.md) — offline/realtime design, whole-source memory and agent control inspected.
15. [ArtCraft client](https://github.com/storytold/artcraft) — repository and catalogue searched; not an integration test.
16. [ArtCraft services licence](https://github.com/storytold/artcraft-services/blob/main/LICENSE.md) — separate service-specific terms inspected, no legal opinion.
17. [VEED OpenEdit](https://github.com/veedstudio/open-edit) — README and Apache licence declaration inspected.
18. [VEED OpenEdit setup](https://github.com/veedstudio/open-edit/blob/main/SETUP.md) — optional local transcription and consent workflow inspected.
19. [HyperFrames](https://github.com/heygen-com/hyperframes) — README, architecture and declared Apache-2.0 licence inspected; dependencies independently unaudited.
20. [QCut](https://github.com/Quriosity-agent/qcut) — README, MIT declaration and Electron stack inspected.
21. [AutoVio](https://github.com/Auto-Vio/autovio) — README and PolyForm Noncommercial licence inspected; despite repository wording, not OSI-open-source under the OSI definition.
22. [Remotion terms](https://www.remotion.dev/docs/terms) — automator licence language inspected; verify applicability to actual use and contract before selection.
23. [whisper.cpp](https://github.com/ggml-org/whisper.cpp) — upstream README and Apple Silicon support inspected; no local benchmark.
24. [whisper.cpp licence](https://github.com/ggml-org/whisper.cpp/blob/master/LICENSE) — MIT licence text inspected; separate model weight terms still require verification.
25. [Piper changes](https://github.com/OHF-Voice/piper1-gpl/blob/main/CHANGELOG.md) — change to GPLv3 noted.
26. [Piper commercial voice guidance](https://github.com/OHF-Voice/piper1-gpl/blob/main/docs/COMMERCIAL_USE.md) — per-model rights and training-chain caveats inspected.
27. [Apple MLX Stable Diffusion example](https://github.com/ml-explore/mlx-examples/blob/main/stable_diffusion/README.md) — example platform and model descriptions inspected, no benchmark or licence clearance.
28. [Gemini API pricing](https://ai.google.dev/gemini-api/docs/pricing?sid=4323e669-367d-4e2f-b0be-2b51d68ae70f) — Nano Banana 2.1 listing and 1K price spot-checked only; not an estimate for a complete video.

## Standards, legal and platform documentation

29. [Open Source Initiative FAQ](https://opensource.org/faq) — commercial-use compatibility and open-source definition inspected.
30. [OSI Open Source Definition](https://opensource.org/osd) — no field-of-use restriction principle inspected.
31. [Creative Commons BY-NC](https://creativecommons.org/licenses/by-nc/4.0/) — noncommercial limitation inspected; not a recommended software licence.
32. [FFmpeg legal guidance](https://www.ffmpeg.org/legal.html) — distribution compliance needs a build-specific audit; no legal clearance given.
33. [SQLite online backup API](https://www.sqlite.org/backup.html) — backup method documented; no concurrency reproduction run in this review.
34. [WCAG 2.2](https://www.w3.org/TR/wcag/) — accessibility framework; conformance not assessed against an actual app.
35. [OWASP prompt injection prevention](https://cheatsheetseries.owasp.org/cheatsheets/LLM_Prompt_Injection_Prevention_Cheat_Sheet.html) — tool authorization and untrusted input principles inspected.
36. [MCP security guidance](https://modelcontextprotocol.io/docs/2025-11-25/tutorials/security/security_best_practices) — relevant attack categories inspected; version recheck required.
37. [YouTube videos.insert](https://developers.google.com/youtube/data/reference/rest/v3/videos/insert) — privacy default and disclosure fields inspected; current page conflicts with older revision-history language for unverified projects.
38. [YouTube API revision history](https://developers.google.com/youtube/v3/revision_history?authuser=7) — historical private restriction and captions timing note; cannot resolve project-specific current policy.
39. [YouTube required minimum functionality](https://developers.google.com/youtube/terms/required-minimum-functionality) — user privacy choice and upload fields inspected.
40. [YouTube monetisation policies](https://support.google.com/youtube/answer/1311392?hl=en-gb) — originality and reused content examined; no monetisation guarantee.
41. [YouTube altered-content disclosure](https://support.google.com/youtube/answer/14328491?co=GENIE.Platform%3DDesktop&hl=en-11) — disclosure context inspected, not a universal all-AI rule.
42. [C2PA identity guidance](https://spec.c2pa.org/specifications/specifications/2.4/identity/identity.html) — signature/certificate guidance inspected; no manifest generated or validated.

## Practitioner and YouTube leads

43. [Agent-first editor discussion](https://www.reddit.com/r/ClaudeCode/comments/1x62jni/i_gave_claude_code_a_video_editor_it_can_actually/) — self-promotional practitioner anecdote; inspected for review-loop concerns, not a representative survey.
44. [Claude Code and Remotion tutorial](https://www.youtube.com/watch?v=kXmY6yQa5q4) — discovered through search-result metadata only; video and transcript not viewed.
45. [Remotion motion-graphics tutorial](https://www.youtube.com/watch?v=f393grXJn9E) — discovered through search-result metadata only; video and transcript not viewed.
46. [User-specified YouTube video](https://www.youtube.com/watch?v=jy1Tvd76f70) — The original agent log contains a full timestamped transcript (23m58s); this reviewer recovered it and spot-checked relevant passages. The actual video was not viewed and the transcript was not independently checked against audio.

## Local evidence and session review

- Original session: `/Users/chaitanyadawkhar/.claude/projects/-Users-chaitanyadawkhar-Downloads-autocut-ai-studio-nov-11-2026-8-51-41-pm/d98436f4-f456-4fb0-93b0-6e1fb5acb8d5.jsonl`. Indexed user messages, tool calls, assistant updates and relevant execution evidence. The entire 16 MB of tool logs was not independently verified line by line.
- Existing design, two plans, feature map, research files, decision log, phase-0 report, Phase-1 ledger, relevant Rust modules and tests inspected in the user's project folder. The entire codebase was not audited line by line.
- Existing `/Users/chaitanyadawkhar/artcraft test/sources/evidence-manifest.json` contains older, commit-pinned first-party Craft evidence from a 2026-10-15 prior investigation. It is an index for further research, not 13 current integrations tested here.
- Fresh full `cargo test --workspace --all-features --locked` failed to compile unfinished `studio-pipeline`; excluding that crate, tests passed. `cargo fmt --all --check` failed on unfinished changes. No live provider, publishing, paid transaction, VoiceOver or full creative-quality benchmark was run. Build artifacts were placed in `/tmp`, and downloaded Cargo dependencies in the normal local cache; no project code changed.

## Coverage still needed

This register lists 46 distinct sources/evidence leads, not 46 full-depth studies. The separately recovered `04-recovered-research-queue.md` contains 186 per-agent distinct historical fetch-attempt entries; they are discovery leads, not successful reads or additional verified sources. It does not reach the original 500–2,000-source target. To complete the larger request, separately log source ID, URL, access date, primary/secondary, searched/opened/transcript-watched/tested status, topic, evidence, contradictions, licence/date and decision impact. Screen duplicate affiliate content and measure incremental value. Prioritise:

1. YouTube and creator communities: obtain and review full transcripts and examples for each requested Claude video workflow topic, record the actual edit/render pipeline and independent failure cases. TubeAlfred returned `insufficient_credits`; no paid top-up was made. Web search supplies leads only.
2. Full Craft family: update pinned revisions; compare FilmCraft, SoundCraft, EffectCraft, PhotoCraft, DesignCraft and others by API, license, roots, format interchange, build cost and operating maturity; test candidate adapters with a disposable fixture.
3. Independent reviews and user issues for Canva, CapCut, OpusClip, Descript, Premiere, Resolve and open tools; compare use cases, regions and accessibility, not anecdotal feature lists.
4. Local and free-tier provider/model benchmarks on owner-approved fixtures, per-model licenses, resource budgets and multilingual speech/caption quality; no assumed zero-cost cloud capacity.
5. Legal and release review: OSS dependency tree, actual release licence and third-party assets; publication only on owner instruction. Resolve official platform documentation conflicts and check changing provider terms at implementation time.
6. Full implementation audit and fault-injection tests, including data loss, billing races, export validation, migrations, media parsing and agent boundaries.

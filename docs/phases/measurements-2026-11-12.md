# Measurements: edit loop, cost certainty, languages

Date: 2026-11-12. Real Gemini calls with the Keychain key, our release build, Mac mini. All numbers are single runs, not averages; provider speed varies. Project: `samples/batteries-80s.video.spec.md` (12 scenes, 72.8 s, landscape only).

## H1. The edit loop

| Run | Wall time | Spent | Jobs made / reused |
|---|---|---|---|
| Whole video from the spec | 3 min 37 s | $0.7808 | 37 / 0 |
| Nothing changed | 8.9 s | $0.0000 | 0 / 37 |
| Reword one narration line | 33.2 s | $0.0584 | 3 / 34 |
| Change one scene's camera move | 35.8 s | $0.0504 | 1 / 36 |
| Change one scene's picture style | 33.1 s | $0.0504 | 1 / 36 |

An edit takes about a sixth of the time and about a fourteenth of the cost of a full build. The test's bar (at most 5 minutes and $0.15 per edit) is met by a wide margin. **Not yet tested:** the same edits in OpenMontage or a cloud tool, so the "3× better than the best rival" half of the bar is open. Most of an edit's time is the provider (about 20 s for a picture) plus a full re-render of 9 to 10 s; the render is not incremental.

**Finding:** changing only a camera move remade the picture (5 cents, 36 s). The picture prompt contains the camera description. Whether a move should change the picture is a design choice; today it does.

## H2. Cost certainty

Estimate shown before the run vs money spent:

| Run | Estimate | Spent |
|---|---|---|
| Whole video | $0.7808 | $0.7808 |
| 3 scenes, 1K pictures | $0.2048 | $0.2048 |
| 3 scenes, no music, estimated captions | $0.1602 | $0.1602 |
| 3 scenes, Hindi | $0.2552 | $0.2552 |
| 3 scenes, Marathi | $0.2552 | $0.2552 |
| Retry of a refused music job (see below) | $0.2312 | $0.2312 |

Six of six matched to the cent. **But three of three runs after a hand edit did not:** they showed an estimate of $0.0000 and then spent $0.05 to $0.06, because `estimate` did not read the edited spec file and `generate` did. Fixed (commit 6557ecd) and checked live: the same kind of edit now shows $0.0584 and a run without `--approve` stops.

- **First live content refusal.** Music for the 4K project came back "Request blocked due to copyright/recitation content". The tool reported it, charged nothing for the failed job, and said how to retry; the retry worked. The same music prompt had succeeded in four other projects, so a refusal is not predictable from the prompt.
- **My slip, worth noting:** I retried without `--image-size 4k`, so three pictures were remade at 2K. Image size is not remembered by the project; a retry with different flags changes the work, though the estimate showed it.
- Not tested: cap crossing under load against the real service, rate limits, a 429 with Retry-After.

## H6. Hindi and Marathi (machine listening only; **needs a human ear**)

Three 6-second scenes each, `--language hi` and `mr`, Gemini voice "Kore". The transcriber listened to the finished voice and returned:

- **Hindi:** all three scenes close to the script. One word differs ("तरल" heard as "स्तरों").
- **Marathi:** scene 1 matches. Scene 2's first words ("सॉलिड-स्टेट सेल्स") are missing and the transcript starts 2.0 s in. Scene 3 "गळण्यासाठी" (leak) was heard as "जळण्यासाठी" (burn).

Whether the voice said the right thing, and how it sounds, cannot be judged by this check. Files to listen to: `samples/real-run/language-test/hindi.mp4`, `marathi.mp4` (git-ignored).

**Finding:** the captions show the words the transcriber *heard*, not the script (`captions_for` stores the heard cues; `caption_entries` prints them). So a mishearing becomes wrong text on screen, and a dropped phrase is missing from the captions. For a product that promises researched, checked content this is a trust problem. Proposed fix, not done: show the script's words and use the heard words only for timing (align the two, fall back to estimated timing where they do not match).

## Not done yet

- Speed and memory against Remotion (needs Node packages and a browser download; not started, see the approval request).
- A second provider adapter.
- The same edits in rival tools.

## E1. Our renderer against FilmCraft, same machine

Machine: Apple M4, 10 cores, 16 GB. Same 12 pictures, 12 voices, music, durations and caption text, 1920×1080 at 24 fps, 1,756 frames (73.17 s), loudness target −14 LUFS. FilmCraft is the installed `filmcraft-cli` 0.20.1 from `~/artcraft test/runtime/bin`, driven over its MCP interface by a script (`import`, `timeline.place`, `captions.add`, then `export` with the "YouTube 1080p Full HD" preset). Single runs.

| | Wall time | Frames/s | Peak memory | File | Loudness / true peak |
|---|---|---|---|---|---|
| **Ours** (VideoToolbox, two-pass loudness) | 9.2 s | 192 | **500 MB** | 75.5 MB (8.1 Mbps) | −14.1 LUFS / −1.0 dBTP |
| FilmCraft, defaults (CPU render, own software H.264) | 29.2 s | 60 | 2,019 MB | 77.0 MB (8.1 Mbps) | −14.1 / −0.9 |
| FilmCraft, hardware encode | 17.3 s | 102 | 1,961 MB | 31.4 MB (3.1 Mbps) | −14.1 / −0.9 |
| FilmCraft, GPU render + software H.264 | 19.5 s | 97 | 1,170 MB | 77.0 MB | n/m |
| FilmCraft, GPU render + hardware encode | **9.2 s** | **192** | 1,204 MB | 31.5 MB (3.1 Mbps) | n/m |

- **Speed ties** only when FilmCraft uses both its GPU renderer and the hardware encoder. Its defaults are 2× to 3× slower.
- **Memory: ours is 2.4× lower** than its best case and 4× lower than its defaults.
- **Not equal work, in FilmCraft's favour:** my FilmCraft timeline has still pictures and one caption per scene. Ours renders camera moves and per-word karaoke highlights. In their favour on file size: their hardware path wrote 3.1 Mbps against our 8.1 Mbps; I could not compare picture quality because our minimal FFmpeg build has no SSIM or PSNR filter.
- **Pure-Rust software H.264 works:** FilmCraft's own encoder (no FFmpeg) produced a valid High-profile MP4 at 60 to 97 fps with the same bitrate as ours. That meets the speed and size bars of experiment E2; picture quality is unmeasured.
- Binary size: FilmCraft CLI 186 MB; ours 16.2 MB + 12.2 MB of FFmpeg tools.
- The teardown's Linux numbers (85 fps, 1,116 MB) were not reproducible as a comparison, but on this Mac the ordering holds: FilmCraft's memory is higher and its speed depends on switching on its GPU and hardware paths.

**Decision:** keep our renderer. It matches FilmCraft's best speed with less than half the memory and more work per frame. Study FilmCraft's GPU compositing if we ever need 4K. Treat `filmcraft-h264enc` + `-isobmff` as a viable portable software encoder for Windows and Linux.


## T2 and E3. Captions show the script; the voice is checked against it

**Change** (`studio-core/src/align.rs`, wired into `generate`): the heard words are lined up with the script's words by edit distance. Captions now show the **script's** words with the heard timings; whatever does not line up is reported. Hyphenated words and words written joined or split ("जळण्यासाठीही" / "जळण्यासाठी ही") are handled; Devanagari nukta, chandrabindu and joiners are folded. The idea comes from MoneyPrinterTurbo's `subtitle.correct` (MIT); this is a new implementation and no code was copied, so no notice file is needed.

**Replay on the real runs** (no new provider calls; jobs reused, $0):

| Project | Flagged | Verdict |
|---|---|---|
| Marathi, 3 scenes | scene 2: "सॉलिड", "स्टेट", "सेल्स" not heard; scene 3: "गळण्यासाठी" heard as "जळण्यासाठी" | **Both known errors found, nothing else** (after the joined-word fix; the first version also reported "जळण्यासाठीही" as a change plus an extra "ही", a false alarm) |
| Hindi, 3 scenes | "की" heard "के"; "गुज़ारती" heard "गुजरती"; "तरल" heard "स्तरों" | Real differences between script and what was heard; whether the voice or the transcriber is wrong needs a listener |
| English, 12 scenes | "factories" heard "factory" | One real difference |
| English, 3 scenes at 1K | none | Clean |

Experiment E3's bar was "2 of 2 known Marathi errors flagged, no false alarms on English": **met**.

**Rendered check:** the Marathi video's caption now reads "जळण्यासाठीही" as one word with the highlight running across it.

**Limits:** the check cannot tell whether the voice or the transcriber made a mistake; it says the two disagree. Small spelling variants not in the folding table will still show as differences. Reading-time by character cluster (T3) is not done.

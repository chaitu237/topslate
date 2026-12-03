# F10: how fast Hindi captions can be read (calibration)

**Status:** done 2026-11-15. Samples made by Claude Code / Opus 5.5; answered by the owner.
`data/captions.toml` now reads Devanagari at **15** visible characters a second (Latin stays 23.5).

## Method

- Text: the four narration sentences of `spec/examples/hindi-explainer.video.spec.md` (written by an
  agent, not a native speaker), 71 to 85 visible characters each (a "visible character" is what a
  reader sees as one: a consonant with its vowel signs counts once).
- Three videos, the same text, shown at three speeds: **15, 19 and 23.5** visible characters a second.
  Each sentence is on screen for its characters divided by the speed (for example 85 characters:
  5.7 s, 4.5 s, 3.6 s), plus the studio's usual 0.3 s pause after each scene.
- Made with the studio itself: silent recordings of exactly those lengths as the scenes' voices
  (`--voices`), stand-in pictures, no music, word timings estimated from the script. Captions are
  shown as the studio always shows them (at most 32 characters at a time, two lines, the word being
  read highlighted). The videos are silent on purpose, so the reader judges the reading alone; that
  is why their loudness check fails and their names say "failed-checks".
- Files (git-ignored): `samples/real-run/reading-speed/speed-15.mp4`, `speed-19.mp4`,
  `speed-23.5.mp4`, and each speed's project in its own folder.

## What the reader is asked

Watch each video once, without pausing, and say for each: could you read every caption comfortably
before it changed? (yes / only just / no). The slowest speed that is "yes" for a person reading
normally sets Devanagari's speed in `data/captions.toml`.

## Answers

- **The owner (reading Hindi), 2026-11-15:** answered "15", taken to mean 15 a second was
  comfortable and 19 and 23.5 were not. One reader, one sitting, one text; the owner's own reading,
  not yet a second native reader's.

## What changed because of it

- `devanagari = 15` in `data/captions.toml`. A Hindi or Marathi scene now needs about 57 percent more
  time than before for the same text before it is reported as too fast (for example 85 characters:
  5.7 s instead of 3.6 s). It is a warning, not a block.
- Golden case A3 now uses 5.0 s and 4.0 s instead of 3.0 s and 2.0 s, so it still tells counting
  visible characters (67, needing 4.5 s) from counting code points (92, needing 6.1 s).


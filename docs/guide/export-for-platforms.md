# Exporting for each platform, and handing off to an editor

## Sizes

`topslate render PROJECT --preset NAME` (repeat `--preset` for several). With none given, the program
writes `landscape-1080` and `vertical-1080`. The sizes are in `data/presets.toml`, not in the
program.

| Preset | Size | Use |
|---|---|---|
| `landscape-1080` | 1920×1080, 8 Mb/s | YouTube and most 16:9 places |
| `landscape-2160` | 3840×2160, 35 Mb/s | 4K |
| `vertical-1080` | 1080×1920, 8 Mb/s | Shorts, Reels, TikTok and other 9:16 places |
| `moj-vertical` | 1080×1920, 4 Mb/s | Moj. The platform publishes no size or length rules; 9:16 is used |
| `sharechat-vertical` | 1080×1920, 4 Mb/s, 50 MB limit | ShareChat. 50 MB is its own published limit; the rest is the 9:16 default |
| `draft-360`, `draft-360-vertical` | small | checking a cut quickly |

The platforms' own pages for Shorts, Reels and TikTok were **not** read for this guide: the 9:16
size is the usual one, not a checked rule. Moj's and ShareChat's pages were read on 2026-11-15; what
they do not publish is said in the preset's `source` line.

Every file is checked before it gets its final name: one picture and one sound stream, the preset's
size, the length, and a sound level of -14 LUFS with a ceiling on peaks. A file that fails is kept
as `*.failed-checks.mp4` and the command says which check failed.

## Copying instead of drawing (footage only)

    topslate render talk-clips/01.topslate --preset vertical-1080 --copy

If every scene is footage from one video that is already that size, at the project's steady frame
rate, in H.264, with no captions drawn on it, the picture is copied from the video, key frame to key
frame; only the few frames before each clip's first key frame are drawn again. On 60 s of footage
this took 2.5 s against 8.3 s (a debug build, a test video; not measured on a real camera file).
When it cannot copy it draws as usual and says why, for example "the video is 320×180 and the
export is 640×360". Captions go in the `.srt` and `.vtt` files either way.

## Handing the cut to an editor

    topslate export-timeline PROJECT --otio cut.otio
    topslate export-timeline PROJECT --edl cut.edl

`--otio` writes OpenTimelineIO: one video track, each footage scene as a clip with its in and out
points at the project's frame rate. A clip that starts between two frames (clips made from a talk
start where a word starts) is written at the nearest frame, at most half a frame from where it plays. A made scene (not footage) is first rendered to
`cut.scene-NN.mp4` beside the file (use `--piece-preset` to choose its size), and the file points at
that. A piece that is already there is used as it is; delete it to make it again. `--edl` writes a
CMX3600 list, which can only name parts of video files, so a project with a made scene is refused
with the reason. A file that already exists is never replaced.

**Not yet verified:** that DaVinci Resolve and Kdenlive open these files with the cuts right and no
relinking. That is task D10. The footage in the file is the project's own copy of the video (a
file named by a hash, with no ending), not the path it was imported from, so an editor may ask to
relink it; if it does, point it at that file in the project's `media` folder.

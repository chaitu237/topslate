# Decision: packaging FFmpeg

- **Date:** 2026-11-12
- **Status:** Decided. The helper-process approach is confirmed and a shippable (LGPL) build has been made and measured.

## Question

The design runs FFmpeg and ffprobe as helper processes and encodes H.264 with Apple's VideoToolbox from a build with no GPL parts. Is that fast enough, and can such a build be made?

## Finding 1: the installed FFmpeg cannot be shipped

The Homebrew FFmpeg on the baseline machine (8.0.1) is built with `--enable-gpl --enable-version3 --enable-libx264 --enable-libx265` and reports itself as GPL version 3. Bundling it in a sold, closed-source product is not permitted. It stays useful for development.

## Finding 2: a shippable build can be made, and it is small

`tools/ffmpeg/build.sh` builds FFmpeg 8.0.1 from source in 36 seconds on the baseline machine.

| Check | Result |
|---|---|
| Licence reported by `ffmpeg -L` | GNU Lesser General Public License, version 2.1 or later |
| `--enable-gpl` or `--enable-nonfree` in the build | Neither |
| Linked libraries | Only macOS itself: `libSystem`, AudioToolbox, VideoToolbox, CoreFoundation, CoreMedia, CoreVideo, CoreServices, and the system zlib |
| Size | `ffmpeg` 6.2 MB, `ffprobe` 6.0 MB |
| Architecture | Apple silicon (arm64) only |
| Oldest macOS it starts on | 13.0 (a placeholder, see below) |
| Video encoders | H.264, HEVC and ProRes through VideoToolbox; PNG; JPEG; raw |
| Audio encoders | AAC through AudioToolbox; 16-bit PCM |
| Decoders | H.264, HEVC, ProRes, AAC, MP3, PCM (16-bit, 24-bit, float), PNG, JPEG, WebP, raw |
| Containers written | MP4, MOV, WAV, image sequences |
| Filters | scale, format, fps, resample, loudness normalisation, volume, mix |

Each of these was exercised, not just listed: an H.264 + AAC MP4, an HEVC MP4, a ProRes MOV, a PNG written and read back, a JPEG, a loudness-normalised WAV, and a decode of the build's own H.264 output all succeeded.

## Finding 3: it is as fast as the installed build

Measured on the baseline machine (Apple M4, 16 GB). Median of three runs (nine for the probe), both builds in the same run.

| Measure | Own LGPL build | Installed GPL build |
|---|---|---|
| Encode 10 s of 1920×1080 at 24 fps, VideoToolbox H.264 at 8 Mbit/s + AudioToolbox AAC | 1.19 s = **8.4× real time** | 1.20 s = 8.3× |
| Start `ffprobe`, read a file's streams, exit | **11 ms** | 22 ms |
| Pipe 240 raw RGBA 1920×1080 frames (1.9 GB) into the encoder on standard input | 1.13 s = 213 frames/s = **8.9× real time** | 1.16 s = 8.6× |

Piping uncompressed frames from the compositor to the encoder is not the bottleneck. The design's target (1080p export faster than real time) depends on the compositor, not on FFmpeg.

## What the build taught

- **`configure` drops parts silently.** With automatic detection off, the first build had no PNG support because PNG needs zlib, and nothing warned. The script now enables the system zlib and fails unless every required encoder, decoder, container and filter is present by name.
- **The default build only runs on the build machine's macOS.** The first build required macOS 26. The script now sets a minimum system version.
- **Built-in test sources need a helper codec** (`wrapped_avframe`). It is included so the engine's tests can generate pictures and tone without sample files.
- **The source archive was checked by checksum, not by signature.** The SHA-256 is pinned in the script and matches the one Homebrew records for the same release. FFmpeg's release signature was not verified because `gpg` is not installed here.

## Decision

1. **Keep FFmpeg and ffprobe as helper processes.** Confirmed.
2. **The product ships its own build**, made by the recipe in `tools/ffmpeg/build.sh`: no GPL parts, no "nonfree" parts, VideoToolbox and AudioToolbox on, only the needed formats.
3. **Development may use either build.** The engine finds the helper through one configurable path, so swapping is a setting, not a code change. Phase 1 tests should run against the shippable build, so that a format the product cannot ship is never relied on by accident.
4. **The build output is not committed.** `tools/ffmpeg/work/` and `tools/ffmpeg/out/` are ignored by git; the script recreates them.

## Still open (none blocks phase 1)

- **Minimum macOS version.** 13.0 is a placeholder. The owner decides the real floor before release; it is one line in the script.
- **Intel Macs.** The build is Apple silicon only. Supporting Intel means a second build joined into a universal binary, and VideoToolbox behaviour there would need its own measurement.
- **Release signature.** Verify the source archive against FFmpeg's signing key in the release pipeline (phase 7).
- **Signing and placement** of the two binaries inside the app bundle, and shipping FFmpeg's licence text with a written offer of the source and build recipe, as the LGPL requires (phase 7).
- **Needs a qualified person, not this document:** patent licensing for H.264, HEVC and AAC when distributing software that encodes them, even through Apple's encoders.

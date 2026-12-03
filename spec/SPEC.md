# The spec file: `video.spec.md`

A spec file is the written brief and script of one video. It is a plain text file that a person or a
program can write and read. This page is the description of format version **1** (now `1.1.0`). The same rules
are written as data in [`video.spec.schema.json`](video.spec.schema.json), and five working files are
in [`examples/`](examples/).

Check any file, without making a project and without spending anything:

```bash
topslate spec check my-video.video.spec.md
```

## Shape of the file

A spec file has two parts:

1. **Front matter**: a block of YAML between two lines that hold only `---`. The first `---` must be
   the first thing in the file (blank lines before it are ignored). Windows line endings are fine.
2. **Body**: everything after the closing `---`. It is Markdown for people: notes, sources, anything.
   The program keeps it exactly (leading and trailing blank lines trimmed) and it is part of what an
   approval covers.

The file name ends in `.video.spec.md`. The project the program makes from it is the folder beside
it with the same name and the ending `.topslate`.

## The front matter

Keys marked **required** must be present. Keys not listed here are allowed: they are kept when the
program rewrites the file, and ignored.

| Key | Type | Meaning | What this program does with it today |
|---|---|---|---|
| `rfc_id` | text, required | A name for this spec in your own records | Kept |
| `schema_version` | text, required | The format version, `major.minor.patch`; `1.1.0` for this page (`1.0.0` files open unchanged) | Files with a major version above 1 are refused |
| `project_id` | text, required | A name for the project that does not change | Kept |
| `title` | text, required | The video's title | Names the project; research brief |
| `topic` | text | What the video is about, when that differs from the title | Research brief |
| `recipe_ref` | text, required | Which recipe of choices this video follows; `default` if none | Part of the brief digest; no recipes exist yet |
| `creator_thesis` | text, at least 15 characters, required | The argument the video makes | Research brief |
| `schedule.cron` | text, required | A cron expression of 5 or 6 fields | Checked for the field count only; nothing runs on a schedule yet |
| `schedule.timezone` | text, required | | Kept |
| `schedule.max_concurrent_runs` | whole number 1 to 255, default 1 | | Kept |
| `human_approval.require_human_signoff` | true or false, required | Whether the script must be approved before anything is published | Recorded; see "Approval" |
| `human_approval.status` | `pending`, `approved` or `rejected`, required | | Recorded |
| `human_approval.reviewer`, `approved_at`, `approved_spec_sha256` | text or `null` | Who approved, when (RFC 3339), and the script digest that was approved | Recorded |
| `render.fps` | one of 24, 25, 30, 48, 50, 60, required | Frames a second | Used |
| `render.primary_aspect_ratio` | `16:9` or `9:16`, required | The shape of the main video | Used; any other text is treated as `16:9` |
| `render.secondary_aspect_ratio` | `16:9`, `9:16` or `null` | A second shape to make | Kept; the shapes made are chosen with `topslate render --preset` |
| `render.target_lufs` | whole number, about -70 to 0, required | The loudness the mix is aimed at | Used |
| `render.c2pa_manifest_v2_4` | true or false, required | Whether a content-provenance manifest is wanted | Kept; none is made yet |
| `render.contains_synthetic_media` | true or false, required | Whether the video contains AI-made media | Kept |
| `target_platforms` | list of text, at least one, required | Where the video is meant to go | Kept; nothing is published |
| `scenes` | list, at least one, required | The script, in order | Used |

### Scenes

| Key | Type | Meaning |
|---|---|---|
| `id` | text, required | Unique in the file. Pictures from your own folder (`--pictures`) are matched by it |
| `title` | text, required | A name for the scene; also in the picture prompt |
| `duration_sec` | number from 1.2 to 600, required | Seconds the script asks for. A voice that runs longer stretches the scene |
| `camera_rig` | text, required | A camera move from `data/cameras.toml`; any other name uses `default` |
| `opuscar_style` | text, required | The look asked for in the picture prompt |
| `narration` | text, required (may be empty) | What the narrator says, and the captions. Empty means a silent scene |
| `data_callout` | text or `null` | A short line drawn over the picture |
| `footage` | `{ file, in, out }`, optional (since `1.1.0`) | The scene is a clip of one of your own videos; see below |

### Footage scenes (since `1.1.0`)

A scene can be a clip of a video you imported with `topslate import`, in place of a made picture and
voice:

```yaml
- id: scene_02
  title: The answer, in her own words
  duration_sec: 8.0
  camera_rig: default
  opuscar_style: documentary_evidence
  narration: ""
  data_callout: null
  footage:
    file: talk.mp4
    in: 12.5
    out: 20.5
```

- `file` is the video's name as `topslate assets` lists it. A file that was not imported is refused,
  naming the scene.
- `in` and `out` are seconds from the start of the video. `in` must come before `out`, and `out`
  must lie inside the video.
- `duration_sec` must equal `out` minus `in`, and stays between 1.2 and 600 seconds.
- The clip plays its own sound; no voice is made for it, and nothing about it costs money.
- `narration` may be empty. When given, it is the caption text for the clip.
- A file with no `footage` keys is a valid `1.0.0` file and is never rewritten as `1.1.0`.

**A wide video in a 9:16 frame.** Only part of a wide picture fits an upright frame, so the frame
is a window on it. Left alone, the window follows a rough estimate of where the subject is (where
the picture moves and has detail; no AI model), moving slowly and never jumping. To place it
yourself, pin it with `reframe`:

```yaml
  footage:
    file: talk.mp4
    in: 12.5
    out: 20.5
    reframe:
      - { at: 0, x: 0.3 }
      - { at: 4, x: 0.3 }
      - { at: 6, x: 0.7 }
```

- `at` is seconds into the clip; the pins are in order of time. `x` is the window's centre, from 0
  (the left edge of the picture) to 1 (the right edge).
- Between two pins the window moves in a straight line; before the first and after the last it
  stays. One pin holds it for the whole clip.
- Pins always win over the estimate, and the window is always kept inside the picture.
- In a 16:9 render of a 16:9 video there is nothing to choose, and `reframe` changes nothing.

A project with footage scenes renders like any other. A project made only of footage can also be
rendered with `topslate render --copy`, which copies the picture from the video instead of drawing it
again when the video already has the export's size, frame rate and codec.

Every character in `narration` and `data_callout` must be one the bundled fonts can draw
(Latin and the Indian scripts the program ships fonts for). Emoji are not drawn: a script that
contains them is refused when a video is made, and `topslate spec check` says so first.

## Approval

`human_approval` records that a person read the script. An approval counts only while the script is
exactly what was approved: `approved_spec_sha256` holds the **script digest** at the time, and the
file counts as approved only while the digest of the file as it stands now is the same.

The **script digest** is a SHA-256 over the `scenes` (every key above), the `render` block and the
body, written as 64 lowercase hexadecimal characters. Changing the schedule, the platforms or the
approval record itself does not change it. The **brief digest** covers `title`, `topic`,
`creator_thesis` and `recipe_ref`; when it changes, earlier research is out of date.

When `require_human_signoff` is false the script counts as approved. No command in this version
refuses to render an unapproved script, because nothing is published yet.

## Editing

Edit the file in any editor. The program notices that it changed on disk and applies the change when
asked. When the program rewrites the file (for example after research) the front matter is
written again from its values: **comments inside the front matter are not kept**, unknown keys are,
and the body is.

## Versions, and old files

The version is `major.minor.patch`.

- A **patch** or **minor** change only adds optional keys or allowed values. Nothing that was valid
  becomes invalid, and no key changes its meaning.
- A **major** change may break files. A program that reads major version 1 refuses a file whose
  major version is higher and says so, instead of guessing what it means.
- **Old files always open.** A file with an older version, or with a `schema_version` that is not a
  version at all, is opened as written. The files in `crates/topslate-spec/tests/compat/` are frozen
  copies of files from each version; a test opens every one of them and checks the digests above,
  and none may ever be edited or removed to make a test pass.
- The digests are part of the format. They are computed from the values, so they do not change when
  the file is rewritten, and a test pins them.

## Examples

| File | What it shows |
|---|---|
| `examples/minimal.video.spec.md` | The smallest file the program accepts: one scene |
| `examples/explainer-english.video.spec.md` | Four scenes with callouts and different camera moves |
| `examples/hindi-explainer.video.spec.md` | A script in Hindi (Devanagari) |
| `examples/marathi-explainer.video.spec.md` | A script in Marathi (Devanagari) |
| `examples/vertical-short.video.spec.md` | A `9:16` main shape at 30 frames a second |

Every example opens with `topslate spec check` and makes two videos with `topslate run --stand-in`
(free placeholder pictures and tones). The Hindi and Marathi voices made by the provider have been
listened to and rated 2 of 5 (see `docs/plan/PROGRESS.md`), so the examples show the script format,
not a promise about speech quality.

# Command reference

*Generated from the program's own command definitions by `crates/topslate-cli/tests/docs.rs`; do not edit by hand. The same list, as data, is `topslate commands --json`.*

`topslate` 0.1.0: Turn a script into finished videos.

Add `--json` to any command to get one JSON value on standard output (messages and progress go to standard error either way). Exit codes: 0 done; 1 it was tried and did not work; 2 something you typed or pointed at is wrong; 3 it would spend money that has not been approved; 4 the project cannot be rendered yet; 130 you stopped it.

## Options that work with every command

| Argument | Value | Required | Default | What it does |
|---|---|---|---|---|
| `--json` | none | no | `false` | Print one JSON value on standard output instead of text. Progress and messages go to standard error either way. |

## Commands

### `topslate new`

Create a project folder, from a spec file or from a brief (a title and the argument the video makes).

**Effects:** Reads and changes files.

| Argument | Value | Required | Default | What it does |
|---|---|---|---|---|
| `project_dir` | `PROJECT_DIR` | yes |  |  |
| `--spec` | `SPEC` | no |  | An existing spec file. |
| `--title` | `TITLE` | no |  |  |
| `--topic` | `TOPIC` | no |  | What the video is about. Defaults to the title. |
| `--thesis` | `THESIS` | no |  | The argument the video makes, in a sentence or two. |
| `--shape` | `16:9|9:16` | no |  | The video's shape, with a brief: 16:9 (wide, the default) or 9:16 (tall, for phones). |

### `topslate research`

Research the brief and propose a script: scenes with narration, camera moves and callouts, written into the spec file.

**Effects:** Reads and changes files. SPENDS MONEY: it needs a person's approval of the price.

| Argument | Value | Required | Default | What it does |
|---|---|---|---|---|
| `project_dir` | `PROJECT_DIR` | yes |  |  |
| `--scenes` | `SCENES` | no | `12` | About how many scenes. |
| `--seconds` | `SECONDS` | no | `80` | About how many seconds in all. |
| `--stand-in` | `[free|priced]` | no |  | Use free stand-in providers that make placeholder pictures and tones, instead of the real AI provider. `--stand-in=priced` also shows real prices and amounts, still without calling anything. One of: free, priced. |
| `--text-model` | `MODEL` | no |  | The text model for research and the script, by name, instead of the usual one. The names and prices are in `data/providers/gemini.toml`; `topslate key test gemini` says which the key can use. |
| `--text-provider` | `NAME` | no |  | Where research and the script come from, instead of Gemini: a text service that speaks the OpenAI chat protocol, named in `data/providers/openai-compatible.toml` (`local` is a server on this computer, such as Ollama). With it, `--text-model` names one of that service's models. Such a service cannot search the web, so research then has no sources. Pictures, voices and music still come from the usual provider. |
| `--if-unavailable` | `upgrade|downgrade|stop` | no |  | What to do when a text model or picture size that is asked for is not offered: `stop` (the default) refuses and says what is offered; `upgrade` uses the nearest one that costs more or is larger; `downgrade` the nearest that costs less or is smaller. What was used instead, and its price, is told. Only text models and picture sizes can be replaced. One of: stop, upgrade, downgrade. |
| `--offline` | none | no | `false` | Call no cloud service. Every step must be done on this computer: pictures with `--pictures`, voices with `--voices` or `--voice-provider`, word timings with `--recogniser` or `--no-transcribe`, no music (`--no-music`), research with `--text-provider local`; or `--stand-in`. A step that would use the cloud stops the command before anything is made, and says which. |
| `--approve` | `DOLLARS` | no |  | Permission to spend up to this many dollars in this run. Without it, any run that would cost money stops and says what it would cost. |
| `--project-cap` | `DOLLARS` | no | `2.00` | The most one project may spend in all. |
| `--day-cap` | `DOLLARS` | no | `5.00` | The most that may be spent in one day across all projects. |

### `topslate draft`

Write a free placeholder script from the brief's own words: one scene a sentence. No model, nothing sent anywhere, no cost. It replaces the script; `topslate research` writes a real one.

**Effects:** Reads and changes files.

| Argument | Value | Required | Default | What it does |
|---|---|---|---|---|
| `project_dir` | `PROJECT_DIR` | yes |  |  |

### `topslate status`

Show a project: scenes, problems, spending, finished videos.

**Effects:** Reads files and changes nothing.

| Argument | Value | Required | Default | What it does |
|---|---|---|---|---|
| `project_dir` | `PROJECT_DIR` | yes |  |  |

### `topslate import`

Bring your own video files into a project. Each is checked before it is copied; a small steady copy (a proxy) is made for previews when the original is larger than 1080p, has uneven frames, or is ProRes.

**Effects:** Reads and changes files.

| Argument | Value | Required | Default | What it does |
|---|---|---|---|---|
| `project_dir` | `PROJECT_DIR` | yes |  |  |
| `files` | `FILES` | yes |  |  |

### `topslate assets`

List the video files imported into a project.

**Effects:** Reads files and changes nothing.

| Argument | Value | Required | Default | What it does |
|---|---|---|---|---|
| `project_dir` | `PROJECT_DIR` | yes |  |  |

### `topslate export-timeline`

Write the cut for another editor: `--otio FILE` (OpenTimelineIO) and/or `--edl FILE` (CMX3600, footage only). An existing file is not replaced.

**Effects:** Reads and changes files.

| Argument | Value | Required | Default | What it does |
|---|---|---|---|---|
| `project_dir` | `PROJECT_DIR` | yes |  |  |
| `--otio` | `FILE` | no |  |  |
| `--edl` | `FILE` | no |  |  |
| `--piece-preset` | `NAME` | no |  | The export size for a made scene's piece. Default: landscape-1080 or vertical-1080, whichever the project's shape is. |

### `topslate edit`

Cut and trim scenes. Every edit is kept in the project's history and can be taken back with `topslate undo`. Times are seconds (`2.5`) or frames (`48f`); a minus sign means earlier or shorter.

| Argument | Value | Required | Default | What it does |
|---|---|---|---|---|
| `project_dir` | `PROJECT_DIR` | yes |  |  |

#### `topslate edit split`

Cut the scene playing at a time in two.

**Effects:** Reads and changes files.

| Argument | Value | Required | Default | What it does |
|---|---|---|---|---|
| `--at` | `AT` | yes |  | Where to cut, from the start of the video. |

#### `topslate edit trim`

Move the end of a scene (or, with `--head`, its start); later scenes move with it.

**Effects:** Reads and changes files.

| Argument | Value | Required | Default | What it does |
|---|---|---|---|---|
| `scene` | `SCENE` | yes |  |  |
| `--by` | `BY` | yes |  | How much longer (or, with a minus sign, shorter) the scene's end becomes. With `--head`: how much is cut off the start (a minus sign gives it back). |
| `--head` | none | no | `false` | Move the start of the scene. For a clip of footage the in point moves with it. |

#### `topslate edit roll`

Move the cut between a scene and the one after it; the video keeps its length.

**Effects:** Reads and changes files.

| Argument | Value | Required | Default | What it does |
|---|---|---|---|---|
| `scene` | `SCENE` | yes |  |  |
| `--by` | `BY` | yes |  | How much later (or, with a minus sign, earlier) the cut comes. |

#### `topslate edit slip`

Show a different part of the video in a footage scene, keeping its length.

**Effects:** Reads and changes files.

| Argument | Value | Required | Default | What it does |
|---|---|---|---|---|
| `scene` | `SCENE` | yes |  |  |
| `--by` | `BY` | yes |  | How much later (or, with a minus sign, earlier) in the video the clip starts. |

#### `topslate edit delete`

Remove a scene.

**Effects:** Reads and changes files.

| Argument | Value | Required | Default | What it does |
|---|---|---|---|---|
| `scene` | `SCENE` | yes |  |  |

#### `topslate edit move`

Move a scene to another place in the order.

**Effects:** Reads and changes files.

| Argument | Value | Required | Default | What it does |
|---|---|---|---|---|
| `scene` | `SCENE` | yes |  |  |
| `--to` | `TO` | yes |  | The new position, counting from 1. |

### `topslate transcribe`

Hear the words of the videos you imported, with the time of each word. Uses the local recogniser (`whisper-small`, free, on this computer) unless another is named; the provider's own recogniser costs money and asks first.

**Effects:** Reads and changes files. SPENDS MONEY: it needs a person's approval of the price.

| Argument | Value | Required | Default | What it does |
|---|---|---|---|---|
| `project_dir` | `PROJECT_DIR` | yes |  |  |
| `--recogniser` | `NAME` | no |  | The sidecar that hears the words, by its name in `data/sidecars.toml`; `default` means the provider's own recogniser (paid). Default: whisper-small. |
| `--language` | `LANGUAGE` | no |  | The language spoken, such as en, hi or mr. Left out, the recogniser decides. |
| `--allow-unlisted-model` | none | no | `false` | Use a sidecar whose model file is not in `data/models.toml`. |
| `--stand-in` | `[free|priced]` | no |  | Use free stand-in providers that make placeholder pictures and tones, instead of the real AI provider. `--stand-in=priced` also shows real prices and amounts, still without calling anything. One of: free, priced. |
| `--text-model` | `MODEL` | no |  | The text model for research and the script, by name, instead of the usual one. The names and prices are in `data/providers/gemini.toml`; `topslate key test gemini` says which the key can use. |
| `--text-provider` | `NAME` | no |  | Where research and the script come from, instead of Gemini: a text service that speaks the OpenAI chat protocol, named in `data/providers/openai-compatible.toml` (`local` is a server on this computer, such as Ollama). With it, `--text-model` names one of that service's models. Such a service cannot search the web, so research then has no sources. Pictures, voices and music still come from the usual provider. |
| `--if-unavailable` | `upgrade|downgrade|stop` | no |  | What to do when a text model or picture size that is asked for is not offered: `stop` (the default) refuses and says what is offered; `upgrade` uses the nearest one that costs more or is larger; `downgrade` the nearest that costs less or is smaller. What was used instead, and its price, is told. Only text models and picture sizes can be replaced. One of: stop, upgrade, downgrade. |
| `--offline` | none | no | `false` | Call no cloud service. Every step must be done on this computer: pictures with `--pictures`, voices with `--voices` or `--voice-provider`, word timings with `--recogniser` or `--no-transcribe`, no music (`--no-music`), research with `--text-provider local`; or `--stand-in`. A step that would use the cloud stops the command before anything is made, and says which. |
| `--approve` | `DOLLARS` | no |  | Permission to spend up to this many dollars in this run. Without it, any run that would cost money stops and says what it would cost. |
| `--project-cap` | `DOLLARS` | no | `2.00` | The most one project may spend in all. |
| `--day-cap` | `DOLLARS` | no | `5.00` | The most that may be spent in one day across all projects. |

### `topslate transcript`

List the words heard in the project's footage scenes, numbered, with their times.

**Effects:** Reads files and changes nothing.

| Argument | Value | Required | Default | What it does |
|---|---|---|---|---|
| `project_dir` | `PROJECT_DIR` | yes |  |  |

### `topslate highlights`

Ask for the best moments of the heard words. The answer is checked: inside the transcript, within the length, no shared words. A moment that misses a sentence is moved to the nearest one, and the move is said. `--stand-in` picks evenly spaced moments and spends nothing.

**Effects:** Reads and changes files. SPENDS MONEY: it needs a person's approval of the price.

| Argument | Value | Required | Default | What it does |
|---|---|---|---|---|
| `project_dir` | `PROJECT_DIR` | yes |  |  |
| `--count` | `COUNT` | no | `5` | How many moments. |
| `--seconds` | `SECONDS` | no | `30-60` | The shortest and longest a moment may be, in seconds, as `30-60`. |
| `--stand-in` | `[free|priced]` | no |  | Use free stand-in providers that make placeholder pictures and tones, instead of the real AI provider. `--stand-in=priced` also shows real prices and amounts, still without calling anything. One of: free, priced. |
| `--text-model` | `MODEL` | no |  | The text model for research and the script, by name, instead of the usual one. The names and prices are in `data/providers/gemini.toml`; `topslate key test gemini` says which the key can use. |
| `--text-provider` | `NAME` | no |  | Where research and the script come from, instead of Gemini: a text service that speaks the OpenAI chat protocol, named in `data/providers/openai-compatible.toml` (`local` is a server on this computer, such as Ollama). With it, `--text-model` names one of that service's models. Such a service cannot search the web, so research then has no sources. Pictures, voices and music still come from the usual provider. |
| `--if-unavailable` | `upgrade|downgrade|stop` | no |  | What to do when a text model or picture size that is asked for is not offered: `stop` (the default) refuses and says what is offered; `upgrade` uses the nearest one that costs more or is larger; `downgrade` the nearest that costs less or is smaller. What was used instead, and its price, is told. Only text models and picture sizes can be replaced. One of: stop, upgrade, downgrade. |
| `--offline` | none | no | `false` | Call no cloud service. Every step must be done on this computer: pictures with `--pictures`, voices with `--voices` or `--voice-provider`, word timings with `--recogniser` or `--no-transcribe`, no music (`--no-music`), research with `--text-provider local`; or `--stand-in`. A step that would use the cloud stops the command before anything is made, and says which. |
| `--approve` | `DOLLARS` | no |  | Permission to spend up to this many dollars in this run. Without it, any run that would cost money stops and says what it would cost. |
| `--project-cap` | `DOLLARS` | no | `2.00` | The most one project may spend in all. |
| `--day-cap` | `DOLLARS` | no | `5.00` | The most that may be spent in one day across all projects. |

### `topslate clips`

Make one 9:16 project for each highlight, with the footage and its words as captions.

**Effects:** Reads and changes files.

| Argument | Value | Required | Default | What it does |
|---|---|---|---|---|
| `project_dir` | `PROJECT_DIR` | yes |  |  |

### `topslate cut`

Cut footage by its words: chosen words, long pauses, filler words. Everything asked for is cut as one edit, so one `topslate undo` takes it all back. A cut never clips a word.

**Effects:** Reads and changes files.

| Argument | Value | Required | Default | What it does |
|---|---|---|---|---|
| `project_dir` | `PROJECT_DIR` | yes |  |  |
| `--words` | `FROM-TO` | no |  | Words to remove, by their numbers in `topslate transcript`: `120-145`. May be repeated. |
| `--pauses-over` | `SECONDS` | no |  | Shorten every silence longer than this many seconds. |
| `--fillers` | none | no | `false` | Remove filler words ("um", and words such as "तो" only when they stand alone; the lists are in `data/fillers.toml`). |

### `topslate undo`

Take back the last edit.

**Effects:** Reads and changes files.

| Argument | Value | Required | Default | What it does |
|---|---|---|---|---|
| `project_dir` | `PROJECT_DIR` | yes |  |  |

### `topslate redo`

Make again the edit that was last taken back.

**Effects:** Reads and changes files.

| Argument | Value | Required | Default | What it does |
|---|---|---|---|---|
| `project_dir` | `PROJECT_DIR` | yes |  |  |

### `topslate estimate`

Show what the remaining paid work would cost. Spends nothing.

**Effects:** Reads files and changes nothing.

| Argument | Value | Required | Default | What it does |
|---|---|---|---|---|
| `project_dir` | `PROJECT_DIR` | yes |  |  |
| `--stand-in` | `[free|priced]` | no |  | Use free stand-in providers that make placeholder pictures and tones, instead of the real AI provider. `--stand-in=priced` also shows real prices and amounts, still without calling anything. One of: free, priced. |
| `--text-model` | `MODEL` | no |  | The text model for research and the script, by name, instead of the usual one. The names and prices are in `data/providers/gemini.toml`; `topslate key test gemini` says which the key can use. |
| `--text-provider` | `NAME` | no |  | Where research and the script come from, instead of Gemini: a text service that speaks the OpenAI chat protocol, named in `data/providers/openai-compatible.toml` (`local` is a server on this computer, such as Ollama). With it, `--text-model` names one of that service's models. Such a service cannot search the web, so research then has no sources. Pictures, voices and music still come from the usual provider. |
| `--if-unavailable` | `upgrade|downgrade|stop` | no |  | What to do when a text model or picture size that is asked for is not offered: `stop` (the default) refuses and says what is offered; `upgrade` uses the nearest one that costs more or is larger; `downgrade` the nearest that costs less or is smaller. What was used instead, and its price, is told. Only text models and picture sizes can be replaced. One of: stop, upgrade, downgrade. |
| `--offline` | none | no | `false` | Call no cloud service. Every step must be done on this computer: pictures with `--pictures`, voices with `--voices` or `--voice-provider`, word timings with `--recogniser` or `--no-transcribe`, no music (`--no-music`), research with `--text-provider local`; or `--stand-in`. A step that would use the cloud stops the command before anything is made, and says which. |
| `--voice` | `VOICE` | no |  | The narrator's voice. Default: the project's last choice, else Kore. |
| `--language` | `LANGUAGE` | no |  | Language code for speech and word timings, such as `en` or `mr`. |
| `--image-size` | `IMAGE_SIZE` | no |  | Picture size. Default: the project's last choice, else 2k. One of: 1k, 2k, 4k. |
| `--pictures` | `FOLDER` | no |  | Use your own pictures from this folder instead of having them drawn: free, and each scene takes the image named for its id, its title in lower case with dashes, or its number (`2.png`, `02-hook.jpg`). Every scene needs exactly one, except a scene that plays your own clip. |
| `--voices` | `FOLDER` | no |  | Use your own voice recordings from this folder instead of a made voice: free. One recording (`.wav`, `.mp3`, `.m4a` or `.aac`) for each scene that has narration and is not your own clip, named like a scene's picture: its id, its title in lower case with dashes, or its number (`2.wav`, `02-hook.mp3`). |
| `--no-music` | none | no | `false` | Make no music track. |
| `--music` | none | no | `false` | Make a music track again, after an earlier `--no-music`. |
| `--no-transcribe` | none | no | `false` | Estimate word timings from the script instead of asking a transcriber. |
| `--transcribe` | none | no | `false` | Ask a transcriber for word timings again, after an earlier `--no-transcribe`. |
| `--voice-check` | `VOICE_CHECK` | no |  | When a voice does not say what the script says: `warn` reports it (the default); `block` fails the scene if a word was not heard or a number was said differently. One of: warn, block. |
| `--voice-provider` | `NAME` | no |  | Make the voices with a sidecar (a local model run as a separate program) instead of the provider's voice: free. The names are in `data/sidecars.toml` (`stand-in-voice` needs no model). Remembered by the project; `default` goes back to the provider's voice. |
| `--recogniser` | `NAME` | no |  | Hear the word timings with a sidecar instead of the provider's transcriber: free. The names are in `data/sidecars.toml`. Remembered by the project; `default` goes back. |
| `--allow-unlisted-model` | none | no | `false` | Let a sidecar use a model file that is not in the model registry (`topslate models list`), for this run only. Without it such a sidecar is refused, because the model's licence is not known here. Not remembered, and not something an agent's tools can pass. |

### `topslate generate`

Make the pictures, voices, word timings and music.

**Effects:** Reads and changes files. SPENDS MONEY: it needs a person's approval of the price.

| Argument | Value | Required | Default | What it does |
|---|---|---|---|---|
| `project_dir` | `PROJECT_DIR` | yes |  |  |
| `--stand-in` | `[free|priced]` | no |  | Use free stand-in providers that make placeholder pictures and tones, instead of the real AI provider. `--stand-in=priced` also shows real prices and amounts, still without calling anything. One of: free, priced. |
| `--text-model` | `MODEL` | no |  | The text model for research and the script, by name, instead of the usual one. The names and prices are in `data/providers/gemini.toml`; `topslate key test gemini` says which the key can use. |
| `--text-provider` | `NAME` | no |  | Where research and the script come from, instead of Gemini: a text service that speaks the OpenAI chat protocol, named in `data/providers/openai-compatible.toml` (`local` is a server on this computer, such as Ollama). With it, `--text-model` names one of that service's models. Such a service cannot search the web, so research then has no sources. Pictures, voices and music still come from the usual provider. |
| `--if-unavailable` | `upgrade|downgrade|stop` | no |  | What to do when a text model or picture size that is asked for is not offered: `stop` (the default) refuses and says what is offered; `upgrade` uses the nearest one that costs more or is larger; `downgrade` the nearest that costs less or is smaller. What was used instead, and its price, is told. Only text models and picture sizes can be replaced. One of: stop, upgrade, downgrade. |
| `--offline` | none | no | `false` | Call no cloud service. Every step must be done on this computer: pictures with `--pictures`, voices with `--voices` or `--voice-provider`, word timings with `--recogniser` or `--no-transcribe`, no music (`--no-music`), research with `--text-provider local`; or `--stand-in`. A step that would use the cloud stops the command before anything is made, and says which. |
| `--voice` | `VOICE` | no |  | The narrator's voice. Default: the project's last choice, else Kore. |
| `--language` | `LANGUAGE` | no |  | Language code for speech and word timings, such as `en` or `mr`. |
| `--image-size` | `IMAGE_SIZE` | no |  | Picture size. Default: the project's last choice, else 2k. One of: 1k, 2k, 4k. |
| `--pictures` | `FOLDER` | no |  | Use your own pictures from this folder instead of having them drawn: free, and each scene takes the image named for its id, its title in lower case with dashes, or its number (`2.png`, `02-hook.jpg`). Every scene needs exactly one, except a scene that plays your own clip. |
| `--voices` | `FOLDER` | no |  | Use your own voice recordings from this folder instead of a made voice: free. One recording (`.wav`, `.mp3`, `.m4a` or `.aac`) for each scene that has narration and is not your own clip, named like a scene's picture: its id, its title in lower case with dashes, or its number (`2.wav`, `02-hook.mp3`). |
| `--no-music` | none | no | `false` | Make no music track. |
| `--music` | none | no | `false` | Make a music track again, after an earlier `--no-music`. |
| `--no-transcribe` | none | no | `false` | Estimate word timings from the script instead of asking a transcriber. |
| `--transcribe` | none | no | `false` | Ask a transcriber for word timings again, after an earlier `--no-transcribe`. |
| `--voice-check` | `VOICE_CHECK` | no |  | When a voice does not say what the script says: `warn` reports it (the default); `block` fails the scene if a word was not heard or a number was said differently. One of: warn, block. |
| `--voice-provider` | `NAME` | no |  | Make the voices with a sidecar (a local model run as a separate program) instead of the provider's voice: free. The names are in `data/sidecars.toml` (`stand-in-voice` needs no model). Remembered by the project; `default` goes back to the provider's voice. |
| `--recogniser` | `NAME` | no |  | Hear the word timings with a sidecar instead of the provider's transcriber: free. The names are in `data/sidecars.toml`. Remembered by the project; `default` goes back. |
| `--allow-unlisted-model` | none | no | `false` | Let a sidecar use a model file that is not in the model registry (`topslate models list`), for this run only. Without it such a sidecar is refused, because the model's licence is not known here. Not remembered, and not something an agent's tools can pass. |
| `--approve` | `DOLLARS` | no |  | Permission to spend up to this many dollars in this run. Without it, any run that would cost money stops and says what it would cost. |
| `--project-cap` | `DOLLARS` | no | `2.00` | The most one project may spend in all. |
| `--day-cap` | `DOLLARS` | no | `5.00` | The most that may be spent in one day across all projects. |

### `topslate make`

Make one picture, voice or music track from your own words, kept in the project. A price above nothing stops and says the price unless `--approve` covers it; `--price-only` says the price and makes nothing. The same request made before is reused for free.

**Effects:** Reads and changes files. SPENDS MONEY: it needs a person's approval of the price.

| Argument | Value | Required | Default | What it does |
|---|---|---|---|---|
| `project_dir` | `PROJECT_DIR` | yes |  |  |
| `what` | `WHAT` | yes |  | What to make. One of: picture, voice, music, video, image-edit, lipsync, upscale. |
| `--prompt` | `PROMPT` | no |  | The picture, the music or the video described, the words the voice says, or how to change a picture. An upscale and a lip sync need none. |
| `--shape` | `16:9|9:16` | no |  | The picture's shape: 16:9 or 9:16. Default: the project's. |
| `--voice` | `VOICE` | no |  | The voice. Default: the project's last choice, else Kore. |
| `--language` | `LANGUAGE` | no |  | Language code for the voice, such as `en` or `mr`. |
| `--image-size` | `IMAGE_SIZE` | no |  | Picture size. Default: the project's last choice, else 2k. One of: 1k, 2k, 4k. |
| `--first-frame` | `FILE` | no |  | A video's first frame: a picture. |
| `--last-frame` | `FILE` | no |  | A video's last frame: a picture. |
| `--picture` | `FILE` | no |  | The picture to change (image-edit) or to make larger (upscale). |
| `--video` | `FILE` | no |  | The video to lay a voice on (lipsync) or to make larger (upscale). |
| `--sound` | `FILE` | no |  | The voice to lay on the video (lipsync). |
| `--seconds` | `SECONDS` | no | `5` | A video's length in seconds. |
| `--price-only` | none | no | `false` | Say the price and make nothing. |
| `--stand-in` | `[free|priced]` | no |  | Use free stand-in providers that make placeholder pictures and tones, instead of the real AI provider. `--stand-in=priced` also shows real prices and amounts, still without calling anything. One of: free, priced. |
| `--text-model` | `MODEL` | no |  | The text model for research and the script, by name, instead of the usual one. The names and prices are in `data/providers/gemini.toml`; `topslate key test gemini` says which the key can use. |
| `--text-provider` | `NAME` | no |  | Where research and the script come from, instead of Gemini: a text service that speaks the OpenAI chat protocol, named in `data/providers/openai-compatible.toml` (`local` is a server on this computer, such as Ollama). With it, `--text-model` names one of that service's models. Such a service cannot search the web, so research then has no sources. Pictures, voices and music still come from the usual provider. |
| `--if-unavailable` | `upgrade|downgrade|stop` | no |  | What to do when a text model or picture size that is asked for is not offered: `stop` (the default) refuses and says what is offered; `upgrade` uses the nearest one that costs more or is larger; `downgrade` the nearest that costs less or is smaller. What was used instead, and its price, is told. Only text models and picture sizes can be replaced. One of: stop, upgrade, downgrade. |
| `--offline` | none | no | `false` | Call no cloud service. Every step must be done on this computer: pictures with `--pictures`, voices with `--voices` or `--voice-provider`, word timings with `--recogniser` or `--no-transcribe`, no music (`--no-music`), research with `--text-provider local`; or `--stand-in`. A step that would use the cloud stops the command before anything is made, and says which. |
| `--approve` | `DOLLARS` | no |  | Permission to spend up to this many dollars in this run. Without it, any run that would cost money stops and says what it would cost. |
| `--project-cap` | `DOLLARS` | no | `2.00` | The most one project may spend in all. |
| `--day-cap` | `DOLLARS` | no | `5.00` | The most that may be spent in one day across all projects. |

### `topslate resume`

Finish the slow jobs (video, picture edits, lip sync, upscales) a stopped program left started at the provider: each is waited for and collected, never started again.

**Effects:** Reads and changes files.

| Argument | Value | Required | Default | What it does |
|---|---|---|---|---|
| `project_dir` | `PROJECT_DIR` | yes |  |  |
| `--stand-in` | `[free|priced]` | no |  | Use free stand-in providers that make placeholder pictures and tones, instead of the real AI provider. `--stand-in=priced` also shows real prices and amounts, still without calling anything. One of: free, priced. |
| `--text-model` | `MODEL` | no |  | The text model for research and the script, by name, instead of the usual one. The names and prices are in `data/providers/gemini.toml`; `topslate key test gemini` says which the key can use. |
| `--text-provider` | `NAME` | no |  | Where research and the script come from, instead of Gemini: a text service that speaks the OpenAI chat protocol, named in `data/providers/openai-compatible.toml` (`local` is a server on this computer, such as Ollama). With it, `--text-model` names one of that service's models. Such a service cannot search the web, so research then has no sources. Pictures, voices and music still come from the usual provider. |
| `--if-unavailable` | `upgrade|downgrade|stop` | no |  | What to do when a text model or picture size that is asked for is not offered: `stop` (the default) refuses and says what is offered; `upgrade` uses the nearest one that costs more or is larger; `downgrade` the nearest that costs less or is smaller. What was used instead, and its price, is told. Only text models and picture sizes can be replaced. One of: stop, upgrade, downgrade. |
| `--offline` | none | no | `false` | Call no cloud service. Every step must be done on this computer: pictures with `--pictures`, voices with `--voices` or `--voice-provider`, word timings with `--recogniser` or `--no-transcribe`, no music (`--no-music`), research with `--text-provider local`; or `--stand-in`. A step that would use the cloud stops the command before anything is made, and says which. |

### `topslate render`

Write the finished videos.

**Effects:** Reads and changes files.

| Argument | Value | Required | Default | What it does |
|---|---|---|---|---|
| `project_dir` | `PROJECT_DIR` | yes |  |  |
| `--preset` | `NAME` | no |  | An export size to write; repeat for several. Default: landscape-1080 and vertical-1080. |
| `--captions` | `CAPTIONS` | no |  | How the captions are written: `script` (as the script is written; the default) or `hinglish` (Hindi in Roman letters, the everyday way; English words kept as written). Remembered by the project. A `hinglish.toml` in the project folder can fix any word's spelling (`[words]`, `"बारिश" = "baarish"`). One of: script, hinglish. |
| `--copy` | none | no | `false` | Copy the picture from the footage, key frame to key frame, instead of drawing it again, when every scene is footage from one video that already has the export's size, frame rate and codec and has no captions drawn on it. Says why when it cannot. |

### `topslate run`

The whole way: spec file (or project) to finished videos.

**Effects:** Reads and changes files. SPENDS MONEY: it needs a person's approval of the price.

| Argument | Value | Required | Default | What it does |
|---|---|---|---|---|
| `target` | `TARGET` | yes |  | A spec file, or a project folder. |
| `--stand-in` | `[free|priced]` | no |  | Use free stand-in providers that make placeholder pictures and tones, instead of the real AI provider. `--stand-in=priced` also shows real prices and amounts, still without calling anything. One of: free, priced. |
| `--text-model` | `MODEL` | no |  | The text model for research and the script, by name, instead of the usual one. The names and prices are in `data/providers/gemini.toml`; `topslate key test gemini` says which the key can use. |
| `--text-provider` | `NAME` | no |  | Where research and the script come from, instead of Gemini: a text service that speaks the OpenAI chat protocol, named in `data/providers/openai-compatible.toml` (`local` is a server on this computer, such as Ollama). With it, `--text-model` names one of that service's models. Such a service cannot search the web, so research then has no sources. Pictures, voices and music still come from the usual provider. |
| `--if-unavailable` | `upgrade|downgrade|stop` | no |  | What to do when a text model or picture size that is asked for is not offered: `stop` (the default) refuses and says what is offered; `upgrade` uses the nearest one that costs more or is larger; `downgrade` the nearest that costs less or is smaller. What was used instead, and its price, is told. Only text models and picture sizes can be replaced. One of: stop, upgrade, downgrade. |
| `--offline` | none | no | `false` | Call no cloud service. Every step must be done on this computer: pictures with `--pictures`, voices with `--voices` or `--voice-provider`, word timings with `--recogniser` or `--no-transcribe`, no music (`--no-music`), research with `--text-provider local`; or `--stand-in`. A step that would use the cloud stops the command before anything is made, and says which. |
| `--voice` | `VOICE` | no |  | The narrator's voice. Default: the project's last choice, else Kore. |
| `--language` | `LANGUAGE` | no |  | Language code for speech and word timings, such as `en` or `mr`. |
| `--image-size` | `IMAGE_SIZE` | no |  | Picture size. Default: the project's last choice, else 2k. One of: 1k, 2k, 4k. |
| `--pictures` | `FOLDER` | no |  | Use your own pictures from this folder instead of having them drawn: free, and each scene takes the image named for its id, its title in lower case with dashes, or its number (`2.png`, `02-hook.jpg`). Every scene needs exactly one, except a scene that plays your own clip. |
| `--voices` | `FOLDER` | no |  | Use your own voice recordings from this folder instead of a made voice: free. One recording (`.wav`, `.mp3`, `.m4a` or `.aac`) for each scene that has narration and is not your own clip, named like a scene's picture: its id, its title in lower case with dashes, or its number (`2.wav`, `02-hook.mp3`). |
| `--no-music` | none | no | `false` | Make no music track. |
| `--music` | none | no | `false` | Make a music track again, after an earlier `--no-music`. |
| `--no-transcribe` | none | no | `false` | Estimate word timings from the script instead of asking a transcriber. |
| `--transcribe` | none | no | `false` | Ask a transcriber for word timings again, after an earlier `--no-transcribe`. |
| `--voice-check` | `VOICE_CHECK` | no |  | When a voice does not say what the script says: `warn` reports it (the default); `block` fails the scene if a word was not heard or a number was said differently. One of: warn, block. |
| `--voice-provider` | `NAME` | no |  | Make the voices with a sidecar (a local model run as a separate program) instead of the provider's voice: free. The names are in `data/sidecars.toml` (`stand-in-voice` needs no model). Remembered by the project; `default` goes back to the provider's voice. |
| `--recogniser` | `NAME` | no |  | Hear the word timings with a sidecar instead of the provider's transcriber: free. The names are in `data/sidecars.toml`. Remembered by the project; `default` goes back. |
| `--allow-unlisted-model` | none | no | `false` | Let a sidecar use a model file that is not in the model registry (`topslate models list`), for this run only. Without it such a sidecar is refused, because the model's licence is not known here. Not remembered, and not something an agent's tools can pass. |
| `--approve` | `DOLLARS` | no |  | Permission to spend up to this many dollars in this run. Without it, any run that would cost money stops and says what it would cost. |
| `--project-cap` | `DOLLARS` | no | `2.00` | The most one project may spend in all. |
| `--day-cap` | `DOLLARS` | no | `5.00` | The most that may be spent in one day across all projects. |
| `--preset` | `NAME` | no |  | An export size to write; repeat for several. Default: landscape-1080 and vertical-1080. |
| `--captions` | `CAPTIONS` | no |  | How the captions are written: `script` (as the script is written; the default) or `hinglish` (Hindi in Roman letters, the everyday way; English words kept as written). Remembered by the project. A `hinglish.toml` in the project folder can fix any word's spelling (`[words]`, `"बारिश" = "baarish"`). One of: script, hinglish. |

### `topslate doctor`

Check that everything the tool needs is in place.

**Effects:** Reads files and changes nothing.

### `topslate commands`

List every command and its options. With --json, as data an agent can read.

**Effects:** Reads and writes nothing.

### `topslate mcp`

Serve the studio to an AI agent over MCP, on standard input and output. The agent can reach only the --root folders, can approve spending only up to --max-approve in one call, and has no tool that deletes, changes a limit or reads the key.

**Effects:** Reads and writes nothing.

| Argument | Value | Required | Default | What it does |
|---|---|---|---|---|
| `--root` | `DIR` | yes |  | A folder the agent may use. Give it once for each folder. |
| `--max-approve` | `DOLLARS` | no | `1.00` | The most one call may approve to spend. |
| `--level` | `LEVEL` | no | `2` | How much the agent may do: 0 advise (read only), 1 draft (also edit the script and render, spend nothing), 2 make (also generate, within your limits). Default 2. Nothing an agent says raises it. |

### `topslate key`

Keep, check or remove an AI provider's API key in the macOS Keychain.

#### `topslate key set`

Store the key. It is typed at a hidden prompt, never as an argument.

**Effects:** Changes what the program may do (a key, a limit or a level): only the person does this. Reads and changes files.

| Argument | Value | Required | Default | What it does |
|---|---|---|---|---|
| `provider` | `PROVIDER` | yes |  |  One of: gemini, anthropic, openai-compatible. |
| `--profile` | `NAME` | no |  | With `openai-compatible`: which service of `data/providers/openai-compatible.toml`. |

#### `topslate key test`

Check that the key is accepted and the configured models exist. Free. With --spend (Gemini only), also makes one picture, one short recording and one transcription (about four cents) to prove each call works.

**Effects:** Changes what the program may do (a key, a limit or a level): only the person does this. SPENDS MONEY: it needs a person's approval of the price.

| Argument | Value | Required | Default | What it does |
|---|---|---|---|---|
| `provider` | `PROVIDER` | yes |  |  One of: gemini, anthropic, openai-compatible. |
| `--profile` | `NAME` | no |  | With `openai-compatible`: which service of `data/providers/openai-compatible.toml`. |
| `--spend` | none | no | `false` |  |
| `--approve` | `DOLLARS` | no |  | With --spend: permission to spend up to this many dollars. |

#### `topslate key delete`

Remove the key from the Keychain.

**Effects:** Changes what the program may do (a key, a limit or a level): only the person does this. Reads and changes files.

| Argument | Value | Required | Default | What it does |
|---|---|---|---|---|
| `provider` | `PROVIDER` | yes |  |  One of: gemini, anthropic, openai-compatible. |
| `--profile` | `NAME` | no |  | With `openai-compatible`: which service of `data/providers/openai-compatible.toml`. |

### `topslate chat`

Talk to an AI assistant about a project, in the terminal. It uses the same tools, folder guard and limits as `topslate mcp`, shows what it plans before it acts, and never spends money without asking you the price. Everything is recorded in the project's `logs` folder, and a later chat can go on from it with `--resume`.

**Effects:** Reads and changes files. SPENDS MONEY: it needs a person's approval of the price.

| Argument | Value | Required | Default | What it does |
|---|---|---|---|---|
| `project_dir` | `PROJECT_DIR` | yes |  |  |
| `--with` | `MODEL` | yes |  | Which model answers: `gemini` (your Gemini key), `anthropic` (your Anthropic key), or `openai-compatible` (a text service from `data/providers/openai-compatible.toml`, with `--profile`). One of: gemini, anthropic, openai-compatible. |
| `--profile` | `NAME` | no |  | With `openai-compatible`: which service (`local` is a server on this computer). |
| `--model` | `MODEL` | no |  | The model's name, if not the usual one for the service (see `data/providers/`). |
| `--level` | `LEVEL` | no | `2` | How much the assistant may do: 0 advise (read only), 1 draft (also edit the script and render, spend nothing), 2 make (also generate, after you approve the price). Default 2. |
| `--max-approve` | `DOLLARS` | no | `1.00` | The most you can approve for one `generate` in this chat. |
| `--resume` | `LOG` | no |  | Go on from an earlier chat: `latest`, or the path of one of its logs. |

### `topslate spec`

Work with spec files (`video.spec.md`) without making a project.

#### `topslate spec check`

Check a spec file: that it opens, that every scene can be made into a video, and anything that works but may not be what was meant. Reads the file only; makes nothing and spends nothing. The format is described in `spec/SPEC.md`.

**Effects:** Reads files and changes nothing.

| Argument | Value | Required | Default | What it does |
|---|---|---|---|---|
| `file` | `FILE` | yes |  |  |

### `topslate models`

The model registry: the local models this program knows, with the licence, size and hash of each (`data/models.toml`).

#### `topslate models list`

List the registered models: what each is for, its licence and where that was read, whether it is gated, its size and where to get it. Downloads nothing.

**Effects:** Reads and writes nothing.

#### `topslate models check`

Say whether a file on this computer is one of the registered models, by its SHA-256. Reads the file only. A file that is not registered ends the command with exit code 1.

**Effects:** Reads files and changes nothing.

| Argument | Value | Required | Default | What it does |
|---|---|---|---|---|
| `file` | `FILE` | yes |  |  |

### `topslate sidecar`

Sidecars: local models that run as separate programs (`docs/dev/sidecar-protocol.md`).

#### `topslate sidecar stand-in`

Be a stand-in sidecar: speak the sidecar protocol on standard input and output with no model. As `speech` it writes a quiet tone for each request; as `transcribe` it returns evenly spaced words. Free. It is what `--voice-provider stand-in-voice` and `--recogniser stand-in-recogniser` run, and an example of a sidecar.

**Effects:** Reads and changes files.

| Argument | Value | Required | Default | What it does |
|---|---|---|---|---|
| `kind` | `KIND` | yes |  |  One of: speech, transcribe. |

#### `topslate sidecar whisper`

Be the whisper.cpp sidecar: hear word timings with `whisper-cli` and a model file in `~/Library/Application Support/TopSlate/models` (or `TOPSLATE_MODELS_DIR`). Downloads nothing.

**Effects:** Reads files and changes nothing.

| Argument | Value | Required | Default | What it does |
|---|---|---|---|---|
| `--model` | `FILE` | yes |  | The model file's name in the models folder, such as `ggml-small.bin`. |

#### `topslate sidecar parler`

Be the Indic Parler-TTS voice: runs `tools/parler/sidecar.py` (built into this program) with the Python environment in `~/Library/Application Support/TopSlate/sidecars/parler`, offline, and the model in the models folder (`indic-parler-tts`). Downloads nothing.

**Effects:** Reads and changes files.

| Argument | Value | Required | Default | What it does |
|---|---|---|---|---|
| `--speaker` | `LANGUAGE=NAME` | no |  | The model's speaker for a language, as `hi=Divya`; repeat for each language. |
| `--known` | `LANGUAGE=NAMES` | no |  | Every speaker the model has for a language, as `hi=Rohit,Divya`; a voice named here is used as it is, any other name means the language's default speaker. |


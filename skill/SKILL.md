---
name: topslate
description: Make a finished video (pictures, a voice, music and captions) from a written script or a short brief with the `topslate` command. Use it when the user wants a video made this way. It spends the user's real money on a paid AI provider, so always show the price and ask the user before spending.
---

# Studio: a script in, a finished video out

`topslate` turns a script (a file called `video.spec.md`) into finished videos. It makes one picture and one
voice for each scene, adds music and captions, and writes the video files. Every step is saved in a project
folder, so running a command again makes only what is missing or changed.

## The one rule: spending needs the user's approval

Making pictures, voices, word timings and music costs real money (about 80 cents for a 12-scene, 73-second
video). Research costs money too.

1. **Never** pass `--approve` on your own, and never guess an amount. `--approve` means "the user said I may
   spend up to this much", so only use it with an amount the user gave you.
2. Run `topslate estimate <project>` first. It spends nothing and prints the price.
3. **Ask the user**, showing the price, and wait for their answer.
4. Only then run `topslate generate <project> --approve <dollars>`, with the amount they approved.
5. Without `--approve`, any command that would spend stops and prints the price (exit code 3). That is the
   normal first answer, not an error.
6. Never raise `--project-cap` or `--day-cap` (the program's own limits are 2 dollars a project and 5 a day)
   unless the user asks you to.

To practise or to test a flow for free, add `--stand-in` (placeholder pictures and tones) or
`--stand-in=priced` (placeholders that also show the real prices). Nothing is called and nothing is spent.

To use the person's own pictures instead of drawn ones, add `--pictures FOLDER` to `estimate`, `generate` or `run`: it is free, and each scene takes the image in that folder named for its id, its title in lower case with dashes, or its number (`2.png`, `02-hook.jpg`). A folder that does not give every scene exactly one picture stops the command before anything is spent.

To get research and the script from a text server on the person's own computer instead of Gemini (Ollama and similar), add `--text-provider local` to `research`, `estimate`, `generate` or `run`. It is free; it cannot search the web, so the research statements it returns have no sources. Other services are listed in `data/providers/openai-compatible.toml`.

The person who runs the server chooses how much you may do with `topslate mcp --level`: 0 advise (read only), 1 draft (also edit the script and render, spend nothing), 2 make (also generate, within their limits; the default). A refusal names the rule, such as `level-too-low`, and the level that would allow it; do not try again with other words, and tell the person.

To use the person's own voice recordings instead of a made voice, add `--voices FOLDER` to `estimate`, `generate` or `run`: free, one recording (`.wav`, `.mp3`, `.m4a`, `.aac`) for each scene that has narration, named like the pictures (`2.wav`, `02-hook.mp3`, or the scene's id). Each scene then lasts as long as its recording.

To show a Hindi script's captions in Roman letters (Hinglish), add `--captions hinglish` to `render` or `run`; the project remembers it, `--captions script` goes back, and a `hinglish.toml` in the project folder can fix spellings.

To make the voices or the word timings with a local model instead of the paid provider, add `--voice-provider NAME` or `--recogniser NAME` to `estimate`, `generate` or `run` (names: `topslate doctor` lists them; `stand-in-voice` and `stand-in-recogniser` need no model). It is free and the project remembers it; `default` goes back.

To make sure nothing goes to the cloud, add `--offline`: a step that would use it stops the command before anything is made and says what to use instead (own pictures, recordings or a local voice, a local recogniser, no music, a local text server).

To check a spec file before using it, run `topslate spec check FILE`: it reads the file only, spends nothing, and says what is wrong or worth looking at. The format is described in `spec/SPEC.md`, with a JSON Schema and five examples in `spec/`.

## Set-up

There is no installer yet. Build from the source folder (needs Rust and a Mac). The first command downloads
the FFmpeg source (about 11 MB) and checks it against a pinned checksum, so tell the user before running it:

```
bash tools/ffmpeg/build.sh
cargo build --release -p topslate-cli
export TOPSLATE_FFMPEG_DIR=$PWD/tools/ffmpeg/out/bin
```

The user stores their Gemini API key once, themselves, at a hidden prompt: `topslate key set gemini`. Never ask
the user to paste a key into the chat and never read, print or pass the key yourself. Check that everything is
in place with `topslate doctor`, and that the key works (free) with `topslate key test gemini`.

## The six commands

| Command | What it does | Spends money? |
|---|---|---|
| `topslate research <project>` | Researches the brief and writes a script (scenes, narration, camera moves) into the project | Yes |
| `topslate estimate <project>` | Shows what the remaining paid work would cost | No |
| `topslate generate <project>` | Makes the pictures, voices, word timings and music | Yes, only with `--approve` |
| `topslate render <project>` | Writes the finished videos from what is made | No |
| `topslate run <spec or project>` | The whole way: generate then render | Yes, only with `--approve` |
| `topslate status <project>` | Shows scenes, problems, spending and finished videos | No |

Also: `topslate new <project>` makes a project (from `--spec FILE`, or from `--title`, `--topic` and `--thesis`),
`topslate doctor` checks the set-up, `topslate key` keeps the key, and `topslate commands --json` lists every command
and option as data.

## A first video

1. `topslate new my-video.topslate --spec my-video.video.spec.md`
2. `topslate estimate my-video.topslate` and tell the user the price.
3. After the user agrees to an amount: `topslate generate my-video.topslate --approve 1.00`
4. `topslate render my-video.topslate --preset landscape-1080`
5. The videos are in `my-video.topslate/renders/`. Present sizes: `landscape-1080`, `landscape-2160`,
   `vertical-1080`, `draft-360`, `draft-360-vertical`. A video that fails its own checks is kept with the name
   ending `.failed-checks.mp4`; do not present it as finished.

## Changing the script

The script is the file `<project>/video.spec.md`. Edit it by hand; the next command reads it first. Changing
only a camera move redraws one scene and spends nothing. Rewording a line remakes that scene's picture and
voice (about 6 cents), so run `topslate estimate` after any edit and ask the user again before generating. The
project remembers the voice, language, picture size and music choices, so a retry with no options changes
nothing.

## Reading the answers

Add `--json` for one JSON value on standard output (messages go to standard error). Exit codes: 0 done, 1 it
failed, 2 a wrong command or option, 3 it would spend money that was not approved, 4 the project cannot be
rendered yet, 130 stopped. With `--json`, a failure is `{"error": {"code": "...", "message": "..."}}` and a
price answer also has `"estimate"` in millionths of a dollar.

## Limits to tell the user honestly

- Voices and captions are tested for English and Devanagari scripts (Hindi, Marathi) and eight more Indian
  scripts. The Hindi and Marathi voices were rated 2 out of 5 for pronunciation in the owner's listening test:
  say so before making a Hindi or Marathi video.
- Emoji in narration or on-screen text stop a render (no bundled font draws them).
- The strict voice check (`--voice-check block`) fails a scene whose voice does not say the script.

## Using it through MCP

`topslate mcp --root <folder of projects>` serves the same flow to an agent over MCP with seven tools. It can
reach only that folder, and a call may approve at most `--max-approve` dollars (1 dollar unless set). There is
no tool to delete, change a limit or read the key. Call `generate` without `approve_dollars` first and show the
user the price it returns.

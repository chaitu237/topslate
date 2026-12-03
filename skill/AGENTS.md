# Instructions for an agent using `topslate`

`topslate` makes a finished video from a script. These rules are for any agent that runs it for a user.

## Spending

- `topslate generate`, `topslate run` and `topslate research` spend the user's real money.
- Run `topslate estimate <project>` first. It is free and prints the price.
- Ask the user, showing the price. Wait for their answer.
- Only then pass `--approve <dollars>`, with the amount the user gave you. **Never** pass `--approve` on your own
  and never guess an amount.
- A command run without `--approve` that would spend stops and prints the price (exit code 3). That is expected.
- Do not raise `--project-cap` or `--day-cap` unless the user asks.
- Practise for free with `--stand-in` or `--stand-in=priced`: nothing is called and nothing is spent.
- To use the person's own pictures, add `--pictures FOLDER` to `estimate`, `generate` or `run`: free; one image per scene, named for its id, its title with dashes, or its number.
- To get research and the script from a text server on the person's computer (or another service listed in `data/providers/openai-compatible.toml`), add `--text-provider NAME` (`local` is the one shipped); research from it has no sources.
- The server may be limited: `topslate mcp --level 0|1|2` (advise, draft, make). A refused call says which rule refused it. Do not retry it differently; tell the person.
- Check a script file for free with `topslate spec check FILE`; the format is in `spec/SPEC.md`.

## The key

The user stores their API key themselves with `topslate key set gemini`, at a hidden prompt. Never ask for it,
read it, print it or put it in a command.

## Commands

- `topslate new <project> --spec <file>` makes a project from a spec file.
- `topslate research <project>` writes a script from the brief (spends money).
- `topslate estimate <project>` shows the price (free).
- `topslate generate <project> --approve <dollars>` makes pictures, voices and music.
- `topslate render <project> --preset landscape-1080` writes the videos (free).
- `topslate run <spec or project> --approve <dollars>` does generate and render.
- `topslate status <project>` shows the project, its problems and its spending (free).
- `topslate commands --json` lists every command and option as data. Add `--json` to any command for JSON.

## Working with a project

- The script is `<project>/video.spec.md`. Editing it by hand is allowed; run `topslate estimate` after an edit,
  because rewording a line makes new paid work.
- Finished videos are in `<project>/renders/`. A file ending `.failed-checks.mp4` failed its own checks: do not
  call it finished.
- Exit codes: 0 done, 1 failed, 2 wrong command or option, 3 needs approval, 4 cannot render yet, 130 stopped.

## Be honest about limits

Hindi and Marathi voices were rated 2 out of 5 for pronunciation: tell the user before making one. Emoji stop a
render. If something fails, say what the command printed.

## MCP

`topslate mcp --root <folder>` gives ten tools (`status`, `estimate`, `generate`, `render`, `spec_read`,
`spec_write`, `commands`, `edit`, `undo`, `redo`), limited to that folder, with at most `--max-approve` dollars per call. Call `generate`
without `approve_dollars` first and show the user the price it returns.

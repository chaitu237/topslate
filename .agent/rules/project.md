# Instructions for any agent working in this repository

This file is the same for every tool. `CLAUDE.md`, `GEMINI.md`, `GROK.md` and the files under
`.codex/`, `.gemini/`, `.grok/`, `.antigravity/` and `.agent/rules/` are exact copies of it, made by
`scripts/sync-agent-files.sh`. **Edit only `AGENTS.md`**, then run that script.

## Start of every session, in any tool

1. Run `scripts/plan.sh start`. It shows the next task, anything left in progress, and whether the
   working tree has uncommitted changes.
2. Read `docs/plan/MASTER-PLAN.md` Part 2 (the rules) and the section for that task.
3. If the tree has uncommitted changes, follow "Picking up someone else's unfinished work" below
   before doing anything else.

## The rules, in short (the plan has the full text and it is binding)

1. One task at a time, in the order of `docs/plan/PROGRESS.md`. Test first, and watch it fail for the
   right reason. Smallest change. Then `scripts/check.sh` and `scripts/golden.sh` must both pass.
   Commit. Update the ledger.
2. Never weaken a test, a spend cap, a check or a golden case to finish a task.
3. Never spend money, download anything, add a language, or do anything irreversible without the
   owner's yes written in the ledger.
4. Never touch `docs/decisions/`, `docs/research/`, `prototype/`, `spikes/`. Never push or publish.
5. Rust only, no `unsafe`. Models, prices, presets and prompts live in `data/`, never in code.
6. Never copy code from GPL, AGPL or unlicensed projects; read `THIRD_PARTY_NOTICES/README.md` first.
7. If the same fix fails twice, or the task contradicts the code, stop, write it in the ledger under
   "Questions for the owner", and end your turn.
8. One agent at a time. Do not start subagents or parallel workers unless the owner asks.
9. Say plainly what you measured, what you only read, and what is unverified.

## Nothing important lives outside this repository

Do not rely on any tool's private memory, chat history, skills or plugins. Everything the next agent
needs must be in the repository: the plan, the ledger, the code, the tests, the docs. If you learned
something the next agent needs, write it in the ledger (a `Ruling:` or a note under the task).

## End of every session, and whenever you may be cut off

You can lose your session at any moment (usage limit, crash, the owner switching tools). So:

- **Commit often.** Every time the tests for the step you are on pass, commit.
- **Before any long step**, write under "In progress" in `docs/plan/PROGRESS.md`: the task, what is
  done, what is next, and the exact command you were about to run. Commit that note.
- **At the end**, the tree must be clean (`git status` shows nothing of yours), the ledger must say
  where things stand, and "In progress" must say "Nothing" or describe exactly what is left.
- Sign the ledger line with the tool and model you are (for example `Codex / gpt-x`, `Gemini CLI`,
  `Claude Code / Sonnet`). **Commits carry no AI trailer** (no `Co-Authored-By` naming a tool or
  model; the owner's ruling of 2026-12-03, so that only the owner is listed as a contributor). The
  ledger line is where the tool and model are named.

## Picking up someone else's unfinished work

1. Read "In progress" in the ledger and the last five commits (`git log --oneline -5`).
2. If the tree is clean: continue from the "In progress" note, or from `scripts/plan.sh next`.
3. If the tree has uncommitted changes:
   - Run `git diff --stat` and read the diff.
   - Run `scripts/check.sh`. If it passes and the change clearly belongs to the task in progress,
     continue from it.
   - If it fails or you cannot tell what it was for, **do not delete it**. Save it with
     `git stash push -u -m "unfinished <task> found by <you> on <date>"`, note the stash in the
     ledger, and redo the step from the last commit.
4. Never rewrite history, never force anything, never discard another agent's commits.

## Set-up

`export TOPSLATE_FFMPEG_DIR=$PWD/tools/ffmpeg/out/bin`. Tools needed: Rust (see `rust-toolchain.toml`),
`cargo-deny`, `python3`, `bash`. The owner is not a programmer: explain results in plain words.

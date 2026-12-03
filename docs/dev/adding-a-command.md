# Adding a command

For: a developer adding a command to the `topslate` program. A command is defined once and everything
else is made from it: the help text, `topslate commands --json`, the command reference, the tools an
agent is given, and the policy's answer.

1. **Define it** in `crates/topslate-cli/src/args.rs` (a variant of `Command`, with a doc comment: it
   becomes the help) and write its handler in `crates/topslate-cli/src/commands/`, called from
   `dispatch` in `commands/mod.rs`. Give every option a doc comment too.
2. **Declare what it does** in the table in `crates/topslate-policy/src/registry.rs`, by the name it is
   typed with (`generate`, `key set`). One entry; choose the narrowest honest one:
   - `Effects::reads()` only looks; `Effects::writes()` changes files; `Effects::spends(Spend::Unknown)`
     can cost money (it needs level 2 and a person's approval); `Effects::nothing()` does nothing to
     anything.
   - A command that changes a key, a limit, a level or a folder the program may use sets
     `changes_limits`: an agent is never allowed to run it.
   - A command that publishes is not possible yet (Phase J).
3. **Tests that tell you if you forgot** (they exist; you add no test for this): `crates/topslate-cli/tests/effects.rs`
   fails when a runnable command has no entry, when an entry names a command that is gone, and when a
   tool names an option its command does not have. `crates/topslate-cli/tests/docs.rs` fails until
   `docs/guide/commands.md` is regenerated: `UPDATE_DOCS=1 cargo test -p topslate-cli --test docs`.
4. **Write the tests for the behaviour** first, as for any task, with stand-in providers so nothing is spent.
5. **If an agent should be able to use it**, it needs a tool: add a variant to `Tool` in
   `crates/topslate-mcp/src/call.rs` (its name must equal the command's), list its arguments in
   `allowed`, and write its schema in `server.rs`. Its effects come from the table; its description
   ends with them. Think first about whether it should be a tool at all: there is no tool that
   deletes, researches, creates a project, changes a limit or touches a key, on purpose.
6. If `skill/SKILL.md` or `skill/AGENTS.md` name the command or an option, `crates/topslate-cli/tests/skill.rs`
   checks the names exist.
7. Run `scripts/check.sh` and `scripts/golden.sh`.

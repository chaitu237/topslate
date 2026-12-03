# Adding a provider

This is the recipe used for the first two additions after Gemini: pictures from a folder
(`crates/topslate-providers/src/own.rs`, task C6a) and text from any OpenAI-compatible service
(`crates/topslate-providers/src/openai.rs`, task C6b). Follow the same order. Each step says what to
write first, because a test is written and seen to fail before the code that makes it pass.

## 1. Decide which capabilities it provides

`crates/topslate-providers/src/types.rs` has one trait for each thing a provider can do:
`ImageGenerator`, `SpeechSynthesizer`, `Transcriber`, `MusicGenerator`, `Researcher`,
`TextGenerator`. A set of them is a `Providers` value. A new provider rarely does all six, so it
builds a value that **replaces only what it does** and keeps the rest from the provider underneath:

- `own_pictures(base, folder, scenes)` replaces `image` and `models.image`.
- `OpenAiCompatible::apply(base)` replaces `researcher`, `text`, `models.research` and `models.text`.

Leave `Providers::name` alone. Jobs are identified by provider name, model name and request, so
changing the name would make everything already paid for count as new.

Say in the module's first lines what the provider cannot do. The OpenAI protocol has no web search,
so its research has no sources; the program already shows a statement with no source as unsourced,
and the command prints a note.

## 2. Put what changes in `data/`, not in code

Addresses, model names, prices, limits and how much a model writes belong in a file under
`data/providers/`, read by a parser in `crates/topslate-data`. Write the parser's tests first:

- the file shipped with the program loads, and says what you expect;
- each way a person could get it wrong is refused with the reason (a negative price, a duplicate, an
  address that would send a key to a surprising place).

`data/providers/openai-compatible.toml` and `crates/topslate-data/src/compatible.rs` are the example.
Only `https` addresses are allowed, except a server on this computer (`localhost`, `127.0.0.1`,
`[::1]`); an address may not carry a name and password. A price is written as text so it is read
exactly, and a service on the internet needs a `key_name`. Never write a price you have not read
from the service's own page; put the date in `read_on`. An estimate must never be below what a call
costs (rule GS1), so round up and use the higher price where a rise is announced.

## 3. Write the contract tests with recorded fixtures, then the adapter

`crates/topslate-providers/tests/openai_compatible.rs` is the model. It runs the adapter against a
local fake server (`wiremock`) that replays answers from `tests/fixtures/<provider>/`. It never
touches the network. Cover, at least:

- the request that is sent (path, headers, body) and the answer that is understood, with the cost
  worked out by hand from the fixture's token counts;
- no key means no key header; a key is never in an error message;
- every error the service documents, mapped to a `ProviderError` (`Auth`, `RateLimited` with its
  wait, `Rejected` for a refusal or used-up quota, `BadRequest`, `ServerBusy`, ...) and whether it
  is worth trying again (`retryable`);
- an answer cut off, empty, refused, not JSON, a web page, or not fitting the schema;
- a redirect is **not** followed, and a dead server is a network error;
- the estimate is never below the cost;
- applying the provider changes only the capabilities it provides.

Say in `tests/fixtures/<provider>/README.md` whether the fixtures were recorded from the real
service or written by hand from its documentation. Record real ones when you can, and keep the
tests unchanged.

Rules the adapter follows (copy them): one host, taken from the data file; redirects off; the key in
a header, registered with a `Redactor`, never in a URL or a log; a size limit on the answer; strict
parsing of structured answers (an answer that is not exactly the JSON asked for is an error, not
repaired); the cost taken from the token counts the service reports, and from the estimate when it
reports none.

## 4. Let the person choose it

Add an option to `Provider` or `Make` in `crates/topslate-cli/src/args.rs`, and build the providers
in `engine_with` in `crates/topslate-cli/src/commands/mod.rs`. Then:

- Refuse an unknown name with the list of known ones (usage error, exit code 2).
- Start-of-run model checks (`commands/models.rs`) must not stop a run for a model the person is not
  using: see the `own_pictures` and `text_elsewhere` flags.
- If a key is needed, it comes from the Keychain only; the command-line tool never reads one from an
  argument, a file or an environment variable.
- Write an end-to-end test in `crates/topslate-cli/tests/e2e.rs` with a stand-in for everything
  else (`--stand-in`), so nothing is spent.
- `topslate commands --json` is built from the option definitions, so the new option appears there by
  itself. If `skill/SKILL.md` and `skill/AGENTS.md` name it, `crates/topslate-cli/tests/skill.rs`
  checks the name exists.

## 5. Check and record

`scripts/check.sh` and `scripts/golden.sh` must both pass. In `docs/plan/PROGRESS.md` say what was
measured, what was only read from documentation, and what was never run against the real service.

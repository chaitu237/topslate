# Anthropic: what the agent's client sends and reads

- **Read on:** 2026-11-14, from `platform.claude.com/docs/en`: `agents-and-tools/tool-use/handle-tool-calls`, `how-tool-use-works`, `define-tools`, `api/messages/create`, `api/models/list`, `api/errors`, `api/versioning`, `about-claude/pricing`, `models/overview`.
- **Status:** written from those pages; **not run live**. Fixtures are hand-written (`crates/topslate-agent/tests/fixtures/anthropic/README.md`).
- Code: `crates/topslate-providers/src/anthropic.rs` (the HTTP, the key, the errors), `crates/topslate-agent/src/anthropic.rs` (the conversation). Data: `data/providers/anthropic.toml`.

## Request

`POST https://api.anthropic.com/v1/messages`. Headers: `x-api-key: <key>` (the key page examples for tools and errors use this; the endpoint reference page shows `Authorization: Bearer` instead, so the client uses the first and a live call must confirm), `anthropic-version: 2026-10-21` (the versioning page says the header is required; the date is the newest listed; `2023-06-01` is the old one), `content-type: application/json`. Body: `model`, `max_tokens` (required; 8192 here, since thinking counts against it), `stream: false`, `system` (a string), `messages` (alternating `user` and `assistant`), `tools: [{name, description, input_schema}]`.

## Tool use

- A tool call comes back as a `tool_use` content block (`id`, `name`, `input` an object) and `stop_reason: "tool_use"`. Words come in `text` blocks.
- The answer goes back as a `user` message of `tool_result` blocks (`tool_use_id`, `content`, optional `is_error`). **All the results of one turn go in one user message, the results first**; nothing may sit between the assistant's turn and the results.
- With thinking (always on for the newer models), `thinking` and `redacted_thinking` blocks must be sent back **exactly as received** or the API answers 400. The client keeps the assistant's whole `content` array and returns it unchanged.
- Other `stop_reason`s: `end_turn` (done), `max_tokens` (cut off), `refusal` (with `stop_details.explanation`), `pause_turn` (a long turn paused; the client does not continue it yet and reports it).
- Usage: `usage.input_tokens`, `usage.output_tokens`. No prompt caching is used.

## Errors

`{"type": "error", "error": {"type", "message"}, "request_id"}`. 400 `invalid_request_error`, 413 `request_too_large`, 404 `not_found_error`: the request (not retried). 401 `authentication_error` and 403 `permission_error`: the key (not retried). 402 `billing_error`. 429 `rate_limit_error` (`retry-after` honoured when present). 409, 500 `api_error`, 504 `timeout_error`, 529 `overloaded_error`: the service (retried). The pages say a streaming error can arrive after a 200; the client does not stream.

## Models and prices (per million tokens, read 2026-11-14)

`claude-sonnet-5-5` $2 in, $10 out (the first, so the default); `claude-haiku-5-5` $0.10 and $0.50 for prompts up to 100,000 tokens and $0.50 and $2.50 above (the higher is used); `claude-opus-5-5` $4 and $20. `GET /v1/models` (free, paged with `after_id`) lists what a key can use; `topslate key test anthropic` uses it.

## Not known, to settle with one live call

Whether `x-api-key` and `Authorization: Bearer` both work; that the `2026-10-21` version accepts the request exactly as written; the real shape of a `thinking` block (kept opaque); whether the answer to a refused request is a 200 with `stop_reason: "refusal"` or an HTTP error (both are handled).

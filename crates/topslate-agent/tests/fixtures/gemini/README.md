Written by hand from Google's function-calling page for the Interactions API
(`ai.google.dev/gemini-api/docs/interactions/function-calling`, read 2026-11-14): a request's `input`
is a list of steps (`user_input`, the model's own steps exactly as received, `function_result`), the
tools are `{"type": "function", "name", "description", "parameters"}`, and a call comes back as a
`function_call` step with `id`, `name` and `arguments`. NOT recorded from a live call.

What the page does NOT show, and these files therefore guess: the exact shape of a `thought` step
(the adapter treats every step it did not write as opaque and sends it back unchanged, which the
page says to do); the `status` of an interaction that ends in a function call (the adapter accepts
`completed` and `requires_action`, and any status when a `function_call` step is present); and
whether a refused call is an HTTP error or a 200 with `status: "failed"` (both are handled). A
recording from a live call should replace these files.

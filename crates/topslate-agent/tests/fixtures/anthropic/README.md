Written by hand from Anthropic's "Handle tool calls" and "Create a message" pages (platform.claude.com,
read 2026-11-14): an assistant message is a list of content blocks (`text`, `tool_use` with `id`,
`name`, `input`, and, with thinking, `thinking` blocks with a `signature` that must be sent back
unchanged); `stop_reason` is `tool_use`, `end_turn`, `max_tokens`, `refusal` or `pause_turn`;
tool answers go back in ONE user message whose first blocks are the `tool_result` blocks. NOT recorded
from a live call. A recording from a real one should replace these files.

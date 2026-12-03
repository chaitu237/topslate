Written by hand in the shape the OpenAI "chat completions" reference documents for tool calling
(`choices[0].message.tool_calls[].function.{name, arguments}` with `arguments` a JSON string,
`finish_reason: "tool_calls"`, `usage`). NOT recorded from a live server: no cloud service has been
paid for and no local server was installed when they were made. Servers differ in details (some
return `arguments` as an object, some omit `id`); the adapter's tests cover the documented shape and
a few such variations, and a recording from a real server should replace these.

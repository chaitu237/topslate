# Security

TopSlate runs AI providers with your own keys and can spend your money, so security reports matter.

## Reporting a problem

Please **do not open a public issue** for a security problem. Use GitHub's private reporting
instead: on the repository page, open **Security → Report a vulnerability**. Say what you found, how
to make it happen, and what it could lead to (for example: a key shown in a log, money spent without
a typed approval, a file read outside the folders an agent was given).

You will get an answer as soon as the maintainer can; this is a one-person project, so there is no
fixed time.

## What is in scope

- Keys or other secrets reaching a log, an error message, a file or the network.
- Spending without the price shown and an amount typed, or past a project or daily limit.
- An agent (through `topslate mcp` or `topslate chat`) reaching folders, commands or spending it was
  not given.
- A crafted script, project or media file that makes the program run code or write outside the
  project.

What is already known and accepted is written in the
[threat model](docs/process/threat-model.md); read it first.

## Supported versions

Nothing is released yet. Only the `main` branch is looked at.

#!/usr/bin/env bash
# Copies AGENTS.md to the file names other agent tools look for, so every tool reads the same rules.
#   scripts/sync-agent-files.sh          write the copies
#   scripts/sync-agent-files.sh --check  fail if a copy differs from AGENTS.md
set -euo pipefail
cd "$(dirname "$0")/.."
COPIES="CLAUDE.md GEMINI.md GROK.md .codex/AGENTS.md .gemini/GEMINI.md .grok/GROK.md .antigravity/AGENTS.md .agent/rules/project.md"
for copy in $COPIES; do
    if [ "${1:-}" = "--check" ]; then
        cmp -s AGENTS.md "$copy" || { echo "$copy differs from AGENTS.md. Edit AGENTS.md, then run scripts/sync-agent-files.sh" >&2; exit 1; }
    else
        mkdir -p "$(dirname "$copy")"
        cp AGENTS.md "$copy"
    fi
done
[ "${1:-}" = "--check" ] && echo "Agent instruction files are in sync." || echo "Copied AGENTS.md to: $COPIES"

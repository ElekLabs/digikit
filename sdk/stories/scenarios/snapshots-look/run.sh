#!/bin/sh
# PROTOTYPE: render the stories, then the sheets
cd "$(dirname "$0")/../../../.." || exit 1
log=$(mktemp)
node packages/dkstories/cli/stories.mjs update >"$log" 2>&1 || { grep -vE ' pass$' "$log" | tail -40; exit 1; }
grep -E 'snapshots-.*(clipped|fail)|error' "$log" | head -40
rm -f "$log"
uv run python sdk/stories/scenarios/snapshots-look/sheets.py

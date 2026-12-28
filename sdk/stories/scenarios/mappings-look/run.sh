#!/bin/sh
# PROTOTYPE: render the stories, then the sheets
cd "$(dirname "$0")/../../../.." || exit 1
node packages/dkstories/cli/stories.mjs update 2>&1 | grep -vE ' pass$'
uv run python sdk/stories/scenarios/mappings-look/sheets.py

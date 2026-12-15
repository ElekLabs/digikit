#!/usr/bin/env bash
# The tag of the toolchain image: a hash of the pins and every file of the recipe (tools/ci/toolchain.Dockerfile). Used by
# .github/workflows/toolchain-image.yml (builds it) and .github/workflows/ci.yml (runs the object build in it).
#   tools/ci/toolchain-tag.sh          prints the 16-hex-digit tag
#   tools/ci/toolchain-tag.sh --files  prints the files it hashes (a pull request that changes one needs a new image)
set -euo pipefail
cd "$(dirname "$0")/../.."
files=(
  tools/ci/toolchain.Dockerfile
  tools/ci/toolchain.Dockerfile.dockerignore
  tools/ci/prune-toolchains.sh
  tools/ci/TOOLCHAIN-SOURCES.md
  tools/ci/toolchain-tag.sh
  tools/__init__.py
  tools/patchkit/__init__.py
  tools/patchkit/pk_toolchains.py
  tools/patchkit/toolchain/*
)
if [ "${1:-}" = "--files" ]; then printf '%s\n' "${files[@]}"; exit 0; fi
sum() { if command -v sha256sum >/dev/null; then sha256sum; else shasum -a 256; fi; }
# names and contents, in a fixed order, so a rename changes the tag too
for f in "${files[@]}"; do printf '%s\n' "$f"; cat "$f"; done | sum | cut -c1-16

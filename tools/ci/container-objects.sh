#!/usr/bin/env bash
# The CI object build inside the toolchain image (tools/ci/toolchain.Dockerfile): the project's Rust, Node and pnpm through mise and the
# glyph renderer's packages (the source hash of a part with glyphs reads the rendered glyph data), then
# tools/nx/ci-objects.mjs, which finds the m68k GCC, the nightly and codegen-gcc in the image ($DIGI_CI_CACHE/tools) and builds every core
# object with DIGI_OBJECT_STORE=off. Run from the checkout (CI) or from tools/ci/local-objects.sh (a local container). Extra arguments go to
# ci-objects.mjs.
set -euo pipefail
cd "$(dirname "$0")/../.."
export DIGI_CI_CACHE="${DIGI_CI_CACHE:-/opt/digikit/out}"
mise trust -q mise.toml
mise install rust node pnpm
eval "$(mise env -s bash 2>/dev/null | grep -E '^export (PATH|CARGO|RUSTUP)' || true)"
pnpm install --frozen-lockfile --ignore-scripts --filter @digi/dkglyph
exec node tools/nx/ci-objects.mjs "$@"

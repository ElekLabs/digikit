#!/usr/bin/env bash
# The CI object build inside the toolchain image (tools/ci/toolchain.Dockerfile): the project's Rust and Node through mise, then
# tools/nx/ci-objects.mjs, which finds the m68k GCC, the nightly and codegen-gcc in the image ($DIGI_CI_CACHE/tools) and builds every core
# object with DIGI_OBJECT_STORE=off. Run from the checkout (CI) or from tools/ci/local-objects.sh (a local container). Extra arguments go to
# ci-objects.mjs. The build fails when a sidecar the sources produce differs from the committed one.
set -euo pipefail
cd "$(dirname "$0")/../.."
export DIGI_CI_CACHE="${DIGI_CI_CACHE:-/opt/digikit/out}"
mise trust -q mise.toml
mise install rust node
eval "$(mise env -s bash 2>/dev/null | grep -E '^export (PATH|CARGO|RUSTUP)' || true)"
exec node tools/nx/ci-objects.mjs "$@"

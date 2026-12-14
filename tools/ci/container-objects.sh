#!/usr/bin/env bash
# Inside the container of tools/ci/local-objects.sh (also what a Linux runner can run): the packages and tools the Pages workflow
# installs (apt list of .github/workflows/pages.yml, mise rust and node, uv), then tools/nx/ci-objects.mjs in /work.
# Expects /work (the checkout) and /cache (DIGI_CI_CACHE and the tool homes).
set -euo pipefail
export DEBIAN_FRONTEND=noninteractive
if ! command -v gcc >/dev/null || ! command -v flex >/dev/null; then
  apt-get update -qq
  apt-get install -y -qq libgmp-dev libmpfr-dev libmpc-dev libisl-dev libzstd-dev libasound2-dev pkg-config flex bison texinfo clang make xz-utils \
    build-essential curl ca-certificates git python3 unzip
fi
export MISE_DATA_DIR=/cache/mise CARGO_HOME=/cache/cargo RUSTUP_HOME=/cache/rustup DIGI_CI_CACHE=/cache/digikit
export PATH="/cache/bin:$MISE_DATA_DIR/shims:$CARGO_HOME/bin:$PATH"
mkdir -p /cache/bin
[ -x /cache/bin/mise ] || curl -fsSL https://mise.run | MISE_INSTALL_PATH=/cache/bin/mise sh
[ -x /cache/bin/uv ] || curl -fsSL https://astral.sh/uv/install.sh | UV_INSTALL_DIR=/cache/bin UV_NO_MODIFY_PATH=1 sh
cd /work
mise trust -q mise.toml
mise install rust node
eval "$(mise env -s bash 2>/dev/null | grep -E '^export (PATH|CARGO|RUSTUP)' || true)"
exec node tools/nx/ci-objects.mjs "$@"

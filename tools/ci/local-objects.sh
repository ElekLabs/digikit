#!/usr/bin/env bash
# Runs the CI object build (tools/nx/ci-objects.mjs) in the toolchain image, on the GitHub runner's platform, from the committed HEAD
# (git archive: uncommitted edits are not built). Holds a heavy slot. Build the image first (tools/ci/toolchain.Dockerfile header) or pull it.
#
#   tools/ci/local-objects.sh [OUTDIR]     OUTDIR (default out/ci-objects/linux) gets manifest.json and the built objects
#   DIGI_CI_IMAGE=digikit-toolchain:local  the image (default: that local build)    DIGI_CI_PLATFORM=linux/amd64
set -euo pipefail
cd "$(dirname "$0")/../.."
out="${1:-out/ci-objects/linux}"
mkdir -p "$out"
out="$(cd "$out" && pwd)"
git archive HEAD -o "$out/src.tar"
exec uv run python -m tools.devtools.benchlock run --heavy --label ci-objects -- \
  docker run --rm --platform "${DIGI_CI_PLATFORM:-linux/amd64}" \
    -v "$out:/out" \
    "${DIGI_CI_IMAGE:-digikit-toolchain:local}" bash -c '
      set -euo pipefail
      rm -rf /work && mkdir /work && tar -x -C /work -f /out/src.tar
      status=0
      bash /work/tools/ci/container-objects.sh --manifest /out/manifest.json || status=$?
      # the objects next to the manifest, for the comparison
      (cd /work && find runtime services -path "*/build/*.dko.json" | tar -c -T -) | tar -x -C /out
      exit $status'

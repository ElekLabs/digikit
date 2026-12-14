#!/usr/bin/env bash
# Runs the CI object build (tools/nx/ci-objects.mjs) in a Linux container of the GitHub runner's platform, from the committed HEAD
# (git archive: uncommitted edits are not built). Named volumes stand in for actions/cache; the build holds a heavy slot.
#
#   tools/ci/local-objects.sh [OUTDIR]     OUTDIR (default out/ci-objects/linux) gets manifest.json and the built objects
#   DIGI_CI_CACHE_VOLUME=name              the cache volume (default digikit-ci-cache); `docker volume rm` it for a cold run
#   DIGI_CI_IMAGE=ubuntu:24.04  DIGI_CI_PLATFORM=linux/amd64
set -euo pipefail
cd "$(dirname "$0")/../.."
out="${1:-out/ci-objects/linux}"
mkdir -p "$out"
out="$(cd "$out" && pwd)"
vol="${DIGI_CI_CACHE_VOLUME:-digikit-ci-cache}"
git archive HEAD -o "$out/src.tar"
exec uv run python -m tools.devtools.benchlock run --heavy --label ci-objects -- \
  docker run --rm --platform "${DIGI_CI_PLATFORM:-linux/amd64}" \
    -v "$vol:/cache" -v "$out:/out" \
    "${DIGI_CI_IMAGE:-ubuntu:24.04}" bash -c '
      set -euo pipefail
      rm -rf /work && mkdir /work && tar -x -C /work -f /out/src.tar
      status=0
      bash /work/tools/ci/container-objects.sh --manifest /out/manifest.json || status=$?
      # the objects next to the manifest, for the comparison
      (cd /work && find runtime services -path "*/build/*.dko.json" | tar -c -T -) | tar -x -C /out
      exit $status'

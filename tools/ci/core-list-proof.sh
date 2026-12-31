#!/bin/sh
# Proof that no version word is part of a core's name or of the hash of its inputs: build the runtime's objects once as another release (another
# version and service ABI) and check the core list again. It passes only if nothing outside the core's identity record changed. Needs the built
# objects and the ColdFire toolchain; with the stock files in firmware/ it proves the names too, else the inputs only. Run it from a tree whose
# `core-list check` passes. It edits two generated files and restores them.
set -eu
cd "$(dirname "$0")/../.."
version=runtime/core/sdk/src/gen_sdk/shared/runtime_version.rs
abi=runtime/core/abi/src/gen_svc_abi.rs
list="${PATCHKIT_TOOLS:-dist/patchkit-tools/patchkit-tools} --root . core-list"
build="${PATCHKIT:-dist/patchkit/patchkit} --root . build --tree runtime"

$list check
saved=$(mktemp -d)
cp "$version" "$saved/version.rs"
cp "$abi" "$saved/abi.rs"
restore() {
  cp "$saved/version.rs" "$version"
  cp "$saved/abi.rs" "$abi"
  rm -rf "$saved"
  $build >/dev/null
}
trap restore EXIT

# words that no real build has, each byte different from today's
sed -i.bak -e 's/\(RUNTIME_VERSION: u32 = \)0x[0-9a-f]*/\10x7a6b5c/' "$version"
sed -i.bak 's/\(FILES_HASH: u32 = \)0x[0-9a-f]*/\10x5ca1ab1e/' "$abi"
rm -f "$version.bak" "$abi.bak"
grep -q 0x7a6b5c "$version" && grep -q 0x5ca1ab1e "$abi"
$build
$list check
echo "core-list-proof: the version and the service ABI are only in the identity record"

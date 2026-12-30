#!/bin/sh
# Proof that the flash floor's hash holds no version word: build the runtime's objects once as another release (another version, core revision and service ABI)
# and check the floor again. It passes only if nothing outside the core's identity record changed. Needs the built objects and the ColdFire
# toolchain; run it from a tree whose `flash-floor check` passes. It edits two generated files and restores them.
set -eu
cd "$(dirname "$0")/../.."
version=runtime/core/sdk/src/gen_sdk/shared/runtime_version.rs
abi=runtime/core/abi/src/gen_svc_abi.rs
floor="${PATCHKIT_TOOLS:-dist/patchkit-tools/patchkit-tools} --root . flash-floor"
build="${PATCHKIT:-dist/patchkit/patchkit} --root . build --tree runtime"

$floor check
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
sed -i.bak -e 's/\(RUNTIME_VERSION: u32 = \)0x[0-9a-f]*/\10x7a6b5c/' -e 's/\(CORE_REVISION: u32 = \)[0-9]*/\1305419896/' "$version"
sed -i.bak 's/\(FILES_HASH: u32 = \)0x[0-9a-f]*/\10x5ca1ab1e/' "$abi"
rm -f "$version.bak" "$abi.bak"
grep -q 0x7a6b5c "$version" && grep -q 0x5ca1ab1e "$abi"
$build
$floor check
echo "flash-floor-proof: the version, the revision and the service ABI are only in the identity record"

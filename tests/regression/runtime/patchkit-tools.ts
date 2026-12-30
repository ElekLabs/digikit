// A test that imports this file runs patchkit-tools (the host commands that only read, `store dump`): its Nx key follows the patchkit-tools binary
// (tools/nx/device-test-keys.mjs, PATCHKIT_TOOLS_LIVE), not the patchkit key. A command that shapes device bytes is `patchkit`, from patchkit.ts.
export { patchkitTools } from './patchkit-exec.ts';

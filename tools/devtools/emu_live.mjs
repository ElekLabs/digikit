#!/usr/bin/env node
// A free-running daemon with the digikit runtime, for live checks of the desktop pages (tools/devtools/memory_live.mjs, ui/preview/live.vite.config.ts)
// and as the target of the bench tools (upload_bench.mjs):
//
//     node tools/devtools/emu_live.mjs --device dn2 --run-dir DIR
//
// Starts the device's `digi-emud` (`DIGI_EMUD_<DEV>`, else dist/daemons.json) on the stock image with the runtime patched in, runs it free, prints one JSON
// line `{"pid", "socket", "device"}` and waits. The daemon ends with this process (Ctrl-C, SIGTERM, or this process being killed). The caller gives the
// run directory (`DIR/run` holds the daemon's); nothing is written elsewhere. The code is packages/test-support/src/dev/live.ts.
import { liveMain } from '../../packages/test-support/src/dev/live.ts';

process.exit(await liveMain(process.argv.slice(2)));

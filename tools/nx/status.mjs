// What the machine is doing for Nx test runs: runs, emulator slots, waiters, locks, other load, leftovers.
//   node tools/nx/status.mjs [--watch] [--json] [--serve [--port N]]      (mise run status)
// --serve starts the live dashboard on 127.0.0.1 (a free port of 4700-4799 unless --port). No flag prints one snapshot; --watch redraws every 2 s; --json prints the snapshot object. Read-only: it kills nothing
// and deletes nothing. Docs: docs/TESTING.md "Machine status".
import { realpathSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { render } from './status/render.mjs';
import { takeSnapshot } from './status/snapshot.mjs';
import { collectDeps } from './status/system.mjs';

export { takeSnapshot };

const main = async () => {
  const args = process.argv.slice(2);
  const once = async () => takeSnapshot(await collectDeps());
  if (args.includes('--serve')) {
    const at = args.indexOf('--port');
    const port = at >= 0 ? Number(args[at + 1]) : undefined;
    if (at >= 0 && !(Number.isInteger(port) && port > 0 && port < 65536)) throw new Error('--port needs a port number');
    const { startServe } = await import('./status/serve.mjs');
    await startServe({ port });
    return;
  }
  if (args.includes('--json')) {
    console.log(JSON.stringify(await once(), null, 2));
    return;
  }
  if (!args.includes('--watch')) {
    console.log(render(await once()));
    return;
  }
  for (;;) {
    const text = render(await once());
    process.stdout.write(`\x1b[H\x1b[2J${text}\n`);
    await new Promise((resolve) => setTimeout(resolve, 2000));
  }
};

if (process.argv[1] && realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) await main();

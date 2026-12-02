// Starts another copy of emu-slot.mjs for the redirect in emu-slot.mjs:
//
//   node emu-slot-loader.mjs <path of the copy> -- <command...>
//
// Exit 211 means the copy could not be started: it does not parse or import, or it exports no `main`. This loader never
// runs the wrapped command before that point, so the caller may run its own copy instead. Any other exit is the copy's
// own (a failing wrapped command included) and is passed on unchanged. The code is EXIT_NOT_STARTED in emu-slot.mjs.
import { pathToFileURL } from 'node:url';

const NOT_STARTED = 211;
const [, , copy] = process.argv;
process.argv.splice(2, 1); // the copy sees `-- <command...>` as its own arguments
let run;
try {
  run = (await import(pathToFileURL(copy).href)).main;
  if (typeof run !== 'function') throw new Error(`${copy} exports no main`);
} catch (error) {
  console.error(`emu-slot: ${error?.message ?? error}`);
  process.exit(NOT_STARTED);
}
await run();

// Starts another copy of emu-slot.mjs for the redirect in emu-slot.mjs:
//
//   node emu-slot-loader.mjs <main copy> <own copy> -- <command...>
//
// The main copy is imported and its `main` called. When it does not parse or import, or exports no `main`, the own copy is
// used instead. The choice is made here, in one process, before anything spawns the wrapped command: its exit status is
// the process's own and is never read as a signal about the copy.
import fs from 'node:fs';
import { fileURLToPath, pathToFileURL } from 'node:url';

// The `main` of the first copy that loads. `load` imports a file URL (a parameter for tests).
export const loadMain = async (copies, load = (url) => import(url), log = (line) => console.error(line)) => {
  for (const [i, copy] of copies.entries()) {
    try {
      const { main } = await load(pathToFileURL(copy).href);
      if (typeof main !== 'function') throw new Error('exports no main');
      return main;
    } catch (error) {
      if (i === copies.length - 1) throw error;
      log(`emu-slot: ${copy} did not load (${error?.message ?? error}); using ${copies[i + 1]}`);
    }
  }
  throw new Error('no emu-slot copy given');
};

if (process.argv[1] && fs.realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const [, , mainCopy, ownCopy] = process.argv;
  process.argv.splice(2, 2); // the copy sees `-- <command...>` as its own arguments
  const run = await loadMain([mainCopy, ownCopy]);
  await run();
}

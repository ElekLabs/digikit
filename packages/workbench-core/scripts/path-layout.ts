// Writes where the signal path of every device and source of sound stands (src/path/gen/places.json).
//
//   node packages/workbench-core/scripts/path-layout.ts          write the file
//   node packages/workbench-core/scripts/path-layout.ts --check  fail when it is stale (Nx target
//   @digi/workbench-core:check-generated)
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';
import { topologies } from '@digi/devices/topology';
import type { ELK, ELKConstructorArguments } from 'elkjs/lib/elk-api.js';
import bundled from 'elkjs/lib/elk.bundled.js';
import { graphOf } from '../src/path/graph.ts';
import { layOut, type Places } from '../src/path/layout.ts';
import { picturesOf } from '../src/path/sources.ts';

const out = join(dirname(fileURLToPath(import.meta.url)), '../src/path/gen/places.json');
// its types give the module, not the constructor that Node's default import is
const Elk = bundled as unknown as new (args?: ELKConstructorArguments) => ELK;
const elk = new Elk();
const places: Record<string, Record<string, Places>> = {};
for (const [stem, topology] of Object.entries(topologies))
  for (const picture of picturesOf(topology))
    (places[stem] ??= {})[picture] = await layOut(graphOf(topology, picture), elk);

/** A point and a box on one line each. */
const text = `${JSON.stringify(places, null, 2).replace(/\[[\d.,\s-]+\]/g, (list) => list.replace(/\s+/g, ''))}\n`;

if (!process.argv.includes('--check')) {
  mkdirSync(dirname(out), { recursive: true });
  writeFileSync(out, text);
} else if (!existsSync(out) || readFileSync(out, 'utf8') !== text) {
  console.error(`${relative(process.cwd(), out)} is stale: run node packages/workbench-core/scripts/path-layout.ts`);
  process.exit(1);
}

// Names for the code addresses of `wb log crash --image X.syx [--module M.dkm]`: the maps `patchkit patch` and `patchkit module` write beside
// the image and the modules, and the load table read from the running image through PEEK (`createLogNames`, packages/dk-session, the code of
// the desktop's Log drawer). docs/ADDRMAP.md.
import { createHash } from 'node:crypto';
import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { createLogNames } from '../../packages/dk-session/src/log-names.ts';
import { loadProf } from './wb_prof.mjs';

const beside = (file, suffix) => file.replace(/\.[^./\\]*$/, '') + suffix;

/** The addresses of the runtime symbols of a patch plan by name: the plan keys them `module:NAME`. A name with two addresses is left out. */
export function planSymbols(plan) {
  const found = new Map();
  for (const [key, address] of Object.entries(plan.symbols)) {
    const name = key.slice(key.lastIndexOf(':') + 1);
    found.set(name, found.has(name) && found.get(name) !== address ? undefined : address);
  }
  return Object.fromEntries([...found].filter(([, address]) => address !== undefined));
}

/** The resolver of the running image, or throws with the reason there is none. */
export async function namesFor(session, { image, modules = [], root, fail, note }) {
  const shipFile = beside(image, '.addrmap.json');
  if (!existsSync(shipFile)) throw new Error(`${shipFile}: no address map beside the image (patchkit patch writes it)`);
  const ship = readFileSync(shipFile, 'utf8');
  const { key } = JSON.parse(ship);
  if (key.output_sha256 && key.output_sha256 !== createHash('sha256').update(readFileSync(image)).digest('hex'))
    throw new Error(`${shipFile} is stale: it belongs to another build of ${path.basename(image)}`);
  const plan = JSON.parse(readFileSync(beside(image, '.plan.json'), 'utf8'));
  const maps = modules.map((module) => {
    const file = beside(module, '.addrmap.json');
    if (!existsSync(file)) throw new Error(`${file}: no address map beside the module`);
    return readFileSync(file, 'utf8');
  });
  // the firmware's own names are in the dev map, made by the analysis tools
  const firmware = path.join(root, 'out/addrmap', `${key.device}-${key.firmware}.dev.json`);
  const names = createLogNames({
    prof: () => loadProf(root, fail),
    ship: async () => ({ ship, symbols: planSymbols(plan) }),
    moduleMaps: async () => maps,
    firmwareMaps: async () => {
      if (existsSync(firmware)) return [JSON.parse(readFileSync(firmware, 'utf8'))];
      note(
        `no firmware names: ${firmware} is missing (uv run python -m tools.coldfire.addrmap_export ${key.device}-${key.firmware})`,
      );
      return [];
    },
  });
  await names.refresh(session);
  const resolve = names.resolve();
  if (!resolve) throw new Error(names.unavailable());
  return resolve;
}

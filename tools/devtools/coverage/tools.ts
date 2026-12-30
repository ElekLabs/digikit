import fs from 'node:fs';
import path from 'node:path';
import type { Tools } from './resolve.ts';

/** The patchkit binary and the module maps of a report run: `DIGI_PATCHKIT`, else dist/patchkit/patchkit (`nx run patchkit:cli`); `maps` is where `pack --addrmap` wrote them. */
export function reportTools(root: string, maps: string): Tools {
  const patchkit = process.env.DIGI_PATCHKIT ?? path.join(root, 'dist/patchkit/patchkit');
  if (!fs.existsSync(patchkit)) throw new Error(`missing ${patchkit}: run nx run patchkit:cli`);
  return {
    patchkit,
    root,
    moduleMap: (device, module) => path.join(maps, device, `${module}.addrmap.json`),
  };
}

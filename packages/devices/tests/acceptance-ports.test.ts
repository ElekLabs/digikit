// device-literals: allow (checks the repository's own device files and ports)
import { expect, test } from 'vitest';
import { loadDevices } from '../src/node.ts';
import { fileURLToPath } from 'node:url';
import { acceptancePortFiles } from '../src/ports-node.ts';

const repoRoot = fileURLToPath(new URL('../../..', import.meta.url));
const registry = loadDevices(`${repoRoot}/devices`);

test('a device takes only the files of its own acceptance port; no device takes all of them', () => {
  const all = acceptancePortFiles(registry);
  const own = registry.ids.map((id) => acceptancePortFiles(registry, repoRoot, id));
  for (const files of own) expect(files.length).toBeGreaterThan(0);
  expect(own.flat().sort()).toEqual([...all].sort());
  expect(new Set(own.map((f) => f.at(0)?.split('/')[1])).size).toBe(own.length);
  expect(acceptancePortFiles(registry, repoRoot, 'no-such-device')).toEqual([]);
});

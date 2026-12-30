// Header records for the simulated Transfer library. The device-side service
// dependency of a machine or effect makes the normal installer exercise that route.
import { RECORD_KIND, RECORD_SERVICE, RESOURCE_POOL, TABLE_MAGIC, TABLE_VERSION } from '@digi/dk-session';
import { nameHash } from '@digi/workbench-core/modules/services.ts';
import { fakeDkm } from '@digi/workbench-core/target-ops/fake-store.ts';

export interface ModuleFixture {
  group: 'machine' | 'fx' | 'tool';
  keys: string[];
  extraServices: string[];
  uses: Record<string, number>;
}

export function previewModule(module: { id: string; version: string }, fixture: ModuleFixture, size: number) {
  const { keys, group } = fixture;
  // the sections that follow the two header words; the second header word counts them
  const words: number[] = [];
  let sections = 0;
  const services = [...(group === 'machine' ? ['machines'] : group === 'fx' ? ['fx'] : []), ...fixture.extraServices];
  if (services.length) {
    sections++;
    words.push((1 << 16) | services.length, services.length * 12);
    for (const service of services) words.push(nameHash(service), 0, 1);
  }
  // USES: (owner hash, pool name hash, count)
  const uses = Object.entries(RESOURCE_POOL).flatMap(([name, [owner, pool]]) => {
    const count = fixture.uses[name.toLowerCase()];
    return count ? [[owner, pool, count]] : [];
  });
  if (uses.length) {
    sections++;
    words.push((2 << 16) | uses.length, 12 * uses.length, ...uses.flat());
  }
  if (keys.length) {
    const machine = group === 'machine';
    sections++;
    // KEYS: one group of module-owned record keys: service hash, local kind, count.
    const kind = machine ? 'MACHINE' : 'EFFECT';
    words.push((3 << 16) | 1, 12 + 4 * keys.length, RECORD_SERVICE[kind], RECORD_KIND[kind], keys.length);
    words.push(...keys.map((key) => nameHash(`${module.id}/${key}`)));
  }
  const all = [TABLE_MAGIC, (TABLE_VERSION << 16) + sections, ...words];
  const table = new Uint8Array(all.length * 4);
  const view = new DataView(table.buffer);
  all.forEach((word, i) => view.setUint32(4 * i, word));
  const version = module.version.split('.').reduce((n, part) => (n << 8) | Number(part), 0);
  return fakeDkm({ name: module.id, version, size, table, imageSize: 256 }).slice();
}

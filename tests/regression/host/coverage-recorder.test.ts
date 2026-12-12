import { expect, test } from 'vitest';
import { generationGroups } from '../runtime/coverage-recorder.ts';

test('a replaced runtime resolves with its own load table, and one without a table is lost', () => {
  const at = (base: number) => [{ id: 'fx/a', base, size: 0x1000, fini: 0 }];
  const dump = {
    generation: 3,
    hits: [0x9000],
    retired: [
      { generation: 1, hits: [0x2000, 0x2004] },
      { generation: 2, hits: [0x5000] },
    ],
  };
  const { groups, lost } = generationGroups(dump, new Map([[1, at(0x2000)]]), at(0x9000));
  expect(groups.map((g) => [g.loads[0]!.base, g.hits])).toEqual([
    [0x9000, [0x9000]],
    [0x2000, [0x2000, 0x2004]],
  ]);
  expect(lost).toEqual({ generations: 1, insns: 1 });
});

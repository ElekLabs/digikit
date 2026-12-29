import { expect, it } from 'vitest';
import type { FirmwareResults } from '@digi/workbench-core/host/firmware-index.ts';
import { resultItems } from '../../src/firmware/explore/result-items';

const parameter = (id: string) => ({ id, page: 'Page', name: id, scope: 'track' });
const hit = { cpu: 'sharc' as const, entry: 1, string: null } as FirmwareResults['dsp']['hits'][number];

it.each([
  { when: 'one parameter is named', ids: ['a'], via: 'a' },
  { when: 'two are named', ids: ['a', 'b'], via: undefined },
  { when: 'none is named', ids: [], via: undefined },
])('a function hit comes via $via when $when', ({ ids, via }) => {
  const results: FirmwareResults = {
    parameters: ids.map(parameter),
    dsp: { hits: [hit], more: false },
    main: { hits: [], more: false },
    databases: [],
  };
  expect(resultItems(results).at(-1)).toEqual({ kind: 'function', cpu: 'sharc', entry: 1, via });
});

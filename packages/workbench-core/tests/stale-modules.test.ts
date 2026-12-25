import { describe, expect, it } from 'vitest';
import type { ModuleState } from '@digi/dk-session';
import { staleModules } from '../src/modules/stale-modules.ts';
import type { TransferRow } from '../src/modules/transfer-types.ts';

const load = (name: string, result: number): ModuleState => ({
  index: 0,
  name,
  state: result === 0 ? 'ACTIVE' : 'REFUSED',
  result,
  detail: [0, 0],
});
const row = (path: string, id: string | null, on_card: TransferRow['on_card'] = 'yes'): TransferRow => ({
  id,
  ...(on_card === 'no' ? {} : { card_path: path }),
  target_path: path,
  on_card,
  name: path,
  group: 'Machines',
  test: false,
  version: null,
  file_size: 1,
  loaded: false,
});

describe('stale modules', () => {
  const rows = [row('modules/machine/a-pluck.dkm', 'a/pluck'), row('modules/fx/b-gone.dkm', null)];

  it('lists a module refused for another runtime or ABI by its library id', () => {
    expect(staleModules([load('a-pluck.dkm', -48), load('a-pluck.dkm', -81)], rows)).toEqual({
      update: ['a/pluck'],
      noSource: [],
    });
  });

  it('names a card-only file by its path, as one with no source', () => {
    expect(staleModules([load('b-gone.dkm', -48)], rows)).toEqual({ update: [], noSource: ['modules/fx/b-gone.dkm'] });
  });

  it('leaves out every other refusal and the loaded modules', () => {
    expect(staleModules([load('a-pluck.dkm', 0), load('a-pluck.dkm', -73), load('b-gone.dkm', -44)], rows)).toEqual({
      update: [],
      noSource: [],
    });
  });

  it('does not take a library row that is not on the card for the refused file', () => {
    expect(staleModules([load('a-pluck.dkm', -48)], [row('modules/machine/a-pluck.dkm', 'a/pluck', 'no')])).toEqual({
      update: [],
      noSource: ['modules/a-pluck.dkm'],
    });
  });

  it('matches a name the runtime cut at 27 characters', () => {
    const long = 'author-a-very-long-module-name.dkm';
    expect(
      staleModules([load(long.slice(0, 27), -48)], [row(`modules/machine/${long}`, 'author/long')]).update,
    ).toEqual(['author/long']);
  });
});

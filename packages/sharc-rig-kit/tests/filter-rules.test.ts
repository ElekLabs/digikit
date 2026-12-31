import { describe, expect, it } from 'vitest';
import { filterCallFailure } from '../src/checks.ts';
import type { FilterCall } from '../src/filter.ts';
import { filterDescOf } from '../src/filter-desc.ts';
import { DK_FILTER_MAGIC, DK_FILTER_V1 } from '../src/gen_filter_contract.ts';
import { strayStores } from '../src/stores.ts';

const good = (): FilterCall => ({
  samples: Array<number>(32).fill(0.25),
  instructions: 500,
  returned: true,
  halt: 'breakpoint',
  finalPc: 0xb9f100,
  fault: 0,
  regsBad: [],
  foreign: [],
  profile: [],
});

describe('the rules of a filter call', () => {
  it('passes a call that did what the contract says', () => {
    expect(filterCallFailure('here', good(), 1000)).toBeNull();
  });

  it.each([
    [{ returned: false }, /did not return/],
    [{ fault: -1 }, /returned -1/],
    [{ foreign: ['store of 4 bytes'] }, /does not own/],
    [{ regsBad: ['S3'] }, /S3/],
    [{ samples: [0, Number.NaN] }, /sample 1 of 32 is nan/],
    [{ samples: [8.5] }, /sample 0 of 32 is 8.5/],
  ] as [Partial<FilterCall>, RegExp][])('names what %o broke', (broken, message) => {
    expect(filterCallFailure('here', { ...good(), ...broken }, 1000)).toMatch(message);
  });
});

describe('the write set of a call', () => {
  const code: [number, number][] = [[100, 200]];
  const allowed = [{ address: 0x1000, bytes: 8 }];

  it('finds a store of the module outside what it may write, also through the loader alias', () => {
    expect(
      strayStores(code, allowed, [
        [150, 0x1008, 4],
        [150, 0x28001004, 4],
      ]),
    ).toEqual([{ pc: 150, at: 0x1008, width: 4 }]);
  });

  it('counts a store that leaves a region by one byte, and no store of other code', () => {
    expect(
      strayStores(code, allowed, [
        [150, 0x1006, 4],
        [50, 0, 4],
      ]),
    ).toEqual([{ pc: 150, at: 0x1006, width: 4 }]);
  });
});

describe('the descriptor of a filter', () => {
  const words = [DK_FILTER_MAGIC, DK_FILTER_V1, 0, 64, 32, 1, 0];

  it('reads each field from its word', () => {
    expect(filterDescOf('_x_desc', words)).toMatchObject({ coef_bytes: 64, state_bytes: 32, max_call_depth: 1 });
  });

  it('refuses data that is no descriptor and a version it does not know', () => {
    expect(() => filterDescOf('_x_desc', [0, ...words.slice(1)])).toThrow('_x_desc is no dk_filter_desc');
    expect(() => filterDescOf('_x_desc', [DK_FILTER_MAGIC, DK_FILTER_V1 + 1])).toThrow(
      `_x_desc follows version ${DK_FILTER_V1 + 1} of the filter contract; this rig knows version ${DK_FILTER_V1}.`,
    );
  });
});

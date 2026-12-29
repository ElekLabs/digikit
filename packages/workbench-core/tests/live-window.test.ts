import { describe, expect, test } from 'vitest';
import { createCodeNames, type CodeNameSources } from '../src/live/code-names.ts';
import type { LiveReading, Measures } from '../src/live/live-source.ts';
import { ranIn, summarizeWindow } from '../src/live/live-window.ts';

// functions of 0x100 bytes at 0x4000_1000, 0x4000_2000, ...; module code at 0x4700_0000; nothing anywhere else
const sources: CodeNameSources = {
  release: 'rel',
  ours: async () => ({
    table: 'one',
    resolve: (addresses) =>
      addresses.map((a) => (a >= 0x4700_0000 ? { module: 'acme/filter', name: 'filter_tick' } : undefined)),
  }),
  functions: async (_release, addresses, ret) =>
    addresses.map((asked) => {
      const a = ret ? asked - 2 : asked;
      if (a < 0x4000_1000 || a >= 0x4000_9000 || (a & 0xfff) >= 0x100) return undefined;
      const entry = a & ~0xfff;
      const ref = {
        cpu: 'coldfire' as const,
        entry,
        name: null,
        label: null,
        nameSource: null,
        mark: null,
        carriedFrom: null,
      };
      return { ...ref, offset: a - entry };
    }),
};
const BOTH: Measures = { cpus: ['coldfire'], share: 'sampled', ran: true, calls: true };
const summarize = async (reading: Partial<LiveReading>, measures: Measures = BOTH) => {
  const names = createCodeNames(sources);
  await names.refresh();
  return summarizeWindow({ samples: [], ran: [], ...reading }, names, {
    number: 1,
    durationMs: 1000,
    processor: 'main',
    measures,
  });
};
const shares = (rows: { share?: number }[]) => rows.map((r) => r.share);

test('samples add up per function, and module code, idle and the rest stand apart', async () => {
  const window = await summarize({
    instructions: 1000,
    idle: 500,
    samples: [
      { addr: 0x4000_1000, weight: 100 },
      { addr: 0x4000_2004, weight: 150 },
      { addr: 0x4000_1008, weight: 100 },
      { addr: 0x4700_0010, weight: 80 },
      { addr: 0x10, weight: 20 },
    ],
    ran: [0x4000_3000, 0x4000_1000],
  });
  expect(window.functions.map((f) => [f.id.entry, f.share])).toEqual([
    [0x4000_1000, 0.2],
    [0x4000_2000, 0.15],
    [0x4000_3000, undefined],
  ]);
  expect(window.modules).toEqual([{ module: 'acme/filter', name: 'filter_tick', share: 0.08 }]);
  expect(window.unidentified).toEqual({ addresses: 1, share: 0.02 });
  expect([window.idleShare, window.unlistedShare]).toEqual([0.5, 0.05]);
});

test('without shares the listed functions only ran', async () => {
  const window = await summarize(
    { instructions: 100, samples: [{ addr: 0x4000_1000, weight: 100 }], ran: [0x4000_2000] },
    { cpus: ['coldfire'], share: false, ran: true, calls: true },
  );
  expect(shares(window.functions)).toEqual([undefined, undefined]);
  expect(window.idleShare).toBeUndefined();
});

test('a guest that stood still has no shares', async () => {
  const window = await summarize({ instructions: 0, idle: 0 });
  expect([window.instructions, window.idleShare, window.functions]).toEqual([0, undefined, []]);
});

test('callers are the functions before the return addresses, most calls first', async () => {
  const window = await summarize({
    calls: { entry: 0x4000_1000, calls: 900, returns: [0x4000_2010, 0x4000_3100, 0x4000_2020, 0x4000_3002, 0x10] },
  });
  expect(window.calls).toMatchObject({ entry: 0x4000_1000, calls: 900, seen: 5 });
  expect(
    window.calls!.callers.map((c) => [c.unit.kind === 'function' ? c.unit.id.entry : c.unit.kind, c.calls]),
  ).toEqual([
    [0x4000_2000, 2],
    // a return address right after the last instruction still belongs to the function that called
    [0x4000_3000, 2],
    ['unknown', 1],
  ]);
});

describe('whether a function ran', () => {
  const id = (entry: number) => ({ release: 'rel', cpu: 'coldfire' as const, entry });
  const cases: [string, Measures, number, 'ran' | 'not-run' | 'unknown'][] = [
    ['listed', BOTH, 0x4000_1000, 'ran'],
    ['absent where every instruction is seen', BOTH, 0x4000_2000, 'not-run'],
    [
      'absent from samples only',
      { cpus: ['coldfire'], share: 'sampled', ran: false, calls: true },
      0x4000_2000,
      'unknown',
    ],
  ];
  test.each(cases)('%s', async (_name, measures, entry, answer) => {
    const window = await summarize({ samples: [{ addr: 0x4000_1000, weight: 1 }], instructions: 1 }, measures);
    expect(ranIn(window, id(entry))).toBe(answer);
  });

  test('of another release or processor is not known', async () => {
    const window = await summarize({});
    expect(ranIn(window, { ...id(0x4000_1000), release: 'other' })).toBe('unknown');
    expect(ranIn(window, { ...id(0x4000_1000), cpu: 'sharc' })).toBe('unknown');
  });
});

test('the second ColdFire’s addresses are asked of nobody', async () => {
  const units = await createCodeNames(sources).identify('peer', [0x4000_1000]);
  expect(units).toEqual([{ kind: 'unknown', address: 0x4000_1000 }]);
});

test('after a module load or unload, code that changed is unnamed for the window that saw both', async () => {
  // a table is a list of [address, module]
  let table: [number, string][] = [
    [0x4700_0000, 'kept'],
    [0x4700_1000, 'old'],
  ];
  const names = createCodeNames({
    ...sources,
    ours: async () => {
      const at = new Map(table);
      return {
        table: JSON.stringify(table),
        resolve: (addresses) => addresses.map((a) => (at.has(a) ? { name: at.get(a)! } : undefined)),
      };
    },
  });
  const named = async () =>
    (await names.identify('main', [0x4700_0000, 0x4700_1000, 0x4700_2000, 0x4000_1000])).map((u) =>
      u.kind === 'module' ? u.name : u.kind,
    );
  expect(await names.refresh()).toBe(false);
  expect(await named()).toEqual(['kept', 'old', 'unknown', 'function']);
  table = [
    [0x4700_0000, 'kept'],
    [0x4700_1000, 'new'],
    [0x4700_2000, 'also new'],
  ];
  expect(await names.refresh()).toBe(true);
  expect(await named()).toEqual(['kept', 'unknown', 'unknown', 'function']);
  expect(await names.refresh()).toBe(false);
  expect(await named()).toEqual(['kept', 'new', 'also new', 'function']);
});

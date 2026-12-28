import type { Bar, KnownModule } from '../../src/memory/memory-core.ts';
// The Memory panel's model (apps/desktop/ui/src/memory/memory-core.ts): one bar per pool the device reports that has a menu label and a limit, a segment per loaded module
// coloured by its type, "other" for the rest of what is used, and the texts.
import assert from 'node:assert/strict';
import { poolHash, type PoolEntry } from '@digi/dk-session';
import { HEALTH_FLAG } from '@digi/dk-session/gen_host_dir';
import { test } from 'vitest';
import {
  amountText,
  buildBars,
  freeTitle,
  noteText,
  kibText,
  memoryWarning,
  moduleRows,
  segmentTitle,
  slotCells,
  usedText,
  widthPct,
} from '../../src/memory/memory-core.ts';

const KiB = 1024;
const id2 = (id: string): [number, number] => [
  poolHash(id.slice(0, id.indexOf('.'))),
  poolHash(id.slice(id.indexOf('.') + 1)),
];
const claim = (id: string, units: number) => {
  const [owner, pool] = id2(id);
  return { owner, pool, units };
};
const mod = (name: string, group: KnownModule['group'], needs: KnownModule['needs']): KnownModule => ({
  name,
  label: name.split('/').pop()!,
  group,
  needs,
});
const library = [
  mod('test/sine', 'Machines', {
    ARENA: 4096,
    DSP_AREA: 259 * KiB,
    claims: [claim('machines.types', 1), claim('machines.param_rows', 4)],
  }),
  mod('digikit/chorus', 'Effects', { ARENA: 2048 }),
  mod('digikit/remote', 'Tools', { ARENA: 1024 }),
  mod('digikit/broken', 'Tools', null), // no needs: the loader would refuse the file
];
/** One pool of a CAPACITY reply: `limit`, `used` and a largest free piece that makes the rest of the limit one block. */
const c = (id: string, limit: number, used: number, largest = limit - used): PoolEntry => {
  const [owner, name] = id2(id);
  return { owner, name, limit, used, largest, limitKind: 2 };
};
// a device with page rows: the runtime's own blocks are in `used` too (6 KiB of the arena, nothing else); the selection and the staging buffer have no label
const sampleCaps: PoolEntry[] = [
  c('core.dsp_area', 512 * KiB, 259 * KiB),
  c('core.arena', 512 * KiB, 4096 + 2048 + 1024 + 6 * KiB),
  c('core.modules', 8, 3, 0),
  c('core.selection', 8, 3, 0),
  c('core.stage', 65536, 0),
  c('machines.types', 8, 1, 0),
  c('machines.voice_rows', 8, 1, 0),
  c('machines.param_rows', 16, 4, 0),
  c('machines.page_rows', 8, 0, 0),
  c('machines.voice_cost', 0xffffffff, 0, 0), // no limit of its own: it draws from the DSP load
];
const loaded = ['test/sine', 'digikit/chorus', 'digikit/remote'];
const by = (bars: Bar[], r: string) => bars.find((b) => b.resource === r)!;
const without = (caps: PoolEntry[], ...ids: string[]) =>
  caps.filter((p) => !ids.some((i) => id2(i)[0] === p.owner && id2(i)[1] === p.name));

test("one bar per labelled pool the device limits, in the order of the reply, with the pool's own words", () => {
  const bars = buildBars(sampleCaps, loaded, library);
  assert.deepEqual(
    bars.map((b) => b.resource),
    [
      'core.dsp_area',
      'core.arena',
      'core.modules',
      'machines.types',
      'machines.voice_rows',
      'machines.param_rows',
      'machines.page_rows',
    ],
  );
  assert.deepEqual(
    bars.slice(0, 3).map((b) => b.label),
    ['DSP memory', 'CPU memory', 'module records'],
  );
  // the pools of the DIGIKIT menu's MEMORY page; the selection paths, the staging buffer and a pool with no limit are not shown
  assert.equal(by(bars, 'core.selection'), undefined);
  assert.equal(by(bars, 'core.stage'), undefined);
  assert.equal(by(bars, 'machines.voice_cost'), undefined);
  assert.deepEqual(
    bars.map((b) => b.bytes),
    [true, true, false, false, false, false, false],
  );
});

test('every bar says why its limit is what it is', () => {
  const bars = buildBars(sampleCaps, loaded, library);
  assert.equal(by(bars, 'core.arena').limitKind, 'budget');
  assert.match(by(bars, 'core.arena').hint, /^Why this limit: memory this device reserves for it \(budget\)\./);
  assert.match(by(bars, 'core.modules').hint, /a table of the runtime's own.*\(internal\)/);
});

test('a pool the device does not have is hidden: the Digitakt II has no page rows', () => {
  const labels = buildBars(
    [...without(sampleCaps, 'machines.page_rows'), c('machines.page_rows', 0, 0, 0)],
    loaded,
    library,
  ).map((b) => b.resource);
  assert.ok(!labels.includes('machines.page_rows'));
  assert.equal(labels.length, 6);
  // a reply without the pool (an older runtime) has no bar either, and a pool the catalogue does not know has none
  assert.deepEqual(
    buildBars(
      [
        ...without(sampleCaps, 'machines.page_rows', 'machines.types'),
        { owner: 1, name: 2, limit: 5, used: 0, largest: 5, limitKind: 2 },
      ],
      loaded,
      library,
    ).map((b) => b.resource),
    ['core.dsp_area', 'core.arena', 'core.modules', 'machines.voice_rows', 'machines.param_rows'],
  );
});

test('each bar has a segment per loaded module that takes some of it, coloured by type, then other, then free', () => {
  const bars = buildBars(sampleCaps, loaded, library);
  const dsp = by(bars, 'core.dsp_area');
  assert.deepEqual(
    dsp.segments.map((s) => [s.id, s.kind, s.amount]),
    [['test/sine', 'machine', 259 * KiB]], // the effect and the tool take none of the DSP memory: no segment
  );
  assert.equal(dsp.free, 253 * KiB);
  const cpu = by(bars, 'core.arena');
  assert.deepEqual(
    cpu.segments.map((s) => [s.label, s.kind, s.amount]),
    [
      ['sine', 'machine', 4096],
      ['chorus', 'effect', 2048],
      ['remote', 'tool', 1024],
      ['Other', 'other', 6 * KiB], // the runtime's own blocks: used, but no known module's
    ],
  );
  // the parts add up to the limit
  for (const b of bars) assert.equal(b.segments.reduce((n, s) => n + s.amount, 0) + b.free, b.limit);
  assert.deepEqual(
    by(bars, 'core.modules').segments.map((s) => [s.label, s.amount]),
    [
      ['sine', 1],
      ['chorus', 1],
      ['remote', 1],
    ],
  );
  // a count is what the claims of the file say: the machine's rows, no one else's
  assert.deepEqual(
    by(bars, 'machines.types').segments.map((s) => s.label),
    ['sine'],
  );
  assert.deepEqual(by(bars, 'machines.page_rows').segments, []); // nothing uses a page row
});

test('a loaded module that is not in the library, or has no needs, is part of "other"', () => {
  const caps = [c('core.arena', 512 * KiB, 4096 + 9000), c('core.modules', 8, 4, 0), c('machines.types', 8, 2, 0)];
  const bars = buildBars(caps, ['test/sine', 'someone/mystery', 'digikit/broken'], library);
  assert.deepEqual(
    by(bars, 'core.modules').segments.map((s) => [s.id, s.kind, s.amount]),
    [
      ['test/sine', 'machine', 1],
      ['other', 'other', 3], // the unknown one, the one without needs and one the device holds that MODULES did not name
    ],
  );
  assert.deepEqual(
    by(bars, 'core.arena').segments.map((s) => [s.id, s.amount]),
    [
      ['test/sine', 4096],
      ['other', 9000],
    ],
  );
  assert.deepEqual(
    by(bars, 'machines.types').segments.map((s) => [s.id, s.amount]),
    [
      ['test/sine', 1],
      ['other', 1],
    ],
  );
});

test('nothing loaded: every bar is free, and a known module never takes more than the device says is used', () => {
  const idle = buildBars(
    [c('core.modules', 8, 0, 0), c('core.arena', 512 * KiB, 0), c('core.dsp_area', 512 * KiB, 0)],
    [],
    library,
  );
  for (const b of idle) {
    assert.deepEqual(b.segments, []);
    assert.equal(b.free, b.limit);
  }
  // the DSP image's arena block is freed after its transfer: a device that reports less used than the file's figures is not shown over its limit
  const tight = buildBars([c('core.arena', 512 * KiB, 3000)], loaded, library);
  const cpu = by(tight, 'core.arena');
  assert.equal(cpu.used, 3000);
  assert.equal(
    cpu.segments.reduce((n, s) => n + s.amount, 0),
    3000,
  );
});

test('used above the limit is shown as over, with proportional segments', () => {
  const over = by(buildBars([c('core.arena', 1000, 1500, 0)], [], library), 'core.arena');
  assert.deepEqual([over.used, over.free, over.largest, over.over], [1500, 0, 0, true]);
  assert.equal(usedText(over), '1.5 KiB / 1 KiB');
  assert.equal(noteText(over), 'Over the limit by 0.5 KiB');
  // the parts add up to `used` and are drawn against it
  assert.equal(
    over.segments.reduce((n, s) => n + s.amount, 0),
    1500,
  );
  assert.equal(widthPct(over, 1500), 100);
  assert.ok(Math.abs(widthPct(over, 1000) - (100 * 2) / 3) < 1e-9);
});

test('the largest free block is named only when it is smaller than the free total', () => {
  const whole = by(buildBars(sampleCaps, loaded, library), 'core.arena');
  assert.equal(whole.largest, whole.free);
  // the arena's largest is a payload: one free block of the whole free size reports 16 bytes less and is not split
  const oneBlock = by(buildBars([c('core.arena', 1000, 400, 584)], [], library), 'core.arena');
  assert.equal(noteText(oneBlock), null);
  // the DSP area's largest is a raw gap: no allowance
  const dspGap = by(buildBars([c('core.dsp_area', 1000, 400, 590)], [], library), 'core.dsp_area');
  assert.equal(dspGap.split, true);
  assert.equal(freeTitle(whole), `Free: ${kibText(whole.free)}`);
  assert.equal(noteText(whole), null);
  const split = by(
    buildBars([...without(sampleCaps, 'core.arena'), c('core.arena', 512 * KiB, 12 * KiB, 100 * KiB)], loaded, library),
    'core.arena',
  );
  assert.equal(freeTitle(split), 'Free: 500 KiB, largest block 100 KiB');
  assert.equal(noteText(split), 'Free: 500 KiB, largest block 100 KiB');
  // a largest above the free total (a runtime rounding) is capped
  const capped = by(buildBars([c('core.arena', 1000, 900, 5000)], [], library), 'core.arena');
  assert.equal(capped.largest, 100);
});

test('a count never names a largest block: its runtime largest is 0 by contract', () => {
  const bars = buildBars([c('core.modules', 8, 0, 0), c('machines.types', 8, 2, 0)], [], library);
  const modules = by(bars, 'core.modules');
  assert.equal(modules.split, false);
  assert.equal(freeTitle(modules), 'Free: 8');
  assert.equal(noteText(modules), null);
  const machines = by(bars, 'machines.types');
  assert.equal(machines.split, false);
  assert.equal(freeTitle(machines), 'Free: 6');
  assert.equal(noteText(machines), null);
});

test('the texts: KiB for bytes, counts for rows, the module name and amount on hover', () => {
  const bars = buildBars(sampleCaps, loaded, library);
  const dsp = by(bars, 'core.dsp_area');
  const cpu = by(bars, 'core.arena');
  const mods = by(bars, 'core.modules');
  assert.equal(usedText(dsp), '259 KiB / 512 KiB');
  assert.equal(usedText(cpu), '13 KiB / 512 KiB');
  assert.equal(usedText(mods), '3 / 8');
  assert.equal(segmentTitle(dsp, dsp.segments[0]!), 'sine: 259 KiB');
  assert.equal(segmentTitle(mods, mods.segments[1]!), 'chorus: 1');
  assert.match(segmentTitle(cpu, cpu.segments[3]!), /^Other: 6 KiB/);
  assert.equal(freeTitle(dsp), 'Free: 253 KiB');
  assert.deepEqual(
    [kibText(1032), kibText(4096), kibText(10 * KiB + 100), kibText(0)],
    ['1 KiB', '4 KiB', '10 KiB', '0 KiB'],
  );
  assert.equal(kibText(1500), '1.5 KiB');
  assert.equal(amountText({ bytes: false }, 7), '7');
  assert.equal(widthPct(dsp, 256 * KiB), 50);
  assert.equal(widthPct({ limit: 0 } as Bar, 5), 0);
});

test('a count bar is one cell per slot, coloured by the module that holds it; byte bars and long counts stay bars', () => {
  const bars = buildBars(sampleCaps, loaded, library);
  const modules = slotCells(by(bars, 'core.modules'))!;
  assert.equal(modules.length, 8);
  assert.deepEqual(
    modules.map((x) => x.kind),
    ['machine', 'effect', 'tool', 'free', 'free', 'free', 'free', 'free'],
  );
  assert.equal(modules[0]!.title, 'sine: 1');
  assert.equal(modules[7]!.title, freeTitle(by(bars, 'core.modules')));
  assert.equal(slotCells(by(bars, 'machines.param_rows'))!.length, 16);
  assert.ok(slotCells(by(bars, 'machines.page_rows'))!.every((x) => x.kind === 'free'));
  assert.equal(slotCells(by(bars, 'core.arena')), null, 'bytes');
  assert.equal(slotCells({ ...by(bars, 'core.modules'), limit: 64 }), null, 'too many slots to draw one by one');
});

test('slots past the limit are drawn after it and marked', () => {
  const over = buildBars([...without(sampleCaps, 'machines.types'), c('machines.types', 1, 2, 0)], loaded, library);
  const cells = slotCells(by(over, 'machines.types'))!;
  assert.equal(cells.length, 2);
  assert.deepEqual(
    cells.map((x) => x.over),
    [false, true],
  );
});

test('per-module rows list what each loaded module takes of a bar, from the pools and the needs of its file', () => {
  const bars = buildBars(sampleCaps, loaded, library);
  // DSP memory: only the machine takes it; the rest of `used` is none (259 KiB of 259 KiB)
  assert.deepEqual(moduleRows(by(bars, 'core.dsp_area')), [
    { id: 'test/sine', label: 'sine', kind: 'machine', text: '259 KiB' },
  ]);
  // CPU memory: largest first, then the runtime's own 6 KiB as Other
  assert.deepEqual(
    moduleRows(by(bars, 'core.arena')).map((r) => [r.label, r.text]),
    [
      ['sine', '4 KiB'],
      ['chorus', '2 KiB'],
      ['remote', '1 KiB'],
      ['Other', '6 KiB'],
    ],
  );
  // a count: one row per module that takes a slot
  assert.deepEqual(
    moduleRows(by(bars, 'machines.types')).map((r) => [r.label, r.text]),
    [['sine', '1']],
  );
  // a pool nothing takes has no rows
  assert.deepEqual(moduleRows(by(bars, 'machines.page_rows')), []);
});

test('the firmware heap has a bar only where CAPACITY reports it with a limit', () => {
  // a boot without the heap block (core-only): no heap pool, or one with limit 0
  assert.equal(by(buildBars(sampleCaps, loaded, library), 'core.heap'), undefined);
  assert.equal(by(buildBars([...sampleCaps, c('core.heap', 0, 0, 0)], loaded, library), 'core.heap'), undefined);
  // a heap device: the bar after the pools before it, all of `used` one "other" part, and the largest block named when it is smaller than the free total
  const heapCaps = [
    ...without(sampleCaps, 'machines.page_rows'),
    c('core.heap', 32 * KiB * KiB, 4 * KiB * KiB, 20 * KiB * KiB),
  ];
  const bars = buildBars(heapCaps, loaded, library);
  const heap = by(bars, 'core.heap');
  assert.equal(heap.label, 'firmware heap');
  assert.deepEqual(
    heap.segments.map((s) => [s.id, s.amount]),
    [['other', 4 * KiB * KiB]],
  );
  assert.equal(noteText(heap), 'Free: 28672 KiB, largest block 20480 KiB');
});

test('the memory warning names a damaged runtime memory and a corrupt heap, from the newest HEALTH flags', () => {
  assert.equal(memoryWarning(null), null, 'no HEALTH entry yet');
  assert.equal(
    memoryWarning(HEALTH_FLAG.MODULE | HEALTH_FLAG.HEAP | HEALTH_FLAG.HEAP_CUT),
    null,
    'a cut walk is no fault',
  );
  assert.match(memoryWarning(HEALTH_FLAG.MEMORY_DAMAGED)!, /memory is damaged.*restarts/);
  assert.match(memoryWarning(HEALTH_FLAG.HEAP_BAD)!, /heap looks corrupt/);
  const both = memoryWarning(HEALTH_FLAG.HEAP_BAD | HEALTH_FLAG.MEMORY_DAMAGED)!;
  assert.match(both, /damaged/);
  assert.match(both, /corrupt/);
});

test('what the device says a module holds is its segment, with its places, over what its file says', () => {
  const [owner, pool] = id2('machines.types');
  const held = [{ module: 'test/sine', claims: [{ owner, pool, place: 2, units: 1 }] }];
  const bars = buildBars(sampleCaps, loaded, library, undefined, held);
  assert.deepEqual(moduleRows(by(bars, 'machines.types')), [
    { id: 'test/sine', label: 'sine', kind: 'machine', text: '1 (place 2)' },
  ]);
});

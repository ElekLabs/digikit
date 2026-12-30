// core/sample-pool: the firmware-free logic of the DT2 backing (slot choice, PCM planes, free space).
//
// The header runtime/platform/sample-pool/src/cf/pool_core.h takes plain data, so a host C compiler runs it. The firmware calls and the
// stock reset are tested in the emulator, not here.
import { buildCHarness } from '@digi/test-support/c-harness';
import { expect, test } from 'vitest';

const POOL = 'runtime/platform/sample-pool';

test('pool core logic', () => {
  const run = buildCHarness({
    sources: [`${POOL}/tests/pool-core-host.c`],
    includes: [`${POOL}/src`, 'runtime/core/include'],
    std: null,
    warnings: ['-Wall', '-Werror'],
  }).run();
  const out: Record<string, string[]> = {};
  for (const line of run.lines) {
    const [key = '', ...rest] = line.split(/\s+/);
    out[key] = rest;
  }
  const nw = (phys: number) => 0x10000000 + ((phys - 0x80000000) >> 2);
  const hex = (n: number) => n.toString(16);
  const base = 0x8422b9c8;
  // the DSP's normal-word alias of a DDR byte; none outside the alias or off a word boundary
  expect(out.nw32).toEqual([hex(nw(base)), '0', '0']);
  // The stock block offset carries a 1024-byte bias (measured: stereo block 295936 -> DSP start 294944).
  const block = base + 0x10000 - 1024;
  // mono: PCM at block - 1024 + 64, both planes the same
  expect(out.mono).toEqual(['0', hex(nw(block + 64)), hex(nw(block + 64)), '1000', '48000', '1']);
  // stereo: left at block - 1024 + 32, right at block - 1024 + A/2 + 32
  expect(out.stereo).toEqual(['0', hex(nw(block + 32)), hex(nw(block + 4096 + 32)), '1000', '48000', '2']);
  // block below the bias, at or past the limit, or an extent past the limit is refused; the last one that fits is accepted
  expect(out.bounds).toEqual(['-5', '0', '-5', '-5', '0']);
  // smallest valid block (the bias): PCM at the pool base + 64; the top block with the real pool base; the alias ends at its last word
  expect(out.edge_min).toEqual(['0', hex(nw(base + 64))]);
  const top = 0x19000400 - 8192 - 1024;
  expect(out.edge_top).toEqual(['0', hex(nw(base + top + 32)), hex(nw(base + top + 4096 + 32))]);
  expect(out.edge_alias).toEqual(['0', hex(0x10000000 + 0x07ffffff)]);
  expect(out.edge_past).toEqual(['-5', '0']);
  expect(out.notrailer).toEqual(['0', '1000']);
  expect(out.bad).toEqual(['-5', '-5', '-5', '-5', '-5', '-5']);
  // slots from 0x3ff down; busy and stock-used slots are skipped; none left gives 0
  expect(out.pick0).toEqual(['3ff']);
  expect(out.pick1).toEqual(['3fd']);
  expect(out.pick2).toEqual(['0']);
  expect(out.pick3).toEqual(['0']);
  expect(out.pick4).toEqual(['0']);
  expect(out.lost).toEqual(['0', '1']);
  // free space: below the loader limit, after the highest record end (0x20000 + 0x4000), minus 8 KiB headroom, in 2-byte frames
  expect(out.free).toEqual([String(Math.floor((0x19000400 - 0x24000 - 8192) / 2)), String(Math.floor((0x19000400 - 8192) / 2))]);
  // a finished load job: as it is; cancelled but loaded = lost and release; cancelled before it started = lost; cancelled and failed = the error
  expect(out.finish).toEqual(['0', '0', '-16', '0', '-15', '1', '-15', '0', '-3', '0']);
  // a slot the project loaded, from the tables alone: stereo planes as a loaded block, P = file - 80, its slot as id, a nonzero odd token
  expect(out.stock).toEqual(['0', hex(nw(base + 0x10000 + 32)), hex(nw(base + 0x10000 + 4096 + 32)), '1000', '2', '81', '1']);
  // without the trailer the file is 16 bytes shorter: 4 stereo frames fewer, never past the end; the token changes with the key
  expect(out.stocknotrailer).toEqual(['0', '996', '1']);
  // a free slot is lost, bank index 0 is no slot, a map index past the records is a format error
  expect(out.stockbad).toEqual(['-15', '-1', '-5']);
}, 60_000);

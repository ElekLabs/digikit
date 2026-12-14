// The fit rule through patchkit.wasm (`pk_fit`, packages/patchkit-apply/src/fit.rs): a round trip of the request the Workbench builds (live pools, catalogue shapes, claims
// from a header). The rule itself is tested once, in Rust (runtime/core/fit, packages/patchkit-apply/src/fit/tests.rs). Skips when patchkit.wasm is not built.
import assert from 'node:assert/strict';
import { existsSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { poolHash, type PoolEntry } from '@digi/dk-session';
import { DkNeeds } from '@digi/workbench-core/modules/dkneeds.ts';
import { fitPools } from '@digi/workbench-core/modules/fit-pools.ts';
import type { Needs } from '@digi/workbench-core/modules/fit.ts';
import { WASM } from './fit-wasm.ts';
import { readBytes } from './support/patchkit-env.ts';
import { test } from 'vitest';

const KiB = 1024;
const pool = (id: string, limit: number, used: number, largest: number): PoolEntry => ({
  owner: poolHash(id.split('.')[0]!),
  name: poolHash(id.split('.')[1]!),
  limit,
  used,
  largest,
  limitKind: 2,
});
const claim = (id: string, units: number) => ({
  owner: poolHash(id.split('.')[0]!),
  pool: poolHash(id.split('.')[1]!),
  units,
});
const skip = !existsSync(WASM);
const reader = () => DkNeeds.create(readBytes(fileURLToPath(WASM)));

test.skipIf(skip)(
  'a memory need is judged against the core pools, a claim against the pool it names, with the texts of the device',
  async () => {
    const pools = fitPools([pool('core.dsp_area', 512 * KiB, 4, 512 * KiB - 4), pool('machines.types', 2, 1, 0)]);
    const r = await reader();
    const dsp = r.fit({ pools, needs: [{ DSP_AREA: 512 * KiB }] }).each[0]!;
    assert.deepEqual(
      [dsp.owner, dsp.pool, dsp.need, dsp.free],
      [poolHash('core'), poolHash('dsp_area'), 512 * KiB, 512 * KiB - 4],
    );
    assert.equal(dsp.text, 'DSP 512K > 511K FREE');
    const rows: Needs = { claims: [claim('machines.types', 2)] };
    const short = r.fit({ pools, needs: [rows] }).each[0]!;
    assert.deepEqual([short.need, short.free, short.text], [2, 1, 'MACH 2 > 1 FREE']);
    assert.equal(r.fit({ pools, needs: [{ claims: [claim('machines.types', 1)] }] }).each[0], null);
  },
);

test.skipIf(skip)(
  'a set loads in turn, `empty` starts from the limits and a claim on a pool the device lacks is not judged',
  async () => {
    const r = await reader();
    const pools = fitPools([pool('core.modules', 8, 8, 0)]);
    const n = [{ ARENA: 48 }];
    assert.equal(r.fit({ pools, needs: n }).set?.pool, poolHash('modules'));
    assert.equal(r.fit({ pools, needs: n, empty: true }).set, null);
    assert.equal(r.fit({ pools: [], needs: [{ claims: [claim('fx.slots', 9)] }] }).each[0], null);
    assert.throws(() => r.fit({ pools: 1 as never, needs: [] }), /pools/);
  },
);

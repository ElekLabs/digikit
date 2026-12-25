// The compiler of an app whose toolchain builds in the background (packages/workbench-core/src/library/wasm/waiting-compiler.ts): over fakes of the look
// at the files and of the asset status.
import assert from 'node:assert/strict';
import { test } from 'vitest';
import { READY_ASSETS, type GroupStatus } from '../src/assets/asset-status.ts';
import { FakeCompiler } from '../src/library/fake-compiler.ts';
import { CompileError, type ModuleCompiler } from '../src/library/module-compiler.ts';
import { WAITING_NOTE, waitingCompiler } from '../src/library/wasm/waiting-compiler.ts';

const compiler = (): ModuleCompiler => new FakeCompiler({ build: () => new Uint8Array() });

function setup(over: { status?: GroupStatus; ends?: GroupStatus; arrives?: boolean; expires?: boolean } = {}) {
  const log = { notes: [] as (string | undefined)[], cancelled: 0 };
  const have = compiler();
  let built = false;
  const provider = waitingCompiler({
    resolve: async () => (built ? have : undefined),
    assets: {
      refresh: async () => ({ ...READY_ASSETS, compiler: over.status ?? { state: 'building' } }),
      settled: () => {
        if (over.expires) return new Promise<GroupStatus>(() => {});
        built = over.arrives ?? false;
        return Promise.resolve(over.ends ?? { state: 'ready' });
      },
    },
    note: (t) => log.notes.push(t),
    deadline: () => ({
      expired: over.expires ? Promise.resolve() : new Promise<void>(() => {}),
      cancel: () => void log.cancelled++,
    }),
  });
  return { provider, log, have };
}

test('waits while the build runs, shows the progress text, then gives the compiler', async () => {
  const { provider, log, have } = setup({ arrives: true });
  assert.equal(await provider(), have);
  assert.deepEqual(log.notes, [WAITING_NOTE, undefined]);
  assert.equal(await provider(), have);
  assert.equal(log.cancelled, 1, 'a compiler once found is kept');
});

test('no build running and no toolchain: the error says to run wb:compiler', async () => {
  const { provider, log } = setup({ status: { state: 'ready' } });
  await assert.rejects(
    provider(),
    (e: unknown) => e instanceof CompileError && e.message.includes('mise run wb:compiler'),
  );
  assert.deepEqual(log.notes, []);
});

test('a failed build is told with its log', async () => {
  const { provider } = setup({ ends: { state: 'failed', log: 'the.log' } });
  await assert.rejects(provider(), /failed to build \(see the\.log\)/);
});

test('a build that outlasts the bound fails instead of waiting for ever', async () => {
  const { provider } = setup({ expires: true });
  await assert.rejects(provider(), /still building/);
});

test('the toolchain may land between the two looks', async () => {
  let looks = 0;
  const have = compiler();
  const provider = waitingCompiler({
    resolve: async () => (++looks >= 2 ? have : undefined),
    assets: { refresh: async () => READY_ASSETS, settled: async () => ({ state: 'ready' }) },
  });
  assert.equal(await provider(), have);
});

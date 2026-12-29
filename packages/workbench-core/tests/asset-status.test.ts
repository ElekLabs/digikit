// The asset status owner and what the app does with it (packages/workbench-core/src/assets/asset-status.ts), over a fake host answer and a sleep the
// test releases.
import assert from 'node:assert/strict';
import { test, vi } from 'vitest';
import { logAssetBuilds } from '../src/assets/asset-log.ts';
import { createAssetStatus, type AssetGroups } from '../src/assets/asset-status.ts';
import { toolchainInputs } from '../src/library/wasm/wasm-compiler.ts';
import { createFakeTransferApp } from '../src/transfer/fake-app.ts';

test('a library asked for while the app is built is read once more when it is ready, the device is not, and the polling stops', async () => {
  let answer: AssetGroups = { app: { state: 'building' }, compiler: { state: 'building' } };
  let reads = 0;
  const sleeps: (() => void)[] = [];
  const assets = createAssetStatus(
    async () => (reads++, answer),
    () => new Promise<void>((go) => sleeps.push(go)),
  );
  let scans = 0;
  const app = createFakeTransferApp({
    env: {
      assets,
      library: { scan: async () => (scans++, []), read: async () => new Uint8Array() },
    },
  });
  await assets.refresh();
  assert.equal(scans, 0);
  // the open Transfer page asks
  await app.libraryReader.read(app.state.libraryDevice());
  assert.equal(scans, 1);

  answer = { app: { state: 'ready' }, compiler: { state: 'building' } };
  sleeps.shift()!();
  await vi.waitFor(() => assert.equal(sleeps.length, 1));
  await vi.waitFor(() => assert.equal(scans, 2));

  answer = { app: { state: 'ready' }, compiler: { state: 'ready' } };
  const compiled = assets.settled('compiler');
  sleeps.shift()!();
  assert.deepEqual(await compiled, { state: 'ready' });
  assert.equal(reads, 3);
  assert.equal(sleeps.length, 0, 'no further poll');
  assert.equal(scans, 2);
  assert.deepEqual(app.sessions.made, [], 'no device read');
});

test('a failed read of the inputs bundle is not kept', async () => {
  let fail = true;
  const inputs = toolchainInputs({
    bytes: async () => {
      if (fail) throw new Error('not built yet');
      return new ArrayBuffer(1);
    },
  });
  await assert.rejects(inputs(), /not built yet/);
  fail = false;
  assert.match(await inputs(), /^[0-9a-f]{64}$/);
});

test('the Log hears each start and end of a build once, with its duration, and a group that is not built or failed', async () => {
  let answer: AssetGroups = { app: { state: 'building' }, compiler: { state: 'missing' } };
  const sleeps: (() => void)[] = [];
  const assets = createAssetStatus(
    async () => answer,
    () => new Promise<void>((go) => sleeps.push(go)),
  );
  let clock = 1000;
  const lines: { level: string; text: string; detail?: string }[] = [];
  logAssetBuilds(
    assets,
    (line) => lines.push(line),
    () => clock,
  );
  await assets.refresh();
  assert.deepEqual(
    lines.map((l) => l.level),
    ['info', 'warn'],
  );
  assert.match(lines[1]!.text, /mise run wb:compiler/);

  clock += 65_000;
  answer = { app: { state: 'ready' }, compiler: { state: 'failed', log: 'the.log' } };
  await assets.refresh();
  assert.match(lines[2]!.text, /1 min 5 s/);
  assert.deepEqual([lines[3]!.level, lines[3]!.detail], ['error', 'See the.log']);
  await assets.refresh();
  assert.equal(lines.length, 4, 'an unchanged status says nothing');
  assets.dispose();
});

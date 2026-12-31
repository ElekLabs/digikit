// The ModuleInstaller (packages/workbench-core/src/firmware/module-installer.ts): a run's outcome, its log and the Firmware page's postRun. The upload and
// restart rules are installDefaults' (default-modules.test.ts).
import assert from 'node:assert/strict';
import { expect, test, vi } from 'vitest';
import { DefaultModuleError } from '../src/firmware/default-modules-core.ts';
import { createModuleInstaller } from '../src/firmware/module-installer.ts';

type Install = NonNullable<Parameters<typeof createModuleInstaller>[0]['install']>;

function installer(install: Install | undefined, ids = ['digikit/remote']) {
  const log = vi.fn();
  return { log, ...createModuleInstaller({ ticked: () => ids, install, log }) };
}

test('nothing ticked, or no install in the app: skipped, and the device is not asked', async () => {
  const install = vi.fn<Install>(async () => []);
  assert.deepEqual(await installer(install, []).run('dt2'), { kind: 'skipped' });
  assert.deepEqual(await installer(undefined).run('dt2'), { kind: 'skipped' });
  expect(install).not.toHaveBeenCalled();
});

test('a run installs the ticked ids, reports progress, shows done on the page and logs it', async () => {
  const install = vi.fn<Install>(async (_where, _device, _ids, progress) => {
    progress({ text: 'Installing', done: 1, total: 3 });
    return ['digikit/remote: uploaded'];
  });
  const i = installer(install);
  const seen: number[] = [];
  const out = await i.run('dt2', { where: 'emulator', progress: (p) => seen.push(p.done) });
  assert.deepEqual(out, { kind: 'done', ids: ['digikit/remote'], lines: ['digikit/remote: uploaded'], warnings: [] });
  expect(install).toHaveBeenCalledWith('emulator', 'dt2', ['digikit/remote'], expect.any(Function), expect.any(Object));
  assert.deepEqual(seen, [0, 1]);
  assert.deepEqual(i.postRun(), { kind: 'done', lines: ['digikit/remote: uploaded'] });
  expect(i.log).toHaveBeenCalledWith(expect.objectContaining({ level: 'info', text: 'default modules installed' }));
});

test('a failed module is named in the outcome, never thrown; the page says the flash is done', async () => {
  const i = installer(async () => {
    throw new DefaultModuleError('digikit/remote', 'E_NO_SPACE');
  });
  const out = await i.run('dt2');
  assert.deepEqual(out, { kind: 'failed', moduleId: 'digikit/remote', message: 'digikit/remote: E_NO_SPACE' });
  assert.match(
    (i.postRun() as { message: string }).message,
    /Default module digikit\/remote: E_NO_SPACE\. The firmware flash is done/,
  );
  expect(i.log).toHaveBeenLastCalledWith(expect.objectContaining({ level: 'error' }));
});

test('a cancel is its own outcome and leaves the page idle', async () => {
  const i = installer(async () => {
    throw Object.assign(new Error('cancelled'), { kind: 'cancelled' });
  });
  assert.deepEqual(await i.run('dt2'), { kind: 'cancelled' });
  assert.deepEqual(i.postRun(), { kind: 'idle' });
});

test('a boot that is not a flash does not touch the page state', async () => {
  const i = installer(async () => ['ok']);
  await i.run('dt2', { page: false });
  assert.deepEqual(i.postRun(), { kind: 'idle' });
});

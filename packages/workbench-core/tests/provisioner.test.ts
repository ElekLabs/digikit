// The Provisioner (packages/workbench-core/src/firmware/provisioner.ts): package, services, defaults in that order, with the skips. The two callers'
// own tests (firmware-state.test.ts, apps/desktop/ui/tests/emulator-firmware.test.ts) run it over their routes.
import assert from 'node:assert/strict';
import { beforeEach, expect, test, vi } from 'vitest';
import { provision, type ProvisionTarget } from '../src/firmware/provisioner.ts';

const activate = vi.hoisted(() => vi.fn());
vi.mock('../src/runtime/activate-system-package.ts', () => ({ activateSystemPackage: activate }));

const order: string[] = [];
beforeEach(() => {
  order.length = 0;
  activate.mockReset();
  activate.mockImplementation(async () => (order.push('package'), true));
});

const pkg = { runtime: 1, bytes: new Uint8Array(), plan: async () => [] };
const identity = { device: 'dt2', imageId: 'abc' };

function setup(over: Partial<ProvisionTarget> = {}) {
  const target: ProvisionTarget = {
    check: vi.fn(),
    progress: vi.fn(),
    session: async () => ({}) as never,
    refreshServices: vi.fn(async () => (order.push('services'), ['a.dks'])),
    log: vi.fn(),
    ...over,
  };
  const installer = {
    run: vi.fn(async () => (order.push('defaults'), { kind: 'done' as const, ids: ['x'], lines: [] })),
  };
  return { target, installer };
}

test('runs the package, then the services, then the defaults', async () => {
  const { target, installer } = setup();
  const done = vi.fn();
  const out = await provision(target, installer, {
    device: 'dt2',
    where: 'emulator',
    systemPackage: { read: async () => pkg, identity, done },
    defaults: true,
  });
  assert.deepEqual(order, ['package', 'services', 'defaults']);
  assert.equal(out.packageChanged, true);
  expect(done).toHaveBeenCalledWith(true);
  expect(installer.run).toHaveBeenCalledWith('dt2', expect.objectContaining({ where: 'emulator' }));
  expect(target.log).toHaveBeenCalledWith({ level: 'info', text: 'services replaced: a.dks' });
});

test('without a package step or with the defaults skipped, only the other steps run', async () => {
  const a = setup();
  await provision(a.target, a.installer, { device: 'dt2', where: 'device', defaults: true });
  assert.deepEqual(order, ['services', 'defaults']);
  expect(activate).not.toHaveBeenCalled();
  order.length = 0;
  const b = setup();
  const out = await provision(b.target, b.installer, {
    device: 'dt2',
    where: 'device',
    systemPackage: { read: async () => pkg, identity },
    defaults: false,
  });
  assert.deepEqual(order, ['package', 'services']);
  assert.deepEqual(out.defaults, { kind: 'skipped' });
});

test('a failed package throws and nothing after it runs', async () => {
  activate.mockRejectedValue(new Error('no space'));
  const { target, installer } = setup();
  await assert.rejects(
    provision(target, installer, {
      device: 'dt2',
      where: 'device',
      systemPackage: { read: async () => pkg, identity },
      defaults: true,
    }),
    /no space/,
  );
  expect(target.refreshServices).not.toHaveBeenCalled();
  expect(installer.run).not.toHaveBeenCalled();
});

test('a failed service refresh is logged and the defaults still run', async () => {
  const { target, installer } = setup({
    refreshServices: async () => {
      throw new Error('card busy');
    },
  });
  await provision(target, installer, { device: 'dt2', where: 'device', defaults: true });
  expect(target.log).toHaveBeenCalledWith(
    expect.objectContaining({ level: 'error', text: expect.stringContaining('card busy') }),
  );
  assert.deepEqual(order, ['defaults']);
});

test('the package step runs inside the target wrapper, and a changed target stops the run before the services', async () => {
  const wrapped = vi.fn();
  const check = vi
    .fn()
    .mockImplementationOnce(() => {})
    .mockImplementationOnce(() => {
      throw new Error('The emulator firmware changed.');
    });
  const { target, installer } = setup({
    check,
    packageStep: async (run) => (wrapped(), run(() => {})),
  });
  await assert.rejects(
    provision(target, installer, {
      device: 'dt2',
      where: 'emulator',
      systemPackage: { read: async () => pkg, identity },
      defaults: true,
    }),
    /firmware changed/,
  );
  expect(wrapped).toHaveBeenCalledOnce();
  expect(target.refreshServices).not.toHaveBeenCalled();
});

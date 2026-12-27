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
    expect.objectContaining({
      level: 'error',
      text: expect.stringContaining('card busy') as string,
    }),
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

/** The package step with a restart due: it asks for what goes on the card first. */
const restartDue = async (_session: unknown, _pkg: unknown, options: { beforeWrite?: () => Promise<void> }) => {
  await options.beforeWrite?.();
  order.push('package');
  return true;
};
const bootPlan = {
  device: 'dt2',
  where: 'emulator',
  systemPackage: { read: async () => pkg, identity },
} as const;

test('with a restart due, the card modules and then the services go on the card before it', async () => {
  activate.mockImplementation(restartDue);
  const update = vi.fn(async () => void order.push('modules'));
  const { target, installer } = setup({ updateCardModules: update });
  await provision(target, installer, { ...bootPlan, defaults: false, services: 'if-needed' });
  assert.deepEqual(order, ['modules', 'services', 'package']);
  expect(update).toHaveBeenCalledExactlyOnceWith(pkg.runtime, expect.anything());
  // the flash routes give no update: package first, services after it, as before
  order.length = 0;
  const flash = setup();
  await provision(flash.target, flash.installer, { ...bootPlan, defaults: false });
  assert.deepEqual(order, ['package', 'services']);
});

test('a failed card update is logged and the package is still written', async () => {
  activate.mockImplementation(restartDue);
  const { target, installer } = setup({
    updateCardModules: async () => {
      throw new Error('card busy');
    },
  });
  await provision(target, installer, { ...bootPlan, defaults: false });
  assert.deepEqual(order, ['services', 'package']);
  expect(target.log).toHaveBeenCalledWith(
    expect.objectContaining({
      level: 'error',
      text: expect.stringContaining('card busy') as string,
    }),
  );
});

test('services that fail before the restart are tried again after it', async () => {
  activate.mockImplementation(restartDue);
  const refreshServices = vi
    .fn(async () => (order.push('services'), ['a.dks']))
    .mockRejectedValueOnce(new Error('busy'));
  const { target, installer } = setup({
    updateCardModules: async () => void order.push('modules'),
    refreshServices,
  });
  await provision(target, installer, { ...bootPlan, defaults: false, services: 'if-needed' });
  assert.deepEqual(order, ['modules', 'package', 'services']);
  expect(refreshServices).toHaveBeenCalledTimes(2);
});

test("'if-needed' refreshes the services only when the package changed or modules are to be installed", async () => {
  const a = setup();
  await provision(a.target, a.installer, {
    device: 'dt2',
    where: 'emulator',
    defaults: false,
    services: 'if-needed',
  });
  expect(a.target.refreshServices).not.toHaveBeenCalled();
  expect(a.target.progress).not.toHaveBeenCalledWith(undefined, 'Refreshing services');

  const b = setup();
  await provision(b.target, b.installer, {
    device: 'dt2',
    where: 'emulator',
    defaults: true,
    services: 'if-needed',
  });
  expect(b.target.refreshServices).toHaveBeenCalledOnce();

  const c = setup();
  await provision(c.target, c.installer, {
    device: 'dt2',
    where: 'emulator',
    systemPackage: { read: async () => pkg, identity },
    defaults: false,
    services: 'if-needed',
  });
  expect(c.target.refreshServices).toHaveBeenCalledOnce();

  activate.mockImplementation(async () => false);
  const d = setup();
  await provision(d.target, d.installer, {
    device: 'dt2',
    where: 'emulator',
    systemPackage: { read: async () => pkg, identity },
    defaults: false,
    services: 'if-needed',
  });
  expect(d.target.refreshServices).not.toHaveBeenCalled();
});

test('a cancel reaches the service refresh through the target signal and stops the run before the defaults', async () => {
  const stop = new AbortController();
  let seen: AbortSignal | undefined;
  const { target, installer } = setup({
    signal: stop.signal,
    refreshServices: (signal) =>
      new Promise<string[]>((_resolve, reject) => {
        seen = signal;
        signal?.addEventListener('abort', () => reject(new Error('refresh retry loop stopped')), {
          once: true,
        });
      }),
  });
  const run = provision(target, installer, { device: 'dt2', where: 'emulator', defaults: true });
  await vi.waitFor(() => expect(seen).toBe(stop.signal));
  stop.abort(new Error('cancelled'));
  await assert.rejects(run, /cancelled/);
  expect(installer.run).not.toHaveBeenCalled();
  expect(target.log).not.toHaveBeenCalled();
});

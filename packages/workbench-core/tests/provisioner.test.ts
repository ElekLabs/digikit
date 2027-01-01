// The Provisioner (packages/workbench-core/src/firmware/provisioner.ts): package, card files, defaults in that order, with the skips. The two callers'
// own tests (firmware-state.test.ts, apps/desktop/ui/tests/emulator-firmware.test.ts) run it over their routes.
import assert from 'node:assert/strict';
import { beforeEach, expect, test, vi } from 'vitest';
import { provision, type ProvisionTarget } from '../src/firmware/provisioner.ts';
import { CardFilesError } from '../src/runtime/activate-system-package.ts';

const activate = vi.hoisted(() => vi.fn());
vi.mock('../src/runtime/activate-system-package.ts', async (actual) => ({
  ...(await actual<typeof import('../src/runtime/activate-system-package.ts')>()),
  activateSystemPackage: activate,
}));

const order: string[] = [];
beforeEach(() => {
  order.length = 0;
  activate.mockReset();
  activate.mockImplementation(async () => (order.push('package'), true));
});

const pkg = { runtime: 1, bytes: new Uint8Array(), plan: async () => [] };
const identity = { device: 'dt2', imageId: 'abc' };

const wrote = (...written: string[]) => ({ written, updated: [], notUpdated: [], restartDue: written.length > 0 });

function setup(over: Partial<ProvisionTarget> = {}) {
  const target: ProvisionTarget = {
    check: vi.fn(),
    progress: vi.fn(),
    session: async () => ({}) as never,
    updateCardFiles: vi.fn(async () => (order.push('card files'), wrote('a.dks'))),
    log: vi.fn(),
    ...over,
  };
  const installer = {
    run: vi.fn(async () => (order.push('defaults'), { kind: 'done' as const, ids: ['x'], lines: [], warnings: [] })),
  };
  return { target, installer };
}

test('runs the package, then the card files, then the defaults, which restart when a file was written', async () => {
  const { target, installer } = setup();
  const done = vi.fn();
  const out = await provision(target, installer, {
    device: 'dt2',
    where: 'emulator',
    systemPackage: { read: async () => pkg, identity, done },
    defaults: true,
  });
  assert.deepEqual(order, ['package', 'card files', 'defaults']);
  // no package is brought to the card files: the one on the card is the wanted state
  expect(target.updateCardFiles).toHaveBeenCalledExactlyOnceWith(undefined, expect.anything(), expect.anything());
  assert.equal(out.packageChanged, true);
  expect(done).toHaveBeenCalledWith(true);
  expect(installer.run).toHaveBeenCalledWith('dt2', expect.objectContaining({ where: 'emulator', replaced: true }));
  expect(target.log).toHaveBeenCalledWith({ level: 'info', text: 'Card files updated: 1.' });
});

test('without a package step or with the defaults skipped, only the other steps run', async () => {
  const a = setup();
  await provision(a.target, a.installer, { device: 'dt2', where: 'device', defaults: true });
  assert.deepEqual(order, ['card files', 'defaults']);
  expect(activate).not.toHaveBeenCalled();
  order.length = 0;
  const b = setup();
  const out = await provision(b.target, b.installer, {
    device: 'dt2',
    where: 'device',
    systemPackage: { read: async () => pkg, identity },
    defaults: false,
  });
  assert.deepEqual(order, ['package', 'card files']);
  assert.deepEqual(out.defaults, { kind: 'skipped' });
  // nothing restarts the runtime for the file that was written
  assert.equal(out.cardLines.at(-1), 'Restart the device to load them.');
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
  expect(target.updateCardFiles).not.toHaveBeenCalled();
  expect(installer.run).not.toHaveBeenCalled();
});

test('card files that cannot be written with no package to write are logged, and the defaults still run', async () => {
  const { target, installer } = setup({
    updateCardFiles: async () => {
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

test('the package step runs inside the target wrapper, and a changed target stops the run before the card files', async () => {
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
  expect(target.updateCardFiles).not.toHaveBeenCalled();
});

/** The package step with a restart due: it asks for what goes on the card first. */
const restartDue = async (_session: unknown, _pkg: unknown, options: { cardFiles?: () => Promise<void> }) => {
  try {
    await options.cardFiles?.();
  } catch (e) {
    throw new CardFilesError(e);
  }
  order.push('package');
  return true;
};
const bootPlan = {
  device: 'dt2',
  where: 'emulator',
  systemPackage: { read: async () => pkg, identity },
} as const;

test('with a restart due, the card files go up before the package, and the card files are not read again', async () => {
  activate.mockImplementation(restartDue);
  const { target, installer } = setup();
  const out = await provision(target, installer, { ...bootPlan, defaults: true });
  assert.deepEqual(order, ['card files', 'package', 'defaults']);
  expect(target.updateCardFiles).toHaveBeenCalledExactlyOnceWith(pkg, expect.anything(), expect.anything());
  assert.deepEqual(out.cardLines, ['Card files updated: 1.']);
});

test('card files that cannot be updated stop the run before the package', async () => {
  activate.mockImplementation(restartDue);
  const { target, installer } = setup({
    updateCardFiles: async () => {
      throw new Error('card busy');
    },
  });
  await assert.rejects(
    provision(target, installer, { ...bootPlan, defaults: true }),
    /^CardFilesError: Card files not updated: card busy\.$/,
  );
  assert.deepEqual(order, []);
});

test("'if-needed' reads the card only when the package changed or modules are to be installed", async () => {
  const a = setup();
  await provision(a.target, a.installer, {
    device: 'dt2',
    where: 'emulator',
    defaults: false,
    cardFiles: 'if-needed',
  });
  expect(a.target.updateCardFiles).not.toHaveBeenCalled();
  expect(a.target.progress).not.toHaveBeenCalledWith(undefined, 'Checking card files');

  const b = setup();
  await provision(b.target, b.installer, {
    device: 'dt2',
    where: 'emulator',
    defaults: true,
    cardFiles: 'if-needed',
  });
  expect(b.target.updateCardFiles).toHaveBeenCalledOnce();

  const c = setup();
  await provision(c.target, c.installer, {
    device: 'dt2',
    where: 'emulator',
    systemPackage: { read: async () => pkg, identity },
    defaults: false,
    cardFiles: 'if-needed',
  });
  expect(c.target.updateCardFiles).toHaveBeenCalledOnce();

  activate.mockImplementation(async () => false);
  const d = setup();
  await provision(d.target, d.installer, {
    device: 'dt2',
    where: 'emulator',
    systemPackage: { read: async () => pkg, identity },
    defaults: false,
    cardFiles: 'if-needed',
  });
  expect(d.target.updateCardFiles).not.toHaveBeenCalled();
});

test('a cancel reaches the card step through the target signal and stops the run before the defaults', async () => {
  const stop = new AbortController();
  let seen: AbortSignal | undefined;
  const { target, installer } = setup({
    signal: stop.signal,
    updateCardFiles: () =>
      new Promise((_resolve, reject) => {
        seen = stop.signal;
        stop.signal.addEventListener('abort', () => reject(new Error('the card step stopped')), { once: true });
      }),
  });
  const run = provision(target, installer, { device: 'dt2', where: 'emulator', defaults: true });
  await vi.waitFor(() => expect(seen).toBe(stop.signal));
  stop.abort(new Error('cancelled'));
  await assert.rejects(run, /cancelled/);
  expect(installer.run).not.toHaveBeenCalled();
  expect(target.log).not.toHaveBeenCalled();
});

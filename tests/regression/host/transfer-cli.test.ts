import { beforeEach, expect, test, vi } from 'vitest';
import type { Session } from '@digi/test-support';

const fake = vi.hoisted(() => ({ exec: vi.fn(), mkdir: vi.fn(), write: vi.fn() }));
vi.mock('node:child_process', () => ({
  execFile: Object.assign(vi.fn(), { [Symbol.for('nodejs.util.promisify.custom')]: fake.exec }),
}));
vi.mock('node:fs', async (original) => ({
  default: {
    ...(await original<{ default: typeof import('node:fs') }>()).default,
    mkdirSync: fake.mkdir,
    writeFileSync: fake.write,
  },
}));
import { cliInstall, transferCommand } from '../runtime/transfer-cli.ts';

const session = {
  runDir: '/run/own-daemon',
  status: async () => ({ mode: 'free', dsp_frames: 1, cf: { mainloop_hits: 1 } }),
  watchStatus: async () => ({ mode: 'free', dsp_frames: 1, cf: { mainloop_hits: 1 } }),
} as unknown as Session;

beforeEach(() => {
  vi.resetAllMocks();
});

test('service install uses its own module and artifact directory, with no wall limit', async () => {
  fake.exec.mockResolvedValueOnce({
    stdout: 'install progress\n{"event":"loaded","loaded":["test/svc-echo"]}\n',
    stderr: '',
  });
  await cliInstall(session, 'test/svc-echo', '/artifacts/service-command/dt2');
  expect(fake.exec.mock.calls[0]?.[1].slice(-3)).toEqual(['install', 'test/svc-echo', '--restart']);
  expect(fake.exec.mock.calls[0]?.[2]).not.toHaveProperty('timeout');
  expect(fake.write.mock.calls[0]?.[0]).toBe('/artifacts/service-command/dt2/install.log');
});

test('the command runs wb transfer against this daemon and the checkout library, and makes the artifact directory', async () => {
  fake.exec.mockResolvedValue({ stdout: '{"event":"restarted"}\n', stderr: '' });
  await transferCommand(session, ['restart'], '/artifacts/deep/restart.log');
  expect(fake.mkdir).toHaveBeenCalledWith('/artifacts/deep', { recursive: true });
  expect(fake.exec.mock.calls[0]?.[1]).toEqual([
    'tools/devtools/wb.mjs',
    '--emu',
    '--run-dir',
    '/run/own-daemon',
    '--library',
    'dist/modules',
    'transfer',
    'restart',
  ]);
  vi.stubEnv('DIGI_RUNTIME_MODULES', '/prepared/modules');
  await transferCommand(session, ['restart'], '/artifacts/restart.log');
  vi.unstubAllEnvs();
  expect(fake.exec.mock.calls[1]?.[1].slice(4, 6)).toEqual(['--library', '/prepared/modules']);
});

test('modules installed alongside are installed with it and must all be reported loaded', async () => {
  fake.exec.mockResolvedValueOnce({
    stdout: '{"event":"loaded","loaded":["test/svc-echo","digikit/debug"]}\n',
    stderr: '',
  });
  await cliInstall(session, 'test/svc-echo', '/artifacts/a', ['digikit/debug']);
  expect(fake.exec.mock.calls[0]?.[1].slice(-4)).toEqual(['install', 'test/svc-echo', 'digikit/debug', '--restart']);
  fake.exec.mockResolvedValueOnce({ stdout: '{"event":"loaded","loaded":["test/svc-echo"]}\n', stderr: '' });
  await expect(cliInstall(session, 'test/svc-echo', '/artifacts/a', ['digikit/debug'])).rejects.toThrow(
    'install --restart did not load test/svc-echo',
  );
});

test.each(['', '{"event":"progress"}\n', '{"event":"loaded","loaded":["digikit/remote"]}\n'])(
  'service install rejects missing or unrelated loaded results: %j',
  async (stdout) => {
    fake.exec.mockResolvedValueOnce({ stdout, stderr: '' });
    await expect(cliInstall(session, 'test/svc-echo', '/artifacts/service-command/dt2')).rejects.toThrow(
      'install --restart did not load test/svc-echo',
    );
    expect(fake.write).toHaveBeenCalledWith('/artifacts/service-command/dt2/install.log', `${stdout}\n`);
  },
);

test('a failed CLI command retains stdout and stderr in its artifact', async () => {
  const error = Object.assign(new Error('exit 1'), { stdout: 'partial progress', stderr: 'device refused' });
  fake.exec.mockRejectedValueOnce(error);
  await expect(transferCommand(session, ['delete', 'modules/pluck.dkm'], '/artifacts/delete.log')).rejects.toThrow(
    'wb transfer delete modules/pluck.dkm failed: exit 1; see /artifacts/delete.log',
  );
  expect(fake.write).toHaveBeenCalledWith('/artifacts/delete.log', 'partial progress\ndevice refused\nexit 1');
});

test('malformed CLI JSON leaves the raw command log intact', async () => {
  fake.exec.mockResolvedValueOnce({ stdout: '{invalid JSON}\n', stderr: 'diagnostic' });
  await expect(transferCommand(session, ['restart'], '/artifacts/restart.log')).rejects.toThrow(SyntaxError);
  expect(fake.write).toHaveBeenCalledExactlyOnceWith('/artifacts/restart.log', '{invalid JSON}\n\ndiagnostic');
});

function restartSession(status: (n: number) => object) {
  let n = 0;
  return {
    runDir: '/run/own-daemon',
    status: async () => status(n++),
    watchStatus: async () => status(n++),
  } as unknown as Session;
}

test('a slow restart whose emulator keeps advancing passes with no wall limit', async () => {
  vi.useFakeTimers();
  try {
    const slow = restartSession((n) => ({ mode: 'free', dsp_frames: n * 10, cf: { mainloop_hits: n } }));
    fake.exec.mockReturnValueOnce(
      new Promise((resolve) => setTimeout(() => resolve({ stdout: '{"event":"restarted"}\n', stderr: '' }), 900_000)),
    );
    const run = transferCommand(slow, ['restart'], '/artifacts/restart.log', { stalledPolls: 12, intervalMs: 5000 });
    await vi.advanceTimersByTimeAsync(900_000);
    expect(await run).toEqual([{ event: 'restarted' }]);
  } finally {
    vi.useRealTimers();
  }
});

test('a restart whose emulator stops advancing is killed within the window and says so', async () => {
  vi.useFakeTimers();
  try {
    const stuck = restartSession(() => ({ mode: 'free', dsp_frames: 7, cf: { mainloop_hits: 9, icount: 5 } }));
    const kill = vi.fn();
    const running = new Promise((_, reject) => {
      kill.mockImplementation(() => reject(Object.assign(new Error('killed'), { stdout: '', stderr: '' })));
    });
    fake.exec.mockReturnValueOnce(Object.assign(running, { child: { kill } }));
    const run = transferCommand(stuck, ['restart'], '/artifacts/restart.log', { stalledPolls: 12, intervalMs: 5000 });
    const failed = expect(run).rejects.toThrow(/emulator stopped advancing: no emulated progress/);
    await vi.advanceTimersByTimeAsync(70_000);
    await failed;
    expect(kill).toHaveBeenCalledTimes(1);
  } finally {
    vi.useRealTimers();
  }
});

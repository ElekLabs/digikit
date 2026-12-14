import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { EventEmitter } from 'node:events';
import { expect, test, vi } from 'vitest';

const fake = vi.hoisted(() => ({ spawn: vi.fn(), connect: vi.fn() }));
vi.mock('node:child_process', () => ({ spawn: fake.spawn }));
vi.mock('../../../packages/control-client/src/client.ts', () => ({ connect: fake.connect }));
import { spawnDaemon } from '../../../packages/control-client/src/daemon/daemon.ts';

function fakeDaemon(quit: () => Promise<unknown>) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'digi-daemon-test-'));
  const child = new EventEmitter() as EventEmitter & { kill: ReturnType<typeof vi.fn> };
  child.kill = vi.fn(() => child.emit('exit', null));
  const client = { quit: vi.fn(quit), close: vi.fn() };
  fake.connect.mockResolvedValue(client);
  fake.spawn.mockImplementation(() => {
    const socket = path.join(dir, 'test.sock');
    fs.writeFileSync(socket, '');
    fs.writeFileSync(path.join(dir, 'current.json'), JSON.stringify({ socket }));
    return child;
  });
  return { dir, child, client };
}

test('a loaded daemon is given time to answer quit (its write-watch summaries are written first), not killed at 10 s', async () => {
  const { dir, child } = fakeDaemon(() => new Promise(() => {}));
  vi.useFakeTimers();
  try {
    const daemon = await spawnDaemon({ binary: process.execPath, runDir: dir });
    const closing = daemon.close();
    await vi.advanceTimersByTimeAsync(300_000);
    expect(child.kill).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(300_000);
    await closing;
    expect(child.kill).toHaveBeenCalledExactlyOnceWith('SIGKILL');
  } finally {
    vi.useRealTimers();
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('an answered quit whose process then does not exit is killed after the grace', async () => {
  const answer = Promise.resolve({ quitting: true });
  const { dir, child } = fakeDaemon(() => answer);
  vi.useFakeTimers();
  try {
    const daemon = await spawnDaemon({ binary: process.execPath, runDir: dir });
    const closing = daemon.close();
    await vi.advanceTimersByTimeAsync(9_000);
    expect(child.kill).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(1_000);
    await closing;
    expect(child.kill).toHaveBeenCalledExactlyOnceWith('SIGKILL');
  } finally {
    vi.useRealTimers();
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('a daemon that exits after quit is answered is not killed', async () => {
  const { dir, child } = fakeDaemon(async () => {
    queueMicrotask(() => child.emit('exit', 0));
    return { quitting: true };
  });
  const daemon = await spawnDaemon({ binary: process.execPath, runDir: dir });
  try {
    await daemon.close();
    expect(child.kill).not.toHaveBeenCalled();
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('close is shared and quits once', async () => {
  const { dir, child, client } = fakeDaemon(() => new Promise(() => {}));
  vi.useFakeTimers();
  try {
    const daemon = await spawnDaemon({ binary: process.execPath, runDir: dir });
    const closing = daemon.close();
    expect(daemon.close()).toBe(closing);
    expect(client.quit).toHaveBeenCalledTimes(1);
    expect(client.close).not.toHaveBeenCalled();
    child.emit('exit', 0);
    await closing;
    expect(client.close).toHaveBeenCalled();
  } finally {
    vi.useRealTimers();
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('startup abort kills and awaits its child while the socket handshake is pending', async () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'digi-daemon-abort-'));
  const child = new EventEmitter() as EventEmitter & { kill: ReturnType<typeof vi.fn> };
  let finishExit!: () => void;
  child.kill = vi.fn(() => {
    finishExit = () => {
      child.emit('exit', null);
    };
  });
  fake.spawn.mockImplementation(() => {
    const socket = path.join(dir, 'test.sock');
    fs.writeFileSync(socket, '');
    fs.writeFileSync(path.join(dir, 'current.json'), JSON.stringify({ socket }));
    return child;
  });
  fake.connect.mockImplementation(
    (_socket, options) =>
      new Promise((_resolve, reject) => {
        options.signal.addEventListener('abort', () => reject(options.signal.reason), { once: true });
      }),
  );
  const controller = new AbortController();
  try {
    const started = spawnDaemon({ binary: process.execPath, runDir: dir, signal: controller.signal });
    let rejected = false;
    const result = expect(started)
      .rejects.toThrow('startup cancelled')
      .then(() => {
        rejected = true;
      });
    await vi.waitFor(() => expect(fake.connect).toHaveBeenCalled());
    controller.abort(new Error('startup cancelled'));
    await Promise.resolve();
    expect(child.kill).toHaveBeenCalledExactlyOnceWith('SIGKILL');
    expect(rejected).toBe(false);
    finishExit();
    await result;
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('startup abort closes a client returned after cancellation', async () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'digi-daemon-late-'));
  const child = new EventEmitter() as EventEmitter & { kill: ReturnType<typeof vi.fn> };
  child.kill = vi.fn(() => child.emit('exit', null));
  fake.spawn.mockImplementation(() => {
    const socket = path.join(dir, 'test.sock');
    fs.writeFileSync(socket, '');
    fs.writeFileSync(path.join(dir, 'current.json'), JSON.stringify({ socket }));
    return child;
  });
  let connected!: (client: object) => void;
  fake.connect.mockImplementation(
    () =>
      new Promise((resolve) => {
        connected = resolve;
      }),
  );
  const client = { close: vi.fn() };
  const controller = new AbortController();
  try {
    const started = spawnDaemon({ binary: process.execPath, runDir: dir, signal: controller.signal });
    const result = expect(started).rejects.toThrow('startup cancelled');
    await vi.waitFor(() => expect(fake.connect).toHaveBeenCalled());
    controller.abort(new Error('startup cancelled'));
    connected(client);
    await result;
    expect(client.close).toHaveBeenCalledTimes(1);
    expect(child.kill).toHaveBeenCalledExactlyOnceWith('SIGKILL');
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

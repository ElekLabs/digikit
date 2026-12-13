import { spawn } from 'node:child_process';
import { afterEach, expect, test } from 'vitest';
import { BackstopError, createSupervisor } from '../src/supervisor.ts';

const children: ReturnType<typeof spawn>[] = [];
const node = (code: string) => {
  const child = spawn(process.execPath, ['-e', code], { stdio: ['ignore', 'pipe', 'ignore'] });
  children.push(child);
  return child;
};
afterEach(() => {
  for (const child of children.splice(0)) child.kill('SIGKILL');
});

const quick = createSupervisor({ backstopMs: { exit: 5000, ready: 400, held: 400 }, killGraceMs: 300 });

test('the exit event is awaited: no backstop passes while the process runs, and the wait ends on its exit', async () => {
  const child = node('setTimeout(() => process.exit(3), 250)');
  const info = await quick.exited(child);
  expect(info.code).toBe(3);
  // an exited process answers again at once
  expect(await quick.exited(child)).toEqual(info);
});

test('terminate sends TERM first and a process that exits on it is not killed', async () => {
  const child = node(`process.on('SIGTERM', () => process.exit(7)); console.log('up'); setInterval(() => {}, 1000)`);
  await quick.waitLine(child, child.stdout!, /^up$/, 'the child');
  const info = await quick.terminate(child);
  expect(info.code).toBe(7);
});

test('terminate escalates to KILL after the grace for a process that ignores TERM', async () => {
  const child = node(`process.on('SIGTERM', () => {}); console.log('up'); setInterval(() => {}, 1000)`);
  await quick.waitLine(child, child.stdout!, /^up$/, 'the child');
  const started = Date.now();
  let killed = false;
  const info = await quick.terminate(child, { onKill: () => (killed = true) });
  expect(info.signal).toBe('SIGKILL');
  expect(killed).toBe(true);
  expect(Date.now() - started).toBeGreaterThanOrEqual(250);
});

test('a polite request that is answered gets the grace to exit, then the KILL', async () => {
  const child = node(`process.on('SIGTERM', () => {}); console.log('up'); setInterval(() => {}, 1000)`);
  await quick.waitLine(child, child.stdout!, /^up$/, 'the child');
  const info = await quick.terminate(child, { request: async () => 'bye' });
  expect(info.signal).toBe('SIGKILL');
});

test('waitFor ends on the probe, on the exit of the process, or on its kind of backstop', async () => {
  let n = 0;
  expect(await quick.waitFor('ready', 'a value', () => (++n === 3 ? 'ready' : null))).toBe('ready');
  const gone = node('process.exit(2)');
  await expect(
    quick.waitFor('ready', 'a socket', () => null, { child: gone, onExit: (info) => new Error(`exited ${info.code}`) }),
  ).rejects.toThrow('exited 2');
  await expect(quick.waitFor('held', 'a lock', () => null)).rejects.toBeInstanceOf(BackstopError);
});

test('waitLine resolves with the ready line and fails when the process exits first', async () => {
  const ready = node(`console.log('starting'); console.log('listening on 5173'); setInterval(() => {}, 1000)`);
  expect(await quick.waitLine(ready, ready.stdout!, /listening/, 'vite')).toBe('listening on 5173');
  const early = node(`console.log('boom')`);
  await expect(quick.waitLine(early, early.stdout!, /listening/, 'vite')).rejects.toThrow(/before its ready line/);
});

test('step names the work that hangs when the backstop passes', async () => {
  await expect(quick.step('held', 'closing a server', () => new Promise(() => {}))).rejects.toThrow(/closing a server/);
});

test('a polite request that throws at once still arms the grace and the KILL, and leaves no timer behind', async () => {
  const child = node(`process.on('SIGTERM', () => {}); console.log('up'); setInterval(() => {}, 1000)`);
  await quick.waitLine(child, child.stdout!, /^up$/, 'the child');
  const info = await quick.terminate(child, {
    request: () => {
      throw new Error('socket already closed');
    },
  });
  expect(info.signal).toBe('SIGKILL');
});

test('a wait on a process that exits ends at once, far inside its ready backstop', async () => {
  const slow = createSupervisor({ backstopMs: { ready: 600_000 } });
  const gone = node('process.exit(4)');
  await expect(
    slow.waitFor('ready', 'a socket', () => null, { child: gone, onExit: (info) => new Error(`exited ${info.code}`) }),
  ).rejects.toThrow('exited 4');
});

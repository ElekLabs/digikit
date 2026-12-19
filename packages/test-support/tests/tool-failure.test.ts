import { expect, test } from 'vitest';
import { describeToolFailure } from '../src/rig/patchkit-exec.ts';

// The errors execFile rejects with, built by hand: how a failure reads is decided here, no command runs.
const describe = (error: object, timeout?: number, ms = 1200) =>
  describeToolFailure('/bin/sh', ['-c', 'x'], ms, error as never, timeout);

test('a nonzero exit names the command, the exit code and the end of stderr', () => {
  expect(describe({ code: 3, stderr: 'first\npatch: no room\n' })).toBe(
    'sh -c x: exited 3 after 1.2 s: first\npatch: no room',
  );
});

test('a killed command says it timed out, after how long, and keeps the stderr it wrote', () => {
  const text = describe({ killed: true, signal: 'SIGTERM', stderr: 'started\n' }, 300, 340);
  expect(text).toBe('sh -c x: timed out after 0.3 s (ran 0.3 s, SIGTERM): started');
});

test('a signal without a timeout reads as killed, and the message stands in for empty output', () => {
  expect(describe({ signal: 'SIGKILL', stderr: '', stdout: '', message: 'Command failed' })).toBe(
    'sh -c x: killed by SIGKILL after 1.2 s: Command failed',
  );
});

test('stderr is cut to its last part', () => {
  const text = describe({ code: 1, stderr: `${'x'.repeat(5000)}\nEND\n` });
  expect(text.length).toBeLessThan(1000);
  expect(text).toMatch(/END$/);
});

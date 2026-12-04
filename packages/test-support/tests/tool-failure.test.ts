import { execFile } from 'node:child_process';
import { promisify } from 'node:util';
import { expect, test } from 'vitest';
import { describeToolFailure } from '../src/rig/patchkit-exec.ts';

const exec = promisify(execFile);

async function failure(args: string[], timeout?: number): Promise<string> {
  const started = Date.now();
  try {
    await exec('/bin/sh', args, { timeout, encoding: 'utf8' });
  } catch (error) {
    return describeToolFailure('/bin/sh', args, Date.now() - started, error as never, timeout);
  }
  throw new Error('the command was expected to fail');
}

test('a nonzero exit names the command, the exit code and the end of stderr', async () => {
  const text = await failure(['-c', 'echo first >&2; echo patch: no room >&2; exit 3']);
  expect(text).toMatch(/^sh -c .*: exited 3 after \d+\.\d s: first\npatch: no room$/);
});

test('a killed command says it timed out, after how long, and keeps the stderr it wrote', async () => {
  const text = await failure(['-c', 'echo started >&2; sleep 30'], 300);
  expect(text).toMatch(/: timed out after 0\.3 s \(ran 0\.\d s, SIGTERM\): started$/);
});

test('stderr is cut to its last part', async () => {
  const text = await failure(['-c', 'yes x | head -c 5000 >&2; echo END >&2; exit 1']);
  expect(text.length).toBeLessThan(1000);
  expect(text).toMatch(/END$/);
});

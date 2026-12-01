// The gate runs the host chain and the device command at once: each command's output keeps its tag, the status comes through.
import { describe, expect, it, vi } from 'vitest';
import { spawnTagged } from '../gate.mjs';

const capture = async (fn) => {
  const out = [];
  const o = vi.spyOn(process.stdout, 'write').mockImplementation((s) => (out.push(String(s)), true));
  const e = vi.spyOn(process.stderr, 'write').mockImplementation((s) => (out.push(String(s)), true));
  try {
    return { status: await fn(), out: out.join('') };
  } finally {
    o.mockRestore();
    e.mockRestore();
  }
};

describe('spawnTagged', () => {
  it('prefixes every output line and keeps an unterminated last line', async () => {
    const { status, out } = await capture(() =>
      spawnTagged(
        'node',
        ['-e', "console.log('a');console.error('b');process.stdout.write('c')"],
        process.env,
        'device',
      ),
    );
    expect(status).toBe(0);
    expect(out.split('\n').filter(Boolean).sort()).toEqual(['[device] a', '[device] b', '[device] c']);
  });
  it('gives the exit status of a failing command', async () => {
    const { status } = await capture(() => spawnTagged('node', ['-e', 'process.exit(3)'], process.env, 'host'));
    expect(status).toBe(3);
  });
  it('stops the process group of a command when the signal aborts, and reports lines to onLine', async () => {
    const controller = new AbortController();
    const lines = [];
    const { status } = await capture(() =>
      spawnTagged('node', ['-e', "console.log('up');setInterval(()=>{},1000)"], process.env, 'device', {
        signal: controller.signal,
        onLine: (line) => {
          lines.push(line);
          controller.abort();
        },
      }),
    );
    expect(lines).toEqual(['up']);
    expect(status).not.toBe(0);
  });
});

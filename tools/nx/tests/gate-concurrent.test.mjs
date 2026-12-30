// The gate runs the host chain and the device command at once: each command's output keeps its tag, the status comes through.
import { describe, expect, it, vi } from 'vitest';
import { spawn } from 'node:child_process';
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
    expect(out.split('\n').filter(Boolean).toSorted()).toEqual(['[device] a', '[device] b', '[device] c']);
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

describe('installShutdown', () => {
  // A script that installs the gate's handlers and runs two long commands, as the gate does; the test signals the script.
  const gateUrl = new URL('../gate.mjs', import.meta.url).href;
  const script = `
    import { installShutdown, spawnTagged } from ${JSON.stringify(gateUrl)};
    installShutdown({ grace: 5000 });
    const ac = new AbortController();
    const sleeper = "console.log('child ' + process.pid); setInterval(() => {}, 1000)";
    spawnTagged('node', ['-e', sleeper], process.env, 'host');
    spawnTagged('node', ['-e', sleeper], process.env, 'device', { signal: ac.signal });
  `;
  const alive = (pid) => {
    try {
      process.kill(pid, 0);
      return true;
    } catch {
      return false;
    }
  };
  it.each([
    ['SIGTERM', 143],
    ['SIGINT', 130],
  ])(
    '%s to the gate stops both commands and exits with %i',
    async (name, code) => {
      const gate = spawn(process.execPath, ['--input-type=module', '-e', script], {
        stdio: ['ignore', 'pipe', 'inherit'],
      });
      const pids = [];
      let out = '';
      await new Promise((ready) => {
        gate.stdout.on('data', (chunk) => {
          out += chunk;
          for (const m of out.matchAll(/child (\d+)/g)) if (!pids.includes(Number(m[1]))) pids.push(Number(m[1]));
          if (pids.length === 2) ready();
        });
      });
      const closed = new Promise((done) => gate.on('close', (status, sig) => done({ status, sig })));
      gate.kill(name);
      const result = await closed;
      expect(result.status).toBe(code);
      for (const pid of pids) expect(alive(pid)).toBe(false);
    },
    20000,
  );
});

// The gate's commands run in their own process groups: the status comes through, and a signal to the gate stops them.
import { describe, expect, it } from 'vitest';
import { spawn } from 'node:child_process';
import { spawnGroup } from '../gate.mjs';

describe('spawnGroup', () => {
  it('gives the exit status of a command', async () => {
    expect(await spawnGroup('node', ['-e', 'process.exit(3)'], process.env)).toBe(3);
    expect(await spawnGroup('node', ['-e', ''], process.env)).toBe(0);
  });
});

describe('installShutdown', () => {
  // A script that installs the gate's handlers and runs two long commands, as the gate does; the test signals the script.
  const gateUrl = new URL('../gate.mjs', import.meta.url).href;
  const script = `
    import { installShutdown, spawnGroup } from ${JSON.stringify(gateUrl)};
    installShutdown({ grace: 5000 });
    const sleeper = "console.log('child ' + process.pid); setInterval(() => {}, 1000)";
    spawnGroup('node', ['-e', sleeper], process.env);
    spawnGroup('node', ['-e', sleeper], process.env);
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

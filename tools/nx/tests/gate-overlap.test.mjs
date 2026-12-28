// A host failure leaves the device part running to its end; fake chains see that decision.
import { describe, expect, it } from 'vitest';
import { closingLines, NARRATION, NxCompactor, PASSED_TASK_LINE } from '../failures.mjs';
import {
  overlapOutcome,
  overlapPlan,
  runChain,
  runOverlapped,
  runWithPrebuild,
  newTally,
  tallyLine,
} from '../gate-overlap.mjs';

const ok = { status: 0, auditFailed: false };
const bad = (status) => ({ status, auditFailed: false });

describe('runOverlapped', () => {
  it('starts the device chain with the host chain and lets it finish when a host task fails', async () => {
    const started = [];
    const outcome = await runOverlapped({
      host: async () => {
        started.push('host');
        await Promise.resolve();
        expect(started).toEqual(['host', 'device']);
        return [bad(1)];
      },
      device: async (signal) => {
        started.push('device');
        await new Promise((r) => setTimeout(r, 5));
        expect(signal.aborted).toBe(false);
        return { status: 0 };
      },
    });
    expect(outcome.cancelled).toBe(false);
    expect(outcome.device).toEqual({ status: 0 });
    const hostTally = { ok: 3, failed: ['a:test'] };
    const deviceTally = { ok: 2, failed: [] };
    expect(overlapOutcome({ ...outcome, hostTally, deviceTally })).toEqual({
      code: 1,
      lines: [
        'gate: host: 3 ok, 1 failed (a:test)',
        'gate: device: 2 ok, 0 failed',
        'gate: a host task failed',
        'gate: red because of the host part only; the device part is green and its results are cached. After a host-only fix rerun the host part: node tools/nx/gate.mjs --level test',
      ],
    });
  });
  it('is red in both parts when both fail, with the host status first', async () => {
    const outcome = await runOverlapped({ host: async () => [bad(2)], device: async () => ({ status: 4 }) });
    const result = overlapOutcome(outcome);
    expect(result.code).toBe(2);
    expect(result.lines).toContain('gate: red in both parts');
  });
  it('lets the device chain finish when the host passes', async () => {
    const outcome = await runOverlapped({
      host: async () => [ok],
      device: async (signal) => {
        await Promise.resolve();
        expect(signal.aborted).toBe(false);
        return { status: 0 };
      },
    });
    expect(outcome.cancelled).toBe(false);
    expect(overlapOutcome(outcome)).toEqual({ code: 0, lines: [] });
  });
  it('reports a device failure when the host passes', async () => {
    const outcome = await runOverlapped({ host: async () => [ok], device: async () => ({ status: 4 }) });
    const result = overlapOutcome(outcome);
    expect(result.code).toBe(4);
    expect(result.lines).toContain('gate: red because of the device part only; the host part is green');
  });
});

describe('tallyLine', () => {
  it('counts passed tasks and lists failed ones once, tagged or not', () => {
    const tally = newTally();
    for (const line of [
      '✔ a:test  [local cache]  at 1 s',
      '[host] ✔ b:lint  at 2 s',
      '✖ c:test  at 3 s',
      '[host] ✖ c:test  at 3 s',
      'unrelated output',
    ])
      tallyLine(tally, line);
    expect(tally).toEqual({ ok: 2, failed: ['c:test'] });
  });
});

describe('runChain', () => {
  it('stops after the first failed command, on a status or on a failed audit', async () => {
    const ran = [];
    const run = (results) => (command) => (ran.push(command), results[command]);
    await runChain(['a', 'b', 'c'], run({ a: ok, b: bad(1), c: ok }));
    expect(ran).toEqual(['a', 'b']);
    ran.length = 0;
    const done = await runChain(['a', 'b'], run({ a: { status: 0, auditFailed: true }, b: ok }));
    expect(ran).toEqual(['a']);
    expect(done).toHaveLength(1);
  });
  it('runs every command when none fails', async () => {
    expect(await runChain(['a', 'b'], () => ok)).toHaveLength(2);
  });
});

describe('runOverlapped when a chain throws', () => {
  it('cancels and waits for the device chain, then rethrows the host error', async () => {
    const events = [];
    const failure = new Error('spawn failed');
    await expect(
      runOverlapped({
        host: async () => {
          await Promise.resolve();
          throw failure;
        },
        device: (signal) =>
          new Promise((done) => {
            signal.addEventListener('abort', () => {
              events.push('aborted');
              setTimeout(() => (events.push('ended'), done({ status: 143, cancelled: true })), 5);
            });
          }),
      }),
    ).rejects.toBe(failure);
    expect(events).toEqual(['aborted', 'ended']);
  });
  it('rethrows a device error after the host chain ended', async () => {
    await expect(
      runOverlapped({
        host: async () => [ok],
        device: async () => {
          throw new Error('device');
        },
      }),
    ).rejects.toThrow('device');
  });
});

describe('tallyLine on the compactor output', () => {
  it('counts what the compactor prints for passed and failed tasks', () => {
    const printed = [];
    const compactor = new NxCompactor({ print: (l) => printed.push(l), ticks: true });
    compactor.push('✔  nx run a:ok  [local cache]\n✔  nx run a:plain\n✖  nx run proj:target\n');
    compactor.end(1);
    const passed = printed.filter((l) => l.startsWith('✔'));
    expect(passed).toEqual([expect.stringMatching(PASSED_TASK_LINE), expect.stringMatching(PASSED_TASK_LINE)]);
    expect(passed[0]).toContain('[local cache]');
    expect(passed[1]).not.toContain('[');
    const tally = newTally();
    for (const l of printed) tallyLine(tally, `[host] ${l}`);
    expect(tally).toEqual({ ok: 2, failed: ['proj:target'] });
  });
});

describe('NARRATION', () => {
  it('takes the gate’s narration and never a wait, a refusal, a warning or a result', () => {
    for (const line of ['gate: pnpm nx:pilot affected', 'gate: trace dir /r/out', 'nx: budget 12: 8 Nx tasks'])
      expect(line).toMatch(NARRATION);
    for (const shown of [
      'benchlock: waiting for a heavy-run slot',
      'test:subset: 12 device runs in one launch are a big device run',
      'gate: PGO dn2: stale; daemons and coupled-run use the newest profile',
      'gate: no task history (locked)',
      'nx: 28 ok (20 cached), 0 failed, 211 s',
    ])
      expect(shown).not.toMatch(NARRATION);
  });
});

describe('closingLines', () => {
  it('ends a failing gate with each failed task, its rerun command and the details file', () => {
    const tally = newTally();
    for (const line of ['✖ a:test  at 3 s', '  | boom', '  rerun only these: pnpm test a', '✖ b:lint  at 4 s']) {
      tallyLine(tally, line);
    }
    expect(closingLines(1, [tally], 'd.txt')).toEqual([
      'gate: failed: a:test',
      '  rerun only these: pnpm test a',
      'gate: failed: b:lint',
      'gate: failed; details in d.txt',
    ]);
    expect(closingLines(0, [tally], 'd.txt')).toEqual(['gate: passed; details in d.txt']);
  });
});

describe('overlapPlan', () => {
  const owned = ['node', ['tools/nx/test-subset.mjs', '--gate', '--base', 'origin/main', '--run']];
  it('prebuilds the dependencies and runs the device command with them in its graph', () => {
    const plan = overlapPlan(owned, {});
    expect(plan.serial).toBe(false);
    expect(plan.prebuild[1]).toEqual([
      'tools/nx/test-subset.mjs',
      '--gate',
      '--base',
      'origin/main',
      '--prebuild',
      '--run',
    ]);
    expect(plan.device[1]).toEqual(owned[1]);
  });
  it('DIGI_GATE_SERIAL=1 keeps the device command as it was, with no prebuild', () => {
    const plan = overlapPlan(owned, { DIGI_GATE_SERIAL: '1' });
    expect(plan).toEqual({ serial: true, prebuild: undefined, device: owned });
  });
});

describe('runWithPrebuild', () => {
  it('starts the chains only after the prebuild passed', async () => {
    const order = [];
    const outcome = await runWithPrebuild({
      prebuild: async () => (order.push('prebuild'), ok),
      host: async () => (order.push('host'), [ok]),
      device: async () => (order.push('device'), ok),
    });
    expect(order[0]).toBe('prebuild');
    expect(order.toSorted()).toEqual(['device', 'host', 'prebuild']);
    expect(overlapOutcome(outcome).code).toBe(0);
  });
  it('reports a failed prebuild as a host failure and skips the device chain', async () => {
    const order = [];
    const outcome = await runWithPrebuild({
      prebuild: async () => bad(3),
      host: async () => (order.push('host'), [ok]),
      device: async () => (order.push('device'), ok),
    });
    expect(order).toEqual(['host']);
    expect(outcome.prebuildFailed).toBe(true);
    expect(overlapOutcome(outcome)).toEqual({ code: 3, lines: ['gate: a host task failed'] });
  });
});

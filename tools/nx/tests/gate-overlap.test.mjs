// The gate cancels the device part when the host part fails; fake chains see that decision.
import { describe, expect, it } from 'vitest';
import { NxCompactor } from '../failures.mjs';
import {
  overlapOutcome,
  overlapPlan,
  runChain,
  runOverlapped,
  runWithPrebuild,
  FAILED_TASK_TICK,
} from '../gate-overlap.mjs';

const ok = { status: 0, auditFailed: false };
const bad = (status) => ({ status, auditFailed: false });
// A device chain that runs until its signal aborts, then reports itself cancelled.
const slowDevice = (started) => (signal) =>
  new Promise((done) => {
    started.push('device');
    signal.addEventListener('abort', () => done({ status: 143, cancelled: true }));
  });

describe('runOverlapped', () => {
  it('starts the device chain with the host chain and cancels it when a host task fails', async () => {
    const started = [];
    const outcome = await runOverlapped({
      host: async (onTaskFailed) => {
        started.push('host');
        await Promise.resolve();
        expect(started).toEqual(['host', 'device']);
        onTaskFailed();
        return [bad(1)];
      },
      device: slowDevice(started),
    });
    expect(outcome.cancelled).toBe(true);
    expect(overlapOutcome(outcome)).toEqual({
      code: 1,
      lines: [
        'gate: a host task failed',
        'gate: the device part was cancelled because of the host failure; its results are incomplete',
      ],
    });
  });
  it('cancels when the host chain ends failed without reporting a task', async () => {
    const outcome = await runOverlapped({ host: async () => [bad(2)], device: slowDevice([]) });
    expect(outcome.cancelled).toBe(true);
    expect(overlapOutcome(outcome).code).toBe(2);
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
    expect(overlapOutcome(outcome).code).toBe(4);
  });
  it('does not call a device chain that finished before the host failed cancelled', async () => {
    const outcome = await runOverlapped({ host: async () => [bad(1)], device: async () => ({ status: 0 }) });
    expect(outcome.cancelled).toBe(false);
    expect(overlapOutcome(outcome).lines).toEqual(['gate: a host task failed']);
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

describe('FAILED_TASK_TICK', () => {
  it('matches a failed task line, tagged or not, and not a passed one', () => {
    expect(FAILED_TASK_TICK.test('✖ nx run a:b')).toBe(true);
    expect(FAILED_TASK_TICK.test('[host] ✖ nx run a:b')).toBe(true);
    expect(FAILED_TASK_TICK.test('✔ nx run a:b')).toBe(false);
  });
  it('matches the lines the compactor prints for a failed task and not for a passed one', () => {
    const printed = [];
    const compactor = new NxCompactor({ print: (l) => printed.push(l) });
    compactor.push('✔  nx run a:ok  [local cache]\n✖  nx run proj:target\n');
    compactor.end(1);
    const failed = printed.filter((l) => FAILED_TASK_TICK.test(l));
    expect(failed).toHaveLength(1);
    expect(failed[0]).toMatch(/^✖ proj:target/);
    expect(FAILED_TASK_TICK.test(`[host] ${failed[0]}`)).toBe(true);
  });
});

describe('overlapPlan', () => {
  const owned = ['node', ['tools/nx/test-subset.mjs', '--gate', '--base', 'origin/main', '--run']];
  it('prebuilds the dependencies and runs the device command without them', () => {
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
    expect(plan.device[1]).toEqual([...owned[1], '--exclude-deps']);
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
    expect(order.sort()).toEqual(['device', 'host', 'prebuild']);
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

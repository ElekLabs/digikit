// What emu-slot.mjs leaves for tools/nx/status.mjs: the holder identity beside the slot lock, and the last admission
// decision in a waiter's ticket. The lock file itself keeps holding only the pid.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { afterEach, describe, expect, it } from 'vitest';
import { MODE_CORES } from '../resources.mjs';
import {
  MAX_OVERTAKE,
  acquire,
  bumpOvertaken,
  chargeCores,
  coresKey,
  holderFile,
  lastRunCores,
  orderedWaiters,
  recordRunCores,
  release,
  selectAdmission,
  taskCores,
  taskOf,
} from '../../devtools/emu-slot.mjs';
import { loadMain } from '../../devtools/emu-slot-loader.mjs';

const dirs = [];
const tmp = () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'emu-slot-'));
  dirs.push(dir);
  return dir;
};
afterEach(() => {
  for (const dir of dirs.splice(0)) fs.rmSync(dir, { recursive: true, force: true });
});

const identity = { target: 'p:test-device--a', lane: '/lanes/x', mode: 'zero' };
// A short poll keeps the waiting cases inside the test budget on a loaded host. The waiting cases below read the waiter's ticket in a loop that ends when its decision appears, never after a count of tries: `acquire` reports a decision only by rewriting that file (for status.mjs), with no event or promise to await, so reading the file is the only way to see it.
const fast = { ...identity, pollMs: 5 };
const quiet = () => {};

describe('emu-slot identity', () => {
  it('writes the holder identity and keeps the lock a bare pid', async () => {
    const dir = tmp();
    const task = { cores: 1, priority: 1, capacity: 8, ...fast };
    const { lock, admit } = await acquire(dir, 2, true, quiet, task);
    expect(fs.readFileSync(lock, 'utf8')).toBe(String(process.pid));
    const holder = JSON.parse(fs.readFileSync(holderFile(dir), 'utf8'));
    expect(holder).toMatchObject({ ...identity, cores: 1 });
    release(lock);
    release(admit);
  });

  it('records why a waiter is not admitted, then clears the ticket on admission', async () => {
    const dir = tmp();
    fs.mkdirSync(dir, { recursive: true });
    fs.writeFileSync(path.join(dir, 'slot-0'), String(process.pid)); // another emulator, as far as the slots know
    let idle = 0.5;
    const task = { cores: 3, priority: 1, capacity: 12, reserve: 4, idleCores: async () => idle, ...fast };
    const taken = acquire(dir, 2, true, quiet, task);
    const ticketName = () => fs.readdirSync(dir).find((n) => n.startsWith('wait-') && !n.endsWith('.tmp'));
    let ticket;
    while (!ticket?.decision) {
      await new Promise((r) => setTimeout(r, 5));
      try {
        ticket = JSON.parse(fs.readFileSync(path.join(dir, ticketName()), 'utf8'));
      } catch {
        /* torn or gone */
      }
    }
    expect(ticket).toMatchObject({ ...identity, cores: 3, overtaken: 0 });
    expect(ticket.decision).toEqual({ idle: 0.5, needed: 7, reason: 'idle 0.5 < 7 (reserve 4 + 3)' });
    idle = 20;
    const { lock, admit } = await taken;
    expect(ticketName()).toBeUndefined();
    expect(fs.existsSync(lock)).toBe(true);
    release(lock);
    release(admit);
  });

  it('says a waiter is behind the head waiter and keeps its overtaken count', async () => {
    const dir = tmp();
    fs.writeFileSync(
      path.join(dir, `wait-${process.pid}.900`),
      JSON.stringify({ priority: 1000, at: 1, cores: 1, overtaken: 0, target: 'head:t' }),
    );
    const task = { cores: 1, priority: 1, capacity: 8, ...fast };
    const taken = acquire(dir, 2, true, quiet, task);
    let mine;
    while (!mine?.decision) {
      await new Promise((r) => setTimeout(r, 5));
      const name = fs.readdirSync(dir).find((n) => /^wait-\d+\.\d+$/.test(n) && !n.endsWith('.900'));
      if (name) mine = JSON.parse(fs.readFileSync(path.join(dir, name), 'utf8'));
    }
    expect(mine.decision).toEqual({ reason: 'behind a higher-priority waiter', head: 'head:t' });
    fs.rmSync(path.join(dir, `wait-${process.pid}.900`));
    const { lock, admit } = await taken;
    release(lock);
    release(admit);
  });
});

describe('emu-slot order and run guarantee', () => {
  const ticket = (dir, id, fields) =>
    fs.writeFileSync(
      path.join(dir, `wait-${process.pid}.${id}`),
      JSON.stringify({ at: 1, cores: 1, overtaken: 0, ...fields }),
    );
  const headOf = async (parent, holderText) => {
    const dir = path.join(parent, 'emu-slots');
    fs.mkdirSync(dir);
    if (holderText !== undefined) fs.writeFileSync(path.join(parent, 'merge-slot.json'), holderText);
    ticket(dir, 900, { priority: 1, target: 'low:t', branches: ['lane/x', 'b'] });
    ticket(dir, 901, { priority: 1000, target: 'high:t', branches: ['x'] });
    const task = { cores: 1, priority: 1, capacity: 8, ...fast };
    const taken = acquire(dir, 2, true, quiet, task);
    let mine;
    while (!mine?.decision) {
      await new Promise((r) => setTimeout(r, 5));
      const name = fs.readdirSync(dir).find((n) => /^wait-\d+\.\d+$/.test(n) && !/\.90[01]$/.test(n));
      if (name) mine = JSON.parse(fs.readFileSync(path.join(dir, name), 'utf8'));
    }
    fs.rmSync(path.join(dir, `wait-${process.pid}.900`));
    fs.rmSync(path.join(dir, `wait-${process.pid}.901`));
    const { lock, admit } = await taken;
    release(lock);
    release(admit);
    return mine.decision.head;
  };

  it('puts the merge-slot holder branch first, whatever the priority', async () => {
    const parent = tmp();
    expect(await headOf(parent, JSON.stringify({ holder: 's', branch: 'b' }))).toBe('low:t');
  });

  it.each([
    ['free', JSON.stringify({ holder: null, branch: 'b' })],
    ['malformed', '{not json'],
    ['without a file', undefined],
  ])('uses priority when the slot is %s', async (_name, holderText) => {
    expect(await headOf(tmp(), holderText)).toBe('high:t');
  });

  const heldBy = (dir, run) => {
    fs.mkdirSync(dir, { recursive: true });
    fs.writeFileSync(path.join(dir, 'slot-0'), String(process.pid));
    fs.writeFileSync(holderFile(dir), JSON.stringify({ run, cores: 3 }));
  };

  it("admits a run's first emulator without the idle check", async () => {
    const dir = tmp();
    heldBy(dir, 'other');
    fs.writeFileSync(path.join(dir, `cores-${process.pid}`), '3');
    const task = { cores: 3, priority: 1, capacity: 12, idleCores: async () => 0, run: 'mine', ...fast };
    const { lock, admit } = await acquire(dir, 2, true, quiet, task);
    expect(fs.existsSync(lock)).toBe(true);
    release(lock);
    release(admit);
  });

  it('waits on the idle check when the run already has an emulator', async () => {
    const dir = tmp();
    heldBy(dir, 'mine');
    const task = {
      cores: 3,
      priority: 1,
      capacity: 12,
      reserve: 4,
      idleCores: async () => 0,
      run: 'mine',
      ...fast,
    };
    const taken = acquire(dir, 2, true, quiet, task);
    let ticket;
    while (!ticket?.decision) {
      await new Promise((r) => setTimeout(r, 5));
      const name = fs.readdirSync(dir).find((n) => /^wait-\d+\.\d+$/.test(n));
      try {
        if (name) ticket = JSON.parse(fs.readFileSync(path.join(dir, name), 'utf8'));
      } catch {
        /* torn */
      }
    }
    expect(ticket.decision.reason).toBe('idle 0.0 < 7 (reserve 4 + 3)');
    fs.rmSync(path.join(dir, 'slot-0'));
    const { lock, admit } = await taken;
    release(lock);
    release(admit);
  });

  it('keeps the core budget for the first emulator of a run', async () => {
    const dir = tmp();
    heldBy(dir, 'other');
    fs.writeFileSync(path.join(dir, `cores-${process.pid}`), '10');
    const task = { cores: 3, priority: 1, capacity: 12, idleCores: async () => 0, run: 'mine', ...fast };
    const taken = acquire(dir, 2, true, quiet, task);
    let ticket;
    while (!ticket?.decision) {
      await new Promise((r) => setTimeout(r, 5));
      const name = fs.readdirSync(dir).find((n) => /^wait-\d+\.\d+$/.test(n));
      try {
        if (name) ticket = JSON.parse(fs.readFileSync(path.join(dir, name), 'utf8'));
      } catch {
        /* torn */
      }
    }
    expect(ticket.decision.reason).toBe('cores 10 in use + 3 > budget 12');
    fs.rmSync(path.join(dir, 'slot-0'));
    const { lock, admit } = await taken;
    release(lock);
    release(admit);
  });

  it('makes the waiter of a run with no emulator the head', async () => {
    const dir = tmp();
    heldBy(dir, 'r1');
    ticket(dir, 900, { priority: 1000, target: 'a:t', run: 'r1' });
    ticket(dir, 901, { priority: 1, target: 'b:t', run: 'r2' });
    const task = { cores: 1, priority: 1, capacity: 8, idleCores: async () => 100, ...fast };
    const taken = acquire(dir, 3, true, quiet, task);
    let mine;
    while (!mine?.decision) {
      await new Promise((r) => setTimeout(r, 5));
      const name = fs.readdirSync(dir).find((n) => /^wait-\d+\.\d+$/.test(n) && !/\.90[01]$/.test(n));
      try {
        if (name) mine = JSON.parse(fs.readFileSync(path.join(dir, name), 'utf8'));
      } catch {
        /* torn */
      }
    }
    expect(mine.decision.head).toBe('b:t');
    fs.rmSync(path.join(dir, `wait-${process.pid}.900`));
    fs.rmSync(path.join(dir, `wait-${process.pid}.901`));
    const { lock, admit } = await taken;
    release(lock);
    release(admit);
  });
});

describe('taskCores', () => {
  it('multiplies the mode cores by the emulator processes the task starts, capped at the budget', () => {
    const env = { DIGI_BUDGET: '12' };
    expect(taskCores({ ...env, DIGI_EMU_DSP: 'sharc' })).toBe(MODE_CORES.sharc);
    expect(taskCores({ ...env, DIGI_EMU_DSP: 'sharc', DIGI_EMU_RUNS: '3' })).toBe(3 * MODE_CORES.sharc);
    expect(taskCores({ ...env, DIGI_EMU_DSP: 'sharc', DIGI_EMU_RUNS: '99' })).toBe(12);
    expect(() => taskCores({ ...env, DIGI_EMU_RUNS: '0' })).toThrow(/DIGI_EMU_RUNS/);
  });
});

describe('taskOf', () => {
  it('carries the declared mode, not one inferred from the cores', () => {
    const dir = tmp();
    const t = (env) => taskOf({ DIGI_BUDGET: '12', ...env }, dir, 'p:t', '/lane');
    // several zero-DSP runs have more than one core and are still zero
    expect(t({ DIGI_EMU_RUNS: '3' })).toMatchObject({ mode: 'zero', cores: 3, priority: 120 });
    // a coupled task capped by a small budget has the cores of a zero task and is still sharc
    const capped = t({ DIGI_EMU_DSP: 'sharc', DIGI_BUDGET: '1' });
    expect(capped.mode).toBe('sharc');
    expect(capped.cores).toBeLessThanOrEqual(MODE_CORES.zero);
    expect(capped.priority).toBe(600);
  });
});

describe('selectAdmission', () => {
  const w = (name, fields = {}) => ({
    name,
    cores: 1,
    overtaken: 0,
    target: `${name}:t`,
    ownRunEmpty: false,
    ...fields,
  });
  const round = (waiters, me, extra = {}) =>
    selectAdmission({ waiters, me, used: 2, inUse: 2, capacity: 12, idle: 10, keep: 4, ...extra });

  it('admits a waiter that fits behind a head that fails the idle check', () => {
    const waiters = [w('head', { cores: 6 }), w('zero')];
    const verdict = round(waiters, 'zero', { idle: 6 }); // head needs 4 + 6 idle, zero needs 4 + 1
    expect(verdict).toMatchObject({ admit: true, overtaken: ['head'] });
    expect(round(waiters, 'head', { idle: 6 }).decision.reason).toBe('idle 6.0 < 10 (reserve 4 + 6)');
  });

  it('keeps priority order among the waiters that fit', () => {
    const waiters = [w('a'), w('b'), w('c')];
    expect(round(waiters, 'a').admit).toBe(true);
    expect(round(waiters, 'b')).toMatchObject({ admit: false, decision: { head: 'a:t' } });
    expect(round(waiters, 'c')).toMatchObject({ admit: false, decision: { head: 'a:t' } });
  });

  it('asks for one sample only when a decision needs it', () => {
    expect(round([w('a'), w('b')], 'b', { idle: undefined })).toEqual({ needIdle: true });
    expect(round([w('a')], 'a', { used: 0, idle: undefined }).admit).toBe(true);
    expect(round([w('a', { ownRunEmpty: true })], 'a', { idle: undefined }).admit).toBe(true);
  });

  it('passes over a head that does not fit the budget, up to MAX_OVERTAKE times', () => {
    const big = (overtaken) => w('big', { cores: 8, overtaken });
    expect(round([big(0), w('small')], 'small', { inUse: 6 })).toMatchObject({ admit: true, overtaken: ['big'] });
    expect(round([big(MAX_OVERTAKE), w('small')], 'small', { inUse: 6 })).toMatchObject({
      admit: false,
      decision: { head: 'big:t' },
    });
  });

  it('stops overtaking a waiter that fails the idle check after MAX_OVERTAKE passes, whatever its rank', () => {
    const big = (rank, overtaken) => w('big', { cores: 6, rank, overtaken });
    const idle = { idle: 6 }; // big needs 4 + 6, small needs 4 + 1
    for (const rank of [0, 1, 2]) {
      expect(round([big(rank, 0), w('small')], 'small', idle)).toMatchObject({ admit: true, overtaken: ['big'] });
      expect(round([big(rank, MAX_OVERTAKE), w('small')], 'small', idle)).toMatchObject({
        admit: false,
        decision: { head: 'big:t' },
      });
    }
  });

  it('keeps the merge-slot and run order: the first in the given order that fits wins', () => {
    const waiters = [w('holder', { rank: 2 }), w('other', { priority: 1000 })];
    expect(round(waiters, 'other').decision.head).toBe('holder:t');
    const full = round(waiters, 'other', { inUse: 12 });
    expect(full.decision.reason).toBe('cores 12 in use + 1 > budget 12');
  });
});

describe('measured charge', () => {
  it('charges the declared cores without a record, else the largest recorded p90 rounded up, within [device run the declared, declared]', () => {
    expect(chargeCores(6, [])).toBe(6);
    expect(chargeCores(6, [1])).toBe(3); // the floor: device run the declared charge
    expect(chargeCores(6, [4.1, 1, 2])).toBe(5); // the max of the last runs, rounded up
    expect(chargeCores(2, [5])).toBe(2); // never above the declared charge
    expect(chargeCores(1, [0.2])).toBe(1);
  });

  it('keeps the last five recorded runs per target, mode and run count', () => {
    const dir = tmp();
    const key = (mode, runs) => coresKey('gate:fx.t', mode, runs);
    for (const p90 of [9, 1, 1, 1, 1, 1]) recordRunCores(dir, key('sharc', 3), p90);
    expect(lastRunCores(dir, key('sharc', 3))).toEqual([1, 1, 1, 1, 1]); // the old burst has left the window
    expect(lastRunCores(dir, key('zero', 3))).toEqual([]);
    expect(lastRunCores(dir, key('sharc', 1))).toEqual([]);
  });

  it('taskOf charges by the record of its own mode and run count only', () => {
    const dir = tmp();
    recordRunCores(dir, coresKey('gate:fx.t', 'sharc', 3), 4);
    const env = { DIGI_BUDGET: '12', DIGI_EMU_DSP: 'sharc', DIGI_EMU_RUNS: '3' };
    expect(taskOf(env, dir, 'gate:fx.t', '/lane').cores).toBe(4);
    expect(taskOf(env, dir, 'gate:other', '/lane').cores).toBe(6);
    expect(taskOf({ ...env, DIGI_EMU_RUNS: '2' }, dir, 'gate:fx.t', '/lane').cores).toBe(4);
    expect(taskOf({ ...env, DIGI_EMU_DSP: 'zero' }, dir, 'gate:fx.t', '/lane').cores).toBe(3);
  });

  const admitted = async (idle, used = 1) => {
    const dir = tmp();
    for (let i = 0; i < used; i++) fs.writeFileSync(path.join(dir, `slot-${i}`), String(process.pid));
    const task = { cores: 2, priority: 1, capacity: 12, reserve: 4, idleCores: async () => idle, ...fast };
    const got = await acquire(dir, 4, true, quiet, task);
    release(got.lock);
    release(got.admit);
    return got.headroom;
  };

  it('samples only a run admitted with idle headroom', async () => {
    expect(await admitted(20)).toBe(true);
    expect(await admitted(20, 0)).toBe(false); // the first emulator is admitted with no idle check
  });
});

describe('overtaken count', () => {
  it('survives the waiter rewriting its ticket between two passes', () => {
    const dir = tmp();
    const name = `wait-${process.pid}.1`;
    const ticket = path.join(dir, name);
    const base = { priority: 1, at: 1, cores: 2, overtaken: 0, target: 'p:t' };
    fs.writeFileSync(ticket, JSON.stringify(base));
    bumpOvertaken(dir, name);
    // the waiter records its decision from a ticket it read before the first pass
    fs.writeFileSync(ticket, JSON.stringify({ ...base, decision: { reason: 'idle' } }));
    bumpOvertaken(dir, name);
    expect(orderedWaiters(dir, 1)[0]).toMatchObject({ name, overtaken: 2, decision: { reason: 'idle' } });
  });
});

describe('loader copy choice', () => {
  const copies = ['/main/emu-slot.mjs', '/own/emu-slot.mjs'];
  const loaderOf = (modules) => async (url) => {
    const mod = modules[fileURLToPath(url)];
    if (mod instanceof Error) throw mod;
    return mod;
  };
  it('uses the main copy when it loads, else the own copy', async () => {
    const main = () => 'main';
    const own = () => 'own';
    const log = () => {};
    const good = loaderOf({ [copies[0]]: { main }, [copies[1]]: { main: own } });
    expect(await loadMain(copies, good, log)).toBe(main);
    const throws = loaderOf({ [copies[0]]: new SyntaxError('bad'), [copies[1]]: { main: own } });
    expect(await loadMain(copies, throws, log)).toBe(own);
    const noMain = loaderOf({ [copies[0]]: {}, [copies[1]]: { main: own } });
    expect(await loadMain(copies, noMain, log)).toBe(own);
  });
});

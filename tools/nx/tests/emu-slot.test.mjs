// What emu-slot.mjs leaves for tools/nx/status.mjs: the holder identity beside the slot lock, and the last admission
// decision in a waiter's ticket. The lock file itself keeps holding only the pid.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { afterEach, describe, expect, it } from 'vitest';
import { MODE_CORES } from '../resources.mjs';
import {
  AGED_MS,
  MAX_OVERTAKE,
  PROTOCOL_VERSION,
  acquire,
  bumpOvertaken,
  holderFile,
  orderedWaiters,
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
    const { lock } = await acquire(dir, 2, true, quiet, task);
    expect(fs.readFileSync(lock, 'utf8')).toBe(String(process.pid));
    const holder = JSON.parse(fs.readFileSync(holderFile(dir), 'utf8'));
    expect(holder).toMatchObject({ ...identity, cores: 1, protocol: PROTOCOL_VERSION });
    release(lock);
  });

  it('records why a waiter is not admitted, then clears the ticket on admission', async () => {
    const dir = tmp();
    fs.mkdirSync(dir, { recursive: true });
    fs.writeFileSync(path.join(dir, 'slot-0'), String(process.pid)); // another emulator, as far as the slots know
    fs.writeFileSync(path.join(dir, `cores-${process.pid}`), '10');
    const task = { cores: 3, priority: 1, capacity: 12, ...fast };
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
    expect(ticket.decision).toEqual({ needed: 3, reason: 'cores 10 in use + 3 > budget 12' });
    fs.rmSync(path.join(dir, 'slot-0'));
    const { lock } = await taken;
    expect(ticketName()).toBeUndefined();
    expect(fs.existsSync(lock)).toBe(true);
    release(lock);
  });

  it('admits a waiter within the core budget however busy the machine is', async () => {
    const dir = tmp();
    fs.writeFileSync(path.join(dir, 'slot-0'), String(process.pid));
    fs.writeFileSync(path.join(dir, `cores-${process.pid}`), '8');
    const { lock } = await acquire(dir, 2, true, quiet, { cores: 4, priority: 1, capacity: 12, ...fast });
    expect(fs.existsSync(lock)).toBe(true);
    release(lock);
  });

  it('never admits two waiters one after the other past the capacity', async () => {
    const dir = tmp();
    const task = { cores: 2, priority: 1, capacity: 3, ...fast };
    const first = await acquire(dir, 4, true, quiet, task);
    const second = acquire(dir, 4, true, quiet, task);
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
    expect(ticket.decision.reason).toBe('cores 2 in use + 2 > budget 3');
    release(first.lock);
    fs.rmSync(path.join(dir, `cores-${process.pid}`));
    const { lock } = await second;
    expect(fs.existsSync(lock)).toBe(true);
    release(lock);
  });

  it('makes the ninth one-core task wait with 12 slots and 8 cores, though a slot is free', async () => {
    const dir = tmp();
    for (let i = 0; i < 8; i++) fs.writeFileSync(path.join(dir, `slot-${i}`), String(process.pid));
    fs.writeFileSync(path.join(dir, `cores-${process.pid}`), '1');
    const taken = acquire(dir, 12, true, quiet, { cores: 1, priority: 1, capacity: 8, ...fast });
    let ticket;
    while (!ticket?.decision) {
      await new Promise((r) => setTimeout(r, 5));
      const name = fs.readdirSync(dir).find((n) => n.startsWith('wait-') && !n.endsWith('.tmp'));
      try {
        if (name) ticket = JSON.parse(fs.readFileSync(path.join(dir, name), 'utf8'));
      } catch {
        /* torn */
      }
    }
    expect(ticket.decision.reason).toBe('cores 8 in use + 1 > budget 8');
    expect(fs.existsSync(path.join(dir, 'slot-8'))).toBe(false);
    fs.rmSync(path.join(dir, 'slot-0'));
    const { lock } = await taken;
    expect(fs.existsSync(lock)).toBe(true);
    release(lock);
  });

  it('says a waiter is behind the head waiter and keeps its overtaken count', async () => {
    const dir = tmp();
    fs.writeFileSync(
      path.join(dir, `wait-${process.pid}.900`),
      JSON.stringify({ priority: 1000, at: 1, cores: 1, overtaken: 0, target: 'head:t', protocol: PROTOCOL_VERSION }),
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
    const { lock } = await taken;
    release(lock);
  });
});

describe('emu-slot order and run guarantee', () => {
  const ticket = (dir, id, fields) =>
    fs.writeFileSync(
      path.join(dir, `wait-${process.pid}.${id}`),
      JSON.stringify({ at: Date.now(), cores: 1, overtaken: 0, protocol: PROTOCOL_VERSION, ...fields }),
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
    const { lock } = await taken;
    release(lock);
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

  it('keeps the core budget for the first emulator of a run', async () => {
    const dir = tmp();
    heldBy(dir, 'other');
    fs.writeFileSync(path.join(dir, `cores-${process.pid}`), '10');
    const task = { cores: 3, priority: 1, capacity: 12, run: 'mine', ...fast };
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
    const { lock } = await taken;
    release(lock);
  });

  it('makes the waiter of a run with no emulator the head', async () => {
    const dir = tmp();
    heldBy(dir, 'r1');
    ticket(dir, 900, { priority: 1000, target: 'a:t', run: 'r1' });
    ticket(dir, 901, { priority: 1, target: 'b:t', run: 'r2' });
    const task = { cores: 1, priority: 1, capacity: 8, ...fast };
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
    const { lock } = await taken;
    release(lock);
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
    protocol: PROTOCOL_VERSION,
    ...fields,
  });
  const round = (waiters, me, extra = {}) =>
    selectAdmission({ waiters, me, used: 2, inUse: 2, capacity: 12, ...extra });

  it('keeps priority order among the waiters that fit', () => {
    const waiters = [w('a'), w('b'), w('c')];
    expect(round(waiters, 'a').admit).toBe(true);
    expect(round(waiters, 'b')).toMatchObject({ admit: false, decision: { head: 'a:t' } });
    expect(round(waiters, 'c')).toMatchObject({ admit: false, decision: { head: 'a:t' } });
  });

  it('always admits the first emulator, past the budget', () => {
    expect(round([w('a', { cores: 20 })], 'a', { used: 0, inUse: 0 }).admit).toBe(true);
  });

  it('passes over a head that does not fit the budget, up to MAX_OVERTAKE times', () => {
    const big = (overtaken) => w('big', { cores: 8, overtaken });
    expect(round([big(0), w('small')], 'small', { inUse: 6 })).toMatchObject({ admit: true, overtaken: ['big'] });
    expect(round([big(MAX_OVERTAKE), w('small')], 'small', { inUse: 6 })).toMatchObject({
      admit: false,
      decision: { head: 'big:t' },
    });
  });

  it('keeps the merge-slot and run order: the first in the given order that fits wins', () => {
    const waiters = [w('holder', { rank: 2 }), w('other', { priority: 1000 })];
    expect(round(waiters, 'other').decision.head).toBe('holder:t');
    const full = round(waiters, 'other', { inUse: 12 });
    expect(full.decision.reason).toBe('cores 12 in use + 1 > budget 12');
  });

  it('admits a waiter within the budget whatever the load of the machine', () => {
    expect(round([w('a', { cores: 6 })], 'a', { inUse: 6 })).toMatchObject({ admit: true });
    expect(round([w('a', { cores: 7 })], 'a', { inUse: 6 }).decision.reason).toBe('cores 6 in use + 7 > budget 12');
  });

  it('does not stand behind a waiter of older rules, even one passed over MAX_OVERTAKE times', () => {
    const old = (overtaken) => w('old', { cores: 8, overtaken, protocol: PROTOCOL_VERSION - 1 });
    expect(round([old(MAX_OVERTAKE), w('new')], 'new', { inUse: 6 })).toEqual({ admit: true, overtaken: [] });
    expect(round([w('old', { protocol: undefined }), w('new')], 'new').admit).toBe(true);
  });
});

describe('emu-slot waiting age', () => {
  const now = 10 * AGED_MS;
  const order = (waiters, merge) => {
    const parent = tmp();
    const dir = path.join(parent, 'emu-slots');
    fs.mkdirSync(dir);
    if (merge) fs.writeFileSync(path.join(parent, 'merge-slot.json'), JSON.stringify({ holder: 's', branch: merge }));
    for (const [i, { waited, ...fields }] of waiters.entries())
      fs.writeFileSync(
        path.join(dir, `wait-${process.pid}.${i}`),
        JSON.stringify({ at: now - waited, cores: 1, protocol: PROTOCOL_VERSION, ...fields }),
      );
    return orderedWaiters(dir, 1, now);
  };
  const targets = (waiters, merge) => order(waiters, merge).map((w) => w.target);
  const long = { target: 'long', priority: 600, waited: 1000 };
  const starting = { target: 'starting', priority: 60, waited: 1000, run: 'new' };

  it('serves a short test that waited AGED_MS before newly added long ones', () => {
    const short = { target: 'short', priority: 30, waited: AGED_MS };
    expect(targets([long, starting, short])).toEqual(['short', 'starting', 'long']);
  });

  it('keeps the order by run and priority below AGED_MS', () => {
    const short = { target: 'short', priority: 30, waited: AGED_MS - 1 };
    expect(targets([short, long, starting])).toEqual(['starting', 'long', 'short']);
  });

  it('serves aged waiters oldest first, after the merge-slot lane', () => {
    const older = { target: 'older', priority: 30, waited: 3 * AGED_MS };
    const newer = { target: 'newer', priority: 600, waited: 2 * AGED_MS };
    const holder = { target: 'holder', priority: 1, waited: 0, branches: ['b'] };
    expect(targets([newer, older, holder], 'b')).toEqual(['holder', 'older', 'newer']);
  });

  it('passes over an aged waiter that does not fit at most MAX_OVERTAKE times', () => {
    const big = { target: 'big', priority: 600, waited: 2 * AGED_MS, cores: 4 };
    const small = { target: 'small', priority: 30, waited: AGED_MS };
    const admit = (overtaken) => {
      const waiters = order([small, big]).map((w) => (w.target === 'big' ? { ...w, overtaken } : w));
      const me = waiters.find((w) => w.target === 'small').name;
      return selectAdmission({ waiters, me, used: 2, inUse: 6, capacity: 8 }).admit;
    };
    expect(admit(MAX_OVERTAKE - 1)).toBe(true);
    expect(admit(MAX_OVERTAKE)).toBe(false);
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
    fs.writeFileSync(ticket, JSON.stringify({ ...base, decision: { reason: 'cores' } }));
    bumpOvertaken(dir, name);
    expect(orderedWaiters(dir, 1)[0]).toMatchObject({ name, overtaken: 2, decision: { reason: 'cores' } });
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

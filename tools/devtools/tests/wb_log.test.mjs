import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { CAP, LOG_KIND } from '../../../packages/dk-session/src/gen_proto.ts';
import { wantsLogCheck } from '../wb_log.mjs';
import { logCommand } from '../wb_log_commands.mjs';
import { crashShows } from '../wb_log_crash.mjs';
import { follow, moduleRecord, shows } from '../wb_log_follow.mjs';
import { planSymbols } from '../wb_log_names.mjs';
import { LogMark, missedLines } from '../wb_log_mark.mjs';

const fail = (message) => {
  throw new Error(message);
};

const ev = (seq, kind, args = [], flags = 2 << 1) => ({
  seq,
  time: seq * 100,
  kind: LOG_KIND[kind],
  flags,
  args: Array.from({ length: 5 }, (_, i) => args[i] ?? 0),
});
const BOOT = ev(1, 'BOOT_START');
const ERROR = 1 | (0 << 1);

describe('wb log', () => {
  it('refuses a command without exactly one target and opens nothing', async () => {
    const commands = [
      ['follow', []],
      ['crash', []],
      ['level', ['trace']],
      ['peek', ['0', '4']],
      ['card', ['on']],
    ];
    const targets = [
      { opts: { port: 'Digitakt' }, portGiven: false },
      { opts: { port: ' ' }, portGiven: true },
      { opts: { port: 'Digitakt', emu: true }, portGiven: true },
    ];
    for (const [sub, rest] of commands)
      for (const target of targets) {
        const withSession = vi.fn();
        await expect(logCommand({ sub, rest, ...target, withSession, fail })).rejects.toThrow('target');
        expect(withSession).not.toHaveBeenCalled();
      }
  });

  it('skips the log check for follow and crash only', () => {
    expect(['follow', 'crash', 'peek', 'level', 'card'].map((sub) => wantsLogCheck(['log', sub]))).toEqual([
      false,
      false,
      true,
      true,
      true,
    ]);
    expect(wantsLogCheck(['store', 'ls'])).toBe(true);
  });

  it('takes a runtime symbol from the patch plan only when its name has one address', () => {
    const symbols = { 'core/runtime:DKRT_STATE': 16, 'core/a:twice': 1, 'core/b:twice': 2, 'core/c:twice': 2 };
    expect(planSymbols({ symbols })).toEqual({ DKRT_STATE: 16 });
  });

  it('filters by level, module and first event; errors pass the level', () => {
    const d = { seq: 5, level: 'debug', error: false, source: 2 };
    expect(shows({}, d)).toBe(true);
    expect(shows({ level: 2 }, d)).toBe(false);
    expect(shows({ level: 2 }, { ...d, error: true })).toBe(true);
    expect(shows({ level: 3 }, d)).toBe(true);
    expect(shows({ source: 1 }, { ...d, error: true })).toBe(false);
    expect(shows({ from: 6 }, d)).toBe(false);
  });

  it('finds a module by a name of either list or by its record index', () => {
    const logged = new Map([[2, 'dyn-crash']]);
    const loaded = new Map([[2, 'test/dyn-crash']]);
    expect(moduleRecord('dyn-crash', logged, loaded)).toBe(1);
    expect(moduleRecord('test/dyn-crash', logged, loaded)).toBe(1);
    expect(moduleRecord('7', logged)).toBe(7);
    expect(() => moduleRecord('nobody', logged)).toThrow('no module');
  });
});

describe('the saved position of follow and crash', () => {
  const all = () => true;
  const events = [BOOT, ev(2, 'MENU'), ev(3, 'MOD_LOAD', [0, -1 >>> 0], ERROR), ev(4, 'MENU')];

  it('moves to the newest event when every finding was shown', () => {
    expect(new LogMark(undefined).see(events, BOOT, all)).toEqual({ last: events[3], boot: BOOT });
  });

  it('stops before the first finding that was not shown, also in later reads', () => {
    const mark = new LogMark(undefined);
    expect(mark.see(events, BOOT, (e) => e !== events[2])).toEqual({ last: events[1], boot: BOOT });
    expect(mark.see([ev(5, 'MENU')], BOOT, all)).toBeUndefined();
  });

  it('does not go back before what an earlier command reported', () => {
    const mark = new LogMark({ last: events[2], boot: BOOT });
    expect(mark.see(events, BOOT, (e) => e.seq > 3)).toEqual({ last: events[3], boot: BOOT });
  });

  it('counts the crash record, its module and the fault event of its kind as shown by crash', () => {
    const boot = [
      BOOT,
      ev(2, 'FAULT_FOUND', [1], ERROR),
      ev(3, 'CRASH_FOUND', [0x40000000], ERROR),
      ev(4, 'CRASH_MOD', [0, 2], ERROR),
      ev(5, 'MOD_LOAD', [0, -1 >>> 0], ERROR),
    ];
    const other = ev(6, 'FAULT_FOUND', [2], ERROR);
    expect([...boot.slice(1), other].map(crashShows(boot))).toEqual([true, true, true, false, false]);
  });
});

describe('what the saved position passes over', () => {
  const source = (events) => ({
    logPage: async (from) => [events[0].seq, events.at(-1).seq, events.filter((e) => e.seq >= from)],
  });
  const saved = { last: ev(2, 'MENU'), boot: BOOT };

  it('says that the runtime restarted since the last command', async () => {
    const lines = await missedLines(source([ev(1, 'BOOT_START', [0, 0, 0, 1]), ev(2, 'MENU', [7])]), saved);
    expect(lines).toEqual([expect.stringContaining('since the last command: the runtime restarted')]);
  });

  it('says how many events the ring lost since the last command', async () => {
    const lines = await missedLines(source([ev(6, 'MENU'), ev(7, 'MENU')]), saved);
    expect(lines).toEqual([expect.stringContaining('lost 3 events')]);
  });

  it('is quiet when nothing was missed, and for the first command', async () => {
    const log = source([BOOT, ev(2, 'MENU'), ev(3, 'MENU')]);
    expect(await missedLines(log, saved)).toEqual([]);
    expect(await missedLines(log, undefined)).toEqual([]);
  });
});

describe('follow', () => {
  const dir = mkdtempSync(path.join(tmpdir(), 'wb-log-'));
  afterEach(() => rmSync(dir, { recursive: true, force: true }));

  /** A runtime whose log is `log()` at each page request. */
  const session = (log) => ({
    info: async () => ({ caps: 1 << CAP.LOG }),
    logPage: async (from) => {
      const events = log();
      return [events[0].seq, events.at(-1).seq, events.filter((e) => e.seq >= from)];
    },
  });

  async function run(log, { interrupted = false, saved } = {}) {
    const out = path.join(dir, 'follow.log');
    const control = new AbortController();
    const memory = { load: async () => saved, save: vi.fn() };
    const setStatus = vi.fn();
    const lines = [];
    let reads = 0;
    const source = session(() => {
      // the interrupt arrives while the log is being read
      if (interrupted) control.abort();
      return log(++reads);
    });
    await follow(
      source,
      { out, intervalMs: 0, once: false, from: 0 },
      { memory, signal: control.signal, emulated: false, setStatus, log: (l) => lines.push(l), error: () => {} },
    );
    return { memory, setStatus, lines, file: readFileSync(out, 'utf8') };
  }

  it('ends on an interrupt with the events written and the position saved', async () => {
    const events = [BOOT, ev(2, 'MENU', [1])];
    const { memory, setStatus, file } = await run(() => events, { interrupted: true });
    const written = file.split('\n').filter((l) => l && !l.startsWith('#'));
    expect(written.map((l) => JSON.parse(l).seq)).toEqual([1, 2]);
    expect(memory.save).toHaveBeenLastCalledWith({ last: events[1], boot: BOOT });
    expect(setStatus).not.toHaveBeenCalled();
  });

  it('reports a restart before this command and goes on in the new boot', async () => {
    const events = [ev(1, 'BOOT_START', [0, 0, 0, 1]), ev(2, 'MENU', [7])];
    const saved = { last: ev(2, 'MENU', [1]), boot: BOOT };
    const { setStatus, file, memory } = await run(() => events, { interrupted: true, saved });
    expect(file).toContain('the runtime restarted');
    expect(setStatus).not.toHaveBeenCalled();
    expect(memory.save).toHaveBeenLastCalledWith({ last: events[1], boot: events[0] });
  });

  it('stops when the device restarts and keeps the position of the boot it showed', async () => {
    const first = [BOOT, ev(2, 'MENU', [1])];
    const second = [ev(1, 'BOOT_START', [0, 0, 0, 1])];
    // three requests make one read of the first boot (the boot's start, its events), the next ones find another boot
    const { memory, setStatus, lines } = await run((n) => (n <= 2 ? first : second));
    expect(lines.at(-1)).toContain('restarted');
    expect(setStatus).toHaveBeenCalledWith(1);
    expect(memory.save).toHaveBeenLastCalledWith({ last: first[1], boot: BOOT });
  });

  it('ends after the seconds of the session clock and reads once more', async () => {
    let now = 0;
    let reads = 0;
    const source = session(() => {
      reads += 1;
      return [BOOT, ...(now >= 2000 ? [ev(2, 'MENU', [1])] : [])];
    });
    // a clock that passes the time of each pause at once
    source.clock = { now: async () => now, pause: async (ms) => void (now += ms), wall: true };
    const shown = [];
    await follow(
      source,
      { out: path.join(dir, 'timed.log'), intervalMs: 60_000, once: false, from: 0, seconds: 2 },
      {
        memory: { load: async () => undefined, save: async () => {} },
        signal: new AbortController().signal,
        emulated: false,
        setStatus: vi.fn(),
        log: () => {},
        error: () => {},
        shown: (seq) => shown.push(seq),
      },
    );
    expect(shown).toEqual([1, 2]);
    expect(reads).toBeGreaterThan(1);
  });

  it('stops when the device stops answering', async () => {
    const { setStatus, lines } = await run((n) => {
      if (n > 2) throw new Error('no reply from the device');
      return [BOOT];
    });
    expect(lines.at(-1)).toContain('stopped answering');
    expect(setStatus).toHaveBeenCalledWith(1);
  });
});

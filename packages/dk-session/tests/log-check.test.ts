// The log check over a fake log and a fake memory: the rule (what is a warning, an error, what fails), the span since the last command, a restart, lost events
// and the debug module that is gone.
import assert from 'node:assert/strict';
import { test } from 'vitest';
import {
  LogCheck,
  debugModuleState,
  failed,
  parseExpect,
  reportLines,
  type DkInfoFull,
  type DkLogEvent,
  type LogMemory,
  type LogPosition,
} from '@digi/dk-session';
import { LOG_KIND } from '@digi/dk-session/gen_proto';
import { FakeClock } from './fake-clock.ts';

const LEVEL_WARN = 1 << 1;
const ERROR = 1;
const INFO = 2 << 1;

class FakeRuntime {
  events: DkLogEvent[] = [];
  next = 1;
  ring = 1000;
  sink = true;
  boot: Partial<DkInfoFull['boot']> | undefined;
  add(kind: keyof typeof LOG_KIND, args: number[] = [], flags = INFO): void {
    this.events.push({
      seq: this.next++,
      time: this.next * 10,
      kind: LOG_KIND[kind],
      flags,
      args: [...args, 0, 0, 0, 0, 0].slice(0, 5),
    });
    while (this.events.length > this.ring) this.events.shift();
  }
  boots = 0;
  restartsAsked = 0;
  restart(): void {
    this.events = [];
    this.next = 1;
    this.add('BOOT_START', [1, 2, 3, this.next, 9 + ++this.boots * 1000]);
  }
  async logPage(from: number): Promise<[number, number, DkLogEvent[]]> {
    if (this.failPages) throw new Error('link closed');
    const oldest = this.events[0]?.seq ?? 0;
    const newest = this.events.at(-1)?.seq ?? 0;
    return [oldest, newest, this.events.filter((e) => e.seq >= from).slice(0, 5)];
  }
  failInfo = false;
  failPages = false;
  async info(): Promise<DkInfoFull> {
    if (this.failInfo) throw new Error('INFO timed out');
    return { log_sink: this.sink, safe_mode: false, boot: this.boot } as unknown as DkInfoFull;
  }
}

class Memory implements LogMemory {
  position: LogPosition | undefined;
  async load() {
    return this.position;
  }
  async save(p: LogPosition) {
    this.position = p;
  }
}

const check = (rt: FakeRuntime, memory: Memory, expect = new Set<string>(), required = false) =>
  new LogCheck({ source: rt, memory, clock: new FakeClock(), expect, settleMs: 500, required });

const run = async (rt: FakeRuntime, memory: Memory, work: () => void, expect?: Set<string>, required = false) => {
  const c = check(rt, memory, expect, required);
  await c.begin();
  work();
  return c.end();
};

test('a quiet command prints nothing and passes', async () => {
  const rt = new FakeRuntime();
  rt.restart();
  const report = await run(rt, new Memory(), () => rt.add('UI_FIRST'));
  assert.deepEqual(reportLines(report), []);
  assert.equal(failed(report), false);
});

test('an error flag, a crash record and a refused module load fail the command; a warn level only warns', async () => {
  const rt = new FakeRuntime();
  rt.restart();
  const report = await run(rt, new Memory(), () => {
    rt.add('UPLOAD', [0x10, 0xfffffff9], ERROR);
    rt.add('CRASH_FOUND', [0x1000, 4, 0, 0, 0]);
    rt.add('CRASH_REG', [0, 1, 2, 3, 4], ERROR);
    rt.add('MOD_LOAD', [0, 0xffffffd0, 0x64656275, 0x67000000, 0]);
    rt.add('MOD_LOG', [0, 0, 0, 0, 0], LEVEL_WARN);
  });
  const kinds = report.during.findings.map((f) => `${f.severity} ${f.kind}`);
  assert.deepEqual(kinds, ['error UPLOAD', 'error CRASH_FOUND', 'error MOD_LOAD', 'warning MOD_LOG']);
  assert.equal(failed(report), true);
  assert.match(reportLines(report).join('\n'), /MOD_LOAD.*debug not loaded/);
});

test('an expected kind is shown and does not fail; a kind that is not expected still does', async () => {
  const rt = new FakeRuntime();
  rt.restart();
  const work = () => {
    rt.add('UPLOAD', [0x10, 0xfffffff9], ERROR);
    rt.add('SAFE', [3, 1, 1, 0, 0], ERROR);
  };
  const some = await run(rt, new Memory(), work, parseExpect('UPLOAD'));
  assert.deepEqual(
    some.failing.map((f) => f.kind),
    ['SAFE'],
  );
  const all = await run(rt, new Memory(), work, parseExpect('UPLOAD,SAFE'));
  assert.equal(failed(all), false);
  assert.match(reportLines(all).join('\n'), /\(expected\)/);
  assert.throws(() => parseExpect('NOT_A_KIND'), /not a log kind/);
});

test('the next command reports what happened since the last one, and a restart in between', async () => {
  const rt = new FakeRuntime();
  rt.restart();
  const memory = new Memory();
  await run(rt, memory, () => rt.add('UI_FIRST'));
  // between the commands: an error, then the device restarts and logs a refused module
  rt.add('UPLOAD', [0x10, 0xfffffff9], ERROR);
  rt.restart();
  rt.add('MOD_LOAD', [0, 0xffffffd0, 0x64656275, 0x67000000, 0], ERROR);
  const report = await run(rt, memory, () => undefined);
  assert.equal(report.since?.restarted, true);
  assert.deepEqual(
    report.since.findings.map((f) => f.kind),
    ['MOD_LOAD'],
  );
  assert.equal(failed(report), false, 'what happened between two commands is reported and does not fail this one');
  assert.match(reportLines(report)[0]!, /since the last command: the runtime restarted/);
});

test('a restart the command asked for is no warning, and one it did not ask for is', async () => {
  const rt = new FakeRuntime();
  rt.restart();
  const lines = async (asked: boolean) => {
    const report = await run(rt, new Memory(), () => {
      if (asked) rt.restartsAsked += 1;
      rt.restart();
    });
    assert.equal(report.during.restarted, true);
    return reportLines(report);
  };
  assert.deepEqual(await lines(true), []);
  // the same session: the restart that an earlier command asked for does not excuse this one
  assert.deepEqual(await lines(false), ['warning during the command: the runtime restarted']);
});

test('lost events between two commands are reported', async () => {
  const rt = new FakeRuntime();
  rt.restart();
  rt.ring = 5;
  const memory = new Memory();
  await run(rt, memory, () => undefined);
  for (let i = 0; i < 30; i++) rt.add('UI_FIRST');
  const report = await run(rt, memory, () => undefined);
  assert.ok((report.since?.lost ?? 0) > 0);
  assert.match(reportLines(report).join('\n'), /ring lost \d+ events/);
});

test('a restart during the command is read from the start of the new boot', async () => {
  const rt = new FakeRuntime();
  rt.restart();
  const report = await run(rt, new Memory(), () => {
    rt.restart();
    rt.add('MOD_LOAD', [0, 0xffffffd0, 0x64656275, 0x67000000, 0], ERROR);
  });
  assert.equal(report.during.restarted, true);
  assert.equal(failed(report), true);
});

test('without the debug module the check says why in one line and does not fail', async () => {
  const rt = new FakeRuntime();
  rt.sink = false;
  rt.boot = { reason: 0, coreCause: 0, selected: 3, loaded: 2, results: [0, -48, 0] } as DkInfoFull['boot'];
  const report = await run(rt, new Memory(), () => undefined);
  assert.equal(failed(report), false);
  const lines = reportLines(report);
  assert.equal(lines.length, 1);
  assert.match(lines[0]!, /debug module.*not loaded: 1 of 3.*refused at boot: E_CONTRACT \(-48\)/);
});

test('a debug module that was loaded at the start and is gone at the end fails the command', async () => {
  const rt = new FakeRuntime();
  rt.restart();
  const report = await run(rt, new Memory(), () => {
    rt.sink = false;
    rt.boot = { reason: 0, coreCause: 0, selected: 2, loaded: 1, results: [-48, 0] } as DkInfoFull['boot'];
  });
  assert.deepEqual(
    report.failing.map((f) => f.kind),
    ['DEBUG_MODULE'],
  );
});

test('the reason without a refused module', () => {
  assert.match(debugModuleState({ log_sink: false, safe_mode: false }).reason!, /not on the card/);
});

test('a start that could not anchor reports what the log holds as since the last command, never as the command, and does not fail', async () => {
  const rt = new FakeRuntime();
  rt.restart();
  rt.add('UPLOAD', [0x10, 0xfffffff9], ERROR);
  const c = check(rt, new Memory());
  rt.failInfo = true;
  await c.begin();
  rt.failInfo = false;
  rt.add('UI_FIRST');
  const report = await c.end();
  assert.equal(report.during.events, 0);
  assert.deepEqual(
    report.since?.findings.map((f) => f.kind),
    ['UPLOAD'],
  );
  assert.equal(failed(report), false);
  assert.match(reportLines(report).join('\n'), /could not be read when the command started/);
});

test('a log that cannot be read is a note and never a failed command', async () => {
  const rt = new FakeRuntime();
  rt.restart();
  const c = check(rt, new Memory());
  await c.begin();
  rt.failPages = true;
  const report = await c.end();
  assert.equal(failed(report), false);
  assert.match(reportLines(report).join('\n'), /could not read the log: link closed/);
  rt.failInfo = true;
  const again = check(rt, new Memory());
  await again.begin();
  assert.equal(failed(await again.end()), false);
});

test('a required debug module that is not loaded is an error, expectable by DEBUG_MODULE; otherwise a note', async () => {
  const rt = new FakeRuntime();
  rt.sink = false;
  const report = await run(rt, new Memory(), () => undefined, undefined, true);
  assert.deepEqual(
    report.failing.map((f) => f.kind),
    ['DEBUG_MODULE'],
  );
  assert.equal(reportLines(report).length, 1);
  const expected = await run(rt, new Memory(), () => undefined, parseExpect('DEBUG_MODULE'), true);
  assert.equal(failed(expected), false);
  assert.match(reportLines(expected).join('\n'), /\(expected\)/);
});

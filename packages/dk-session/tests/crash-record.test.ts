import { readFileSync } from 'node:fs';
import { expect, test } from 'vitest';
import { LOG_KIND } from '../src/gen_proto.ts';
import { latestRecord, parseLogPage, recordLines, type DkLogEvent } from '../src/index.ts';

const ev = (seq: number, kind: keyof typeof LOG_KIND, args: number[] = []): DkLogEvent => ({
  seq,
  time: seq,
  kind: LOG_KIND[kind],
  flags: 1,
  args: Array.from({ length: 5 }, (_, i) => args[i] ?? 0),
});

test('the newest record is the one shown; a record with a bad CRC only when there is no other', () => {
  const cpu = ev(1, 'CRASH_FOUND');
  const dsp = ev(2, 'FAULT_FOUND', [2]);
  const panic = ev(3, 'FAULT_FOUND', [3]);
  const bad = ev(4, 'CRASH_FOUND', [0, 0, 0, 0, 0xbad]);
  expect(latestRecord([])).toBeNull();
  // the fault event of a CPU crash is not a record of its own
  expect(latestRecord([cpu, ev(2, 'FAULT_FOUND', [1])])).toEqual({ kind: 'cpu', at: 0 });
  expect(latestRecord([cpu, dsp])).toEqual({ kind: 'dsp', at: 1 });
  expect(latestRecord([cpu, dsp, panic])).toEqual({ kind: 'panic', at: 2 });
  expect(latestRecord([dsp, cpu])).toEqual({ kind: 'cpu', at: 1 });
  expect(latestRecord([cpu, bad])).toEqual({ kind: 'cpu', at: 0 });
  expect(latestRecord([bad])).toEqual({ kind: 'corrupt', at: 0 });
});

/** The events of one crash as LOG replied them (how it was recorded: the fixture's `how`). */
function recorded(): DkLogEvent[] {
  const { events } = JSON.parse(
    readFileSync(new URL('../../../tests/fixtures/protocol/crash-record-log.json', import.meta.url), 'utf8'),
  ) as { events: string[] };
  const head = Buffer.alloc(9);
  head[8] = events.length;
  return parseLogPage(Buffer.concat([head, ...events.map((e) => Buffer.from(e, 'hex'))]))[2];
}

test('a recorded emulator crash is read whole, although other events lie between its parts', () => {
  const events = recorded();
  const record = latestRecord(events)!;
  expect(record.kind).toBe('cpu');
  const text = recordLines('cpu', events, record.at).join('\n');
  expect(text).toContain('vector 4 (illegal instruction)');
  expect(text).toContain('pc 44fb9db4');
  expect(text).toContain("in module 'test/dyn-cra' (index 0); during tick");
  expect(text).toMatch(/d0 [0-9a-f]{8}/);
  expect(text).toContain('stack from a7:');
  expect(text).toContain('events before the crash (oldest first):');
  expect(text).toMatch(/MOD_LOG +msg=crash-after/);
});

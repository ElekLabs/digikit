// Which record of a boot's log `wb log crash` shows: the last CPU crash, stopped DSP or CPU panic. Its text is `recordLines` (runtime-log.ts).
import { LOG_KIND } from './gen_proto.ts';
import type { DkLogEvent } from './dkupload-core.ts';
import type { Fault } from './fault.ts';

/** The `time` word of a CRASH_FOUND whose record failed its CRC. */
const BAD_CRC = 0xbad;

export type LatestRecord =
  | { kind: Fault['kind']; at: number }
  /** A crash record was found at the boot and failed its CRC; no other record is in the log. */
  | { kind: 'corrupt'; at: number };

/** The record that starts at the event, or null. The one rule: `latestRecord` and `faultDetail` (runtime-log.ts) use it. */
export function recordStart(e: DkLogEvent): Fault['kind'] | 'corrupt' | null {
  if (e.kind === LOG_KIND.CRASH_FOUND) return e.args[4] === BAD_CRC ? 'corrupt' : 'cpu';
  if (e.kind !== LOG_KIND.FAULT_FOUND) return null;
  const kind = e.args[0]! & 0xff;
  return kind === 2 ? 'dsp' : kind === 3 ? 'panic' : null;
}

/** The newest record in an ordered run of the log, or null. */
export function latestRecord(events: readonly DkLogEvent[]): LatestRecord | null {
  let found: LatestRecord | null = null;
  let corrupt: LatestRecord | null = null;
  for (const [at, e] of events.entries()) {
    const kind = recordStart(e);
    if (kind === 'corrupt') corrupt = { kind, at };
    else if (kind) found = { kind, at };
  }
  return found ?? corrupt;
}

export const corruptRecordText = (seq: number): string =>
  `a crash record was found at the boot (event ${seq}) but it failed its CRC`;

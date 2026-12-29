// `wb log follow`: poll the log and write each new event to the terminal and to a file, until it is interrupted, the device restarts or it
// stops answering, or after `seconds` of the session's clock. The cursor is `LogCursor` (packages/dk-session), the lines and the file are the desktop's.
import { appendFileSync, mkdirSync } from 'node:fs';
import path from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
import {
  LogCursor,
  eventFileLines,
  eventLine,
  hasCap,
  isoLocal,
  logGapText,
  moduleNames,
  runtimeEvent,
  waitClock,
} from '../../packages/dk-session/src/index.ts';
import { LOG_LEVELS } from '../../packages/dk-session/src/gen_proto.ts';
import { errorText } from '../../packages/error-text/src/index.ts';
import { LogMark, missedLines } from './wb_log_mark.mjs';

/** A request to a device that is not answered in this time, three times over, ends the follow. */
const DEVICE_WAIT = { timeoutMs: 5000, retries: 2 };

export const NO_DEBUG_MODULE = 'the debug module (digikit/debug) is not loaded: no log, no peek';

/** The record index of the module `name`: a name of `names` (source -> name, record index + 1) or a record index 0 to 7. */
export function moduleRecord(name, ...names) {
  for (const map of names) for (const [source, n] of map) if (n === name) return source - 1;
  if (/^[0-7]$/.test(name)) return Number(name);
  throw new Error(`no module "${name}" (give its name as the log shows it, or its record index 0 to 7)`);
}

/** The display filter of `follow`: errors always pass the level; `source` (record index + 1) and `from` limit the events. */
export function shows({ level, source, from = 0 }, d) {
  if (d.seq < from) return false;
  if (source !== undefined && d.source !== source) return false;
  if (level === undefined) return true;
  if (d.error) return true;
  return LOG_LEVELS.indexOf(d.level) <= level;
}

/**
 * `options`: `out` (the file), `intervalMs`, `once`, `from`, `level`, `module` (name or record index), `seconds` (ends the follow after that
 * time on the session's clock: emulated time on the emulator). `signal` ends the follow. `memory` is the saved position of the target
 * (LogMemory). `emulated`: the target is the emulator (its waits count emulated time). `shown` is told the sequence number of each event printed.
 */
export async function follow(session, options, { memory, signal, emulated, setStatus, log, error, shown: tell }) {
  if (!hasCap(await session.info(), 'LOG')) throw new Error(NO_DEBUG_MODULE);
  const out = path.resolve(options.out);
  mkdirSync(path.dirname(out), { recursive: true });
  const write = (...lines) => appendFileSync(out, lines.map((l) => `${l}\n`).join(''));
  const note = (text) => {
    log(`# ${text}`);
    write(`# ${text}`);
  };
  const probe = (run) => (emulated ? session.probe(run) : run(DEVICE_WAIT));
  const cursor = new LogCursor(session, { probe });
  cursor.fromBoot();
  const saved = await memory.load();
  const mark = new LogMark(saved);
  const names = new Map();
  const filter = { level: options.level, from: options.from };
  error(`# writing ${out}`);
  write(`# wb log follow, started ${isoLocal(Date.now(), false)}`);
  let ends = signal;
  if (options.seconds !== undefined) {
    const timeUp = new AbortController();
    const up = () => timeUp.abort();
    // a clock that stands still (a stopped emulator) ends the follow as the time does
    waitClock(session.clock, options.seconds * 1000).then(up, up);
    ends = AbortSignal.any([signal, timeUp.signal]);
  }
  for (let first = true; ; first = false) {
    let batch;
    try {
      if (first) for (const line of await missedLines(session, saved, probe)) note(line);
      batch = await cursor.read();
    } catch (e) {
      note(`the device stopped answering: ${errorText(e)}`);
      setStatus(1);
      return;
    }
    const { events, newBoot, lost } = batch;
    if (newBoot) {
      note('the device restarted: following stops here (run follow again)');
      setStatus(1);
      return;
    }
    if (first && options.module !== undefined) filter.source = moduleRecord(options.module, moduleNames(events)) + 1;
    if (lost > 0 && events.length) note(logGapText(lost, events[0].seq));
    const shown = new Set();
    for (const e of events) {
      for (const [source, name] of moduleNames([e])) names.set(source, name);
      const d = runtimeEvent(e);
      if (!shows(filter, d)) continue;
      shown.add(e);
      tell?.(e.seq);
      const line = eventLine(d, names);
      log(line);
      write(...eventFileLines(line, d, Date.now()));
    }
    const position = mark.see(events, cursor.position().boot, (e) => shown.has(e));
    if (position) await memory.save(position);
    if (options.once || ends.aborted) return;
    // an end during the pause: one more read, so that what the last interval logged is shown
    await sleep(options.intervalMs, undefined, { signal: ends }).catch(() => {});
  }
}

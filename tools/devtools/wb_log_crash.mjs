// `wb log crash`: the last crash record the runtime found at its boot (from the log) and the fault it keeps on the card (`dk/fault`). The text
// is the desktop's (`recordLines`, `faultRows`, packages/dk-session).
import {
  FAULT_KEY,
  LogCursor,
  corruptRecordText,
  decodeFault,
  faultRows,
  hasCap,
  latestRecord,
  moduleNames,
  readSettingsRecordIfPresent,
  recordLines,
  settingsValue,
} from '../../packages/dk-session/src/index.ts';
import { LOG_KIND } from '../../packages/dk-session/src/gen_proto.ts';
import { errorText } from '../../packages/error-text/src/index.ts';
import { LogMark, missedLines } from './wb_log_mark.mjs';

const TITLE = { cpu: 'cpu crash', dsp: 'dsp stopped', panic: 'cpu panic' };
const FAULT_KIND = { cpu: 1, dsp: 2, panic: 3 };

/** The lines of the newest record in `events`, or null when there is none. */
export function crashLines(events, resolve) {
  const record = latestRecord(events);
  if (!record) return null;
  if (record.kind === 'corrupt') return [corruptRecordText(events[record.at].seq)];
  const [head, ...rest] = recordLines(record.kind, events, record.at, moduleNames(events), resolve);
  return [`${TITLE[record.kind]} ${head}`, ...rest];
}

/**
 * Whether `wb log crash` printed the finding `event`: the first event of the record, the CRASH_MOD events that name its module, and the
 * runtime's own fault event of the same kind.
 */
export function crashShows(events) {
  const record = latestRecord(events);
  const first = record && events[record.at];
  return (event) =>
    !!first &&
    (event === first ||
      (event.kind === LOG_KIND.CRASH_MOD && event.seq > first.seq) ||
      (event.kind === LOG_KIND.FAULT_FOUND && (event.args[0] & 0xff) === FAULT_KIND[record.kind]));
}

async function keptFault(session) {
  const record = await readSettingsRecordIfPresent(session);
  const value = record && settingsValue(record, FAULT_KEY);
  return value ? decodeFault(value) : null;
}

/** `names(session)` gives the address resolver of `--image`, or is absent. */
export async function crash(session, { names }, { memory, log, error }) {
  const info = await session.info();
  const hasLog = hasCap(info, 'LOG');
  const cursor = new LogCursor(session);
  cursor.fromBoot();
  const saved = await memory.load();
  if (hasLog) for (const line of await missedLines(session, saved)) error(line);
  const events = hasLog ? (await cursor.read()).events : [];
  let resolve;
  if (names && hasCap(info, 'PEEK')) {
    try {
      resolve = await names(session);
    } catch (e) {
      error(`no names: ${errorText(e)}`);
    }
  } else if (names) error('no names: they need PEEK of the debug module (digikit/debug)');
  const lines = crashLines(events, resolve);
  if (lines) for (const line of lines) log(line);
  else
    log(
      hasLog
        ? 'no crash record in the log (the last boot did not follow a crash, or the ring has overwritten it)'
        : 'the debug module (digikit/debug) is not loaded: only the kept fault record is available',
    );
  try {
    const kept = await keptFault(session);
    if (kept) {
      log('kept on the card (settings key dk/fault):');
      log(`  ${faultRows(kept).join(' | ')}`);
      log(`  ${JSON.stringify(kept)}`);
    }
  } catch (e) {
    error(`could not read the kept fault record: ${errorText(e)}`);
  }
  if (!hasLog) return;
  const position = new LogMark(saved).see(events, cursor.position().boot, crashShows(events));
  if (position) await memory.save(position);
}

// The log check of a command line tool: one rule for what counts as a warning or an error in the runtime's log, and what makes a command fail.
// A command that talks to a runtime calls `begin` first (the position of the log), does its work, and calls `end`: the report names what the log said during
// the command and what happened since the last command (a restart in between, events the ring lost), and the position is kept for the next command.
// The reading is the `LogCursor` of runtime-events.ts (anchor, new boot, lost events); this file adds the rule and the memory between runs. Pure: the log, the
// memory and the clock are passed in, so host tests run it over fakes (tests/log-check.test.ts). No new daemon and no background watcher: the log is read
// when a command starts and when it ends.
//
// The rule (`classify`):
//   error    an event with the error flag or the error level, a crash or fault record, a refused or failed module load (MOD_LOAD, MOD_DSP below 0), a safe or
//            core-only boot (SAFE; INFO says it when the log does not exist)
//   warning  an event at the warn level, a restart or lost events since the last command
// A command fails (`failed`) when the log of the command has an error that the caller did not expect. The caller names an expected error by its log kind
// (`parseExpect`), never by a blanket switch. Events since the last command are reported and never fail a command that did not cause them.
// A command whose start could not anchor the log (INFO failed, no log sink yet) cannot tell its own events from older ones: what the log holds is reported as
// since the last command, with one note, and never fails it. A failure to READ the log (an INFO or a page that throws, a memory that cannot save) is a note of
// the report (`notes`) and never a failed command: `begin` and `end` do not throw, and every tool relies on that one rule.
import { LOG_KIND, LOG_LEVELS, LOAD_STATUS } from './gen_proto.ts';
import { describeSafeBoot } from './boot-report.ts';
import type { DkInfoFull, DkLogEvent, Quick } from './dkupload-core.ts';
import {
  eventText,
  loadFailureText,
  moduleNames,
  runtimeEvent,
  type AddrNamer,
  type RuntimeEvent,
} from './runtime-log.ts';
import { LogCursor, type LogPageSource, type LogPosition } from './runtime-events.ts';
import type { Clock } from './waits.ts';

const errorMessage = (e: unknown): string => (e instanceof Error ? e.message : String(e));

export type Severity = 'warning' | 'error';

/** The module id of the debug module: the log, PEEK and LOGCFG exist only while it is loaded. */
export const DEBUG_MODULE = 'digikit/debug';

/** Findings that are no log kind: the debug module is gone after a restart. */
export const DEBUG_MODULE_KIND = 'DEBUG_MODULE';

/** The events that only carry the detail of a record (registers, stack, tail, DSP words): the full log keeps them, the lines do not. */
const DETAIL_KINDS: ReadonlySet<number> = new Set([
  LOG_KIND.CRASH_REG,
  LOG_KIND.CRASH_STACK,
  LOG_KIND.CRASH_TAIL,
  LOG_KIND.CRASH_DETAIL,
  LOG_KIND.DSP_DIAG,
]);

/** The kinds that are an error whatever flags they carry. */
const ALWAYS_ERROR: ReadonlySet<number> = new Set([
  LOG_KIND.CRASH_FOUND,
  LOG_KIND.FAULT_FOUND,
  LOG_KIND.SAFE,
  LOG_KIND.CARD_REFUSED,
  LOG_KIND.CARD_GUARD_REFUSED,
]);

/** What an event counts as, or null for an event that is no finding. The one rule. */
export function classify(ev: RuntimeEvent): Severity | null {
  if (DETAIL_KINDS.has(ev.kind_id)) return null;
  if (ALWAYS_ERROR.has(ev.kind_id) || ev.error || ev.level === 'error') return 'error';
  if ((ev.kind === 'MOD_LOAD' || ev.kind === 'MOD_DSP') && Number(ev.fields.result) < 0) return 'error';
  if (ev.level === LOG_LEVELS[1]) return 'warning';
  return null;
}

/** One line of the report: a finding of the log (or of INFO, or of the gap between two commands). */
export interface LogFinding {
  severity: Severity;
  /** The log kind (`MOD_LOAD`), or `DEBUG_MODULE`. */
  kind: string;
  /** The sequence number of the event, or null for a finding that is no event. */
  seq: number | null;
  line: string;
  /** The caller named this kind as expected: the line is shown and does not fail the command. */
  expected: boolean;
}

/** The log kinds a caller may expect: every kind of the runtime's log and the two findings that are no event. */
export function parseExpect(text: string | undefined): Set<string> {
  const out = new Set<string>();
  for (const name of (text ?? '').split(',').filter(Boolean)) {
    if (!(name in LOG_KIND) && name !== DEBUG_MODULE_KIND)
      throw new Error(
        `--expect-log ${name}: not a log kind (a kind of the runtime log such as MOD_LOAD, SAFE, UPLOAD, or ${DEBUG_MODULE_KIND})`,
      );
    out.add(name);
  }
  return out;
}

function findingOf(ev: RuntimeEvent, severity: Severity, text: string, expect: ReadonlySet<string>): LogFinding {
  return {
    severity,
    kind: ev.kind,
    seq: ev.seq,
    line: `${severity.padEnd(7)} #${ev.seq} ${ev.t.toFixed(3)}s ${text}`,
    expected: expect.has(ev.kind),
  };
}

/** The findings of `events` (an ordered run of the log), one per event, with the module names of the run. */
export function findingsOf(
  events: readonly DkLogEvent[],
  expect: ReadonlySet<string> = new Set(),
  resolve?: AddrNamer,
): LogFinding[] {
  const names = moduleNames([...events]);
  const out: LogFinding[] = [];
  for (const e of events) {
    const ev = runtimeEvent(e);
    const severity = classify(ev);
    if (!severity) continue;
    let text = eventText(ev, names, resolve);
    if (ev.kind === 'MOD_LOAD' && Number(ev.fields.result) < 0)
      text += `  (${loadFailureText({ name: String(ev.fields.name), result: Number(ev.fields.result) })})`;
    else if (ev.kind === 'MOD_DSP' && Number(ev.fields.result) < 0)
      text += `  (${LOAD_STATUS.find(([code]) => code === Number(ev.fields.result))?.[2] ?? 'DSP part not loaded'})`;
    out.push(findingOf(ev, severity, text, expect));
  }
  return out;
}

/** Whether the debug module's log exists, and when it does not, why (what INFO shows). */
export interface DebugModuleState {
  loaded: boolean;
  reason?: string;
}

/** The state of the debug module from an INFO reply: the log sink flag, and without it the reasons INFO knows (core-only, safe, a refused module of the boot). */
export function debugModuleState(info: Pick<DkInfoFull, 'log_sink' | 'safe_mode' | 'boot'>): DebugModuleState {
  if (info.log_sink) return { loaded: true };
  const parts: string[] = [];
  const safe = describeSafeBoot(info);
  if (safe) parts.push(safe.summary);
  const refused = (info.boot?.results ?? []).filter((r) => r < 0);
  if (refused.length) {
    const text = [...new Set(refused)]
      .map((r) => `${LOAD_STATUS.find(([code]) => code === r)?.[1] ?? r} (${r})`)
      .join(', ');
    parts.push(`${refused.length} of ${info.boot?.selected} selected modules were refused at boot: ${text}`);
  } else if (!safe) parts.push('it is not on the card selection, or not on the card');
  return { loaded: false, reason: parts.join('; ') };
}

/** The INFO finding of a safe or core-only boot (the log does not exist then, or does not say it twice). */
function safeFinding(info: Pick<DkInfoFull, 'safe_mode' | 'boot'>, expect: ReadonlySet<string>): LogFinding | null {
  const safe = describeSafeBoot(info);
  return safe
    ? { severity: 'error', kind: 'SAFE', seq: null, line: `error   ${safe.summary}`, expected: expect.has('SAFE') }
    : null;
}

/** What the log check keeps between two commands of one target (a daemon run directory or a device port). */
export interface LogMemory {
  load(): Promise<LogPosition | undefined>;
  save(position: LogPosition): Promise<void>;
}

/** What the log check needs of the runtime: INFO and the log pages. */
export interface LogCheckSource extends LogPageSource {
  info(quick?: Quick): Promise<DkInfoFull>;
  /** How many RESTARTs of this source the runtime accepted so far; the check compares the start and the end of its command. */
  readonly restartsAsked?: number;
}

/** What happened in one span of the log: since the last command, or during this one. */
export interface LogSpan {
  /** The runtime restarted in this span (a new boot began). */
  restarted: boolean;
  /** The command itself asked for that restart (`LogCheckSource.restartsAsked`): no warning. */
  asked?: boolean;
  /** The events the ring dropped before they were read. */
  lost: number;
  events: number;
  findings: LogFinding[];
}

export interface LogReport {
  debugModule: DebugModuleState;
  /** The span since the previous command of this target, or null when there is none on record (the first command, or the debug module was not loaded). */
  since: LogSpan | null;
  /** The span of this command. */
  during: LogSpan;
  /** The errors of this command that the caller did not expect: the reason for a non-zero exit. */
  failing: LogFinding[];
  /** Lines about the check itself (the log could not be read, or could not be anchored): shown, never an error. */
  notes: string[];
  /** The decoded text lines of the events read in this command, for the file beside the command's other output. */
  full: string[];
}

/** Whether the command fails: the log of the command has an unexpected error. The one rule of the exit code. */
export const failed = (report: LogReport): boolean => report.failing.length > 0;

/** The lines a tool prints, one per finding, then one line for the debug module when it is not loaded. Nothing is printed for a quiet log. */
export function reportLines(report: LogReport): string[] {
  const out: string[] = [];
  const gap = (label: string, s: LogSpan | null) => {
    if (!s) return;
    if (s.restarted && !s.asked) out.push(`warning ${label}: the runtime restarted`);
    if (s.lost > 0) out.push(`warning ${label}: the log ring lost ${s.lost} events before they were read`);
    for (const f of s.findings)
      out.push(
        `${f.line}${f.expected ? '  (expected)' : ''}${label === 'since the last command' ? '  [since the last command]' : ''}`,
      );
  };
  for (const n of report.notes) out.push(`log: ${n}`);
  gap('since the last command', report.since);
  gap('during the command', report.during);
  // the missing debug module that is an error has its own line already
  if (!report.debugModule.loaded && !report.during.findings.some((f) => f.kind === DEBUG_MODULE_KIND))
    out.push(`log: the debug module (digikit/debug) is not loaded: ${report.debugModule.reason}; the log was not read`);
  return out;
}

export interface LogCheckOptions {
  source: LogCheckSource;
  memory: LogMemory;
  /** Time for the wait for the debug module after a restart. */
  clock: Clock;
  expect?: ReadonlySet<string>;
  /** Names for the addresses of a record (crash PC); the lines keep hex without it. */
  resolve?: () => Promise<AddrNamer | undefined>;
  /** The `probe` of a `LogCursor` (an emulated clock). */
  probe?: <T>(run: (quick: Quick) => Promise<T>) => Promise<T>;
  /** Milliseconds the end of a command waits for the debug module that was loaded at its start (a restart in between), default 8000. */
  settleMs?: number;
  /** The caller put the debug module on the card (dk:dev): its absence is an error (`DEBUG_MODULE`, expectable). Otherwise it is a note. */
  required?: boolean;
}

const emptySpan = (): LogSpan => ({ restarted: false, lost: 0, events: 0, findings: [] });

/** The report of two checks of one command (a kept daemon that was stopped for a boot, then the new one): the spans add, the failures of both count. */
export function mergeReports(earlier: LogReport, later: LogReport): LogReport {
  return {
    debugModule: later.debugModule,
    since: earlier.since ?? later.since,
    during: {
      restarted: earlier.during.restarted || later.during.restarted,
      // asked only when no part of the command had a restart that nobody asked for
      asked: [earlier.during, later.during].every((s) => !s.restarted || s.asked),
      lost: earlier.during.lost + later.during.lost,
      events: earlier.during.events + later.during.events,
      findings: [...earlier.during.findings, ...later.during.findings],
    },
    failing: [...earlier.failing, ...later.failing],
    notes: [...earlier.notes, ...later.notes],
    full: [...earlier.full, ...later.full],
  };
}

/**
 * The log check of one command. `begin` takes the position and reads what happened since the last command; `end` reads what the command caused, writes the
 * position to the memory and gives the report. Calling `end` twice reads on from the first.
 */
export class LogCheck {
  private readonly o: LogCheckOptions;
  private readonly cursor: LogCursor;
  private readonly expect: ReadonlySet<string>;
  private since: LogSpan | null = null;
  private sinceEvents: DkLogEvent[] = [];
  private startedLoaded = false;
  private started = false;
  private askedBefore = 0;
  /** The start knew where the log was: a kept position (the span since), the newest event, or the start of a boot. Without it `end` reports what it reads as since. */
  private anchored = false;
  private notes: string[] = [];

  constructor(options: LogCheckOptions) {
    this.o = options;
    this.cursor = new LogCursor(options.source, options.probe ? { probe: options.probe } : {});
    this.expect = options.expect ?? new Set();
  }

  private async span(events: DkLogEvent[], newBoot: boolean, lost: number): Promise<LogSpan> {
    const resolve = events.length ? await this.o.resolve?.().catch(() => undefined) : undefined;
    return { restarted: newBoot, lost, events: events.length, findings: findingsOf(events, this.expect, resolve) };
  }

  /**
   * Take the position. `fromBoot`: the runtime started for this command, so the log is read from the start of its boot and no earlier position counts.
   * Otherwise the position kept by the last command is the start of the span "since the last command" (no kept position: this command is the first on record).
   */
  /** INFO with the short wait of a probe: a device without the runtime answers nothing, and the check must not hold the command for the long wait. */
  private async info(): Promise<DkInfoFull | undefined> {
    try {
      return await this.o.source.info(true);
    } catch {
      return undefined;
    }
  }

  async begin({ fromBoot = false }: { fromBoot?: boolean } = {}): Promise<void> {
    this.started = true;
    this.askedBefore = this.o.source.restartsAsked ?? 0;
    try {
      const info = await this.info();
      if (fromBoot) {
        this.cursor.fromBoot();
        this.anchored = true;
        return;
      }
      this.startedLoaded = info?.log_sink === true;
      if (!info?.log_sink) return;
      const saved = await this.o.memory.load();
      if (!saved) {
        await this.cursor.fromNewest();
        this.anchored = true;
        return;
      }
      this.cursor.resume(saved);
      const r = await this.cursor.read();
      this.anchored = true;
      this.sinceEvents = r.events;
      this.since = await this.span(r.events, r.newBoot, r.lost);
    } catch (e) {
      this.notes.push(`could not take the position of the log: ${errorMessage(e)}`);
    }
  }

  async end(): Promise<LogReport> {
    if (!this.started) throw new Error('LogCheck.end before begin');
    let info = await this.info();
    // a debug module that was loaded at the start and is not now: a restart is under way (wait for it), or the new boot refused it
    if (!info?.log_sink && this.startedLoaded) {
      const start = await this.o.clock.now();
      while (!info?.log_sink && (await this.o.clock.now()) - start < (this.o.settleMs ?? 8000)) {
        await this.o.clock.pause(250);
        info = (await this.info()) ?? info;
      }
    }
    const debugModule: DebugModuleState = info
      ? debugModuleState(info)
      : { loaded: false, reason: 'INFO did not answer (no digikit runtime on the device, or it is not reachable)' };
    let during = emptySpan();
    let since = this.since;
    let sinceEvents = this.sinceEvents;
    let events: DkLogEvent[] = [];
    const notes = [...this.notes];
    if (debugModule.loaded) {
      try {
        const r = await this.cursor.read();
        if (this.anchored) {
          events = r.events;
          during = {
            ...(await this.span(events, r.newBoot, r.lost)),
            asked: (this.o.source.restartsAsked ?? 0) > this.askedBefore,
          };
        } else {
          // the start could not anchor: these events may be older than the command
          sinceEvents = r.events;
          since = await this.span(r.events, r.newBoot, r.lost);
          if (r.events.length || r.lost)
            notes.push(
              'the log could not be read when the command started: what it holds is reported as since the last command',
            );
        }
        await this.o.memory.save(this.cursor.position());
      } catch (e) {
        notes.push(`could not read the log: ${errorMessage(e)}`);
      }
    }
    const extra: LogFinding[] = [];
    const safe = info ? safeFinding(info, this.expect) : null;
    if (safe && !during.findings.some((f) => f.kind === 'SAFE')) extra.push(safe);
    if (!debugModule.loaded && (this.startedLoaded || this.o.required))
      extra.push({
        severity: 'error',
        kind: DEBUG_MODULE_KIND,
        seq: null,
        line: `error   the debug module (${DEBUG_MODULE}) ${this.startedLoaded ? 'was loaded when the command started and is not now' : 'is not loaded, and the command put it on the card'}: ${debugModule.reason}`,
        expected: this.expect.has(DEBUG_MODULE_KIND),
      });
    during = { ...during, findings: [...during.findings, ...extra] };
    return {
      debugModule,
      since,
      during,
      failing: during.findings.filter((f) => f.severity === 'error' && !f.expected),
      notes,
      full: [
        ...this.fullLines(sinceEvents, '# since the last command'),
        ...this.fullLines(events, '# during the command'),
      ],
    };
  }

  private fullLines(events: DkLogEvent[], title: string): string[] {
    if (events.length === 0) return [];
    const names = moduleNames(events);
    return [
      title,
      ...events.map((e) => {
        const ev = runtimeEvent(e);
        return `${String(ev.seq).padStart(6)} ${ev.t.toFixed(3).padStart(10)}s ${ev.level.padEnd(5)}${ev.error ? '!' : ' '}${eventText(ev, names)}`;
      }),
    ];
  }
}

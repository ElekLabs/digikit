// The desktop's own logic of the workbench Log drawer (no DOM, no Tauri; the entries, filters and copy text are workbench-core's, log/): the
// Source menu, the rule that opens the drawer by itself, the Save file, and the one-line texts of the events the app logs. Host tests: apps/desktop/ui/tests/log/log.test.ts.
import { errorText } from '@digi/error-text';
import { firmwarePatchSetLabel, hasFirmwareRuntime } from '@digi/workbench-core/firmware/firmware-image.ts';
import {
  APP_SOURCES,
  type LogEntry,
  type LogInput,
  type LogSource,
  type Origin,
} from '@digi/workbench-core/log/log-entry.ts';
import { originKey } from '@digi/workbench-core/log/log-filter.ts';
import { formatTime, levelMark, two } from '@digi/workbench-core/log/log-text.ts';
import type { RuntimePatch } from '@digi/workbench-core/runtime/runtime.ts';
import type { ReloadReport } from '@digi/workbench-core/runtime/reload.ts';
import type { FirmwareRun } from '@digi/workbench-core/firmware/env.ts';
import type { CardFolder, OverlayReset } from '../card/card-core.ts';
import { shortFolder } from '../card/card-core.ts';

export interface SourceOption {
  value: string;
  label: string;
  disabled?: boolean;
  title?: string;
}
export interface SourceGroup {
  label: string;
  options: SourceOption[];
}

/** What the Source menu needs to know of an origin. */
export interface OriginMenu {
  /** Something can be followed now (the emulator runs, the device is there and has the runtime log). */
  live: boolean;
  /** The origin has entries in the log. */
  logged: boolean;
  /** The modules it has loaded. */
  modules: string[];
}

/** The groups of the Source menu: App, Emulator, and the device on the MIDI port. A group with nothing to follow or show has one disabled option. */
export function sourceMenu(o: { emulator: OriginMenu; device: OriginMenu & { port?: string } }): SourceGroup[] {
  const origin = (name: Origin, m: OriginMenu, none: string): SourceOption[] =>
    m.live || m.logged
      ? [
          { value: originKey(name, 'all'), label: 'all' },
          ...(name === 'emulator'
            ? [{ value: 'emulator', label: 'emulator', title: 'Health, faults and stalls of the emulator' }]
            : []),
          { value: originKey(name, 'runtime'), label: 'runtime' },
          ...m.modules.map((module) => ({ value: originKey(name, { module }), label: module })),
        ]
      : [{ value: '', label: none, disabled: true }];
  return [
    { label: 'App', options: APP_SOURCES.map((value) => ({ value, label: value })) },
    { label: 'Emulator', options: origin('emulator', o.emulator, 'no runtime running') },
    {
      label: o.device.port ? `Device: MIDI ${o.device.port}` : 'Device',
      options: origin('device', o.device, o.device.port ? 'no runtime running' : 'no MIDI port'),
    },
  ];
}

/**
 * The drawer opens by itself for a failed reload, a failed build, and the app's own emulator errors (a guest fault, stall or DSP halt). Of the
 * runtime logs (origin `emulator` and `device`) only the `fault: …` entry the follower makes from dk/fault opens it; an error row does not
 * (it counts in the badge of the Log button). The follower makes each fault once, so a closed drawer stays closed until a new fault.
 */
export const autoOpens = (e: Pick<LogInput, 'source' | 'level' | 'text' | 'rt'>): boolean => {
  if (e.level !== 'error') return false;
  if (e.rt) return !e.rt.event && e.text.startsWith('fault:');
  return e.source === 'reload' || e.source === 'build' || e.source === 'emulator';
};

// ----- the file that Save writes -----

/** The local time as `2026-10-30T14:03:22.123` (what `dklog follow` writes as `host_time`); without the milliseconds when `withMs` is false. */
function isoLocal(at: number, withMs: boolean): string {
  const d = new Date(at);
  const day = `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())}`;
  const time = `${two(d.getHours())}:${two(d.getMinutes())}:${two(d.getSeconds())}`;
  return `${day}T${time}${withMs ? `.${String(d.getMilliseconds()).padStart(3, '0')}` : ''}`;
}

/** The suggested file name: `device-log-2026-10-30-1403.log`. */
export function saveName(now: number): string {
  const d = new Date(now);
  return `device-log-${isoLocal(now, false).slice(0, 10)}-${two(d.getHours())}${two(d.getMinutes())}.log`;
}

/**
 * The file Save writes, in the format of `tools/device/dklog.py follow`: a `# ` line with the readable text of each entry, and after it, for an
 * event of a runtime log, the event as one JSON object on a line of its own (the `event_dict` fields and `host_time`). `grep -v '^#'` gives
 * JSON lines. Entries of the app and notes are `# ` lines only (a detail follows on `# ` lines).
 */
export function saveText(entries: LogEntry[], now: number): string {
  const lines = [`# workbench log, saved ${isoLocal(now, false)}`];
  for (const e of entries) {
    if (e.rt?.event) {
      lines.push(`# ${e.rt.line ?? e.text}`, JSON.stringify({ ...e.rt.event, host_time: isoLocal(e.at, true) }));
      continue;
    }
    lines.push(`# ${formatTime(e.at)}  ${e.source}${levelMark(e.level)}  ${e.text}`);
    for (const l of (e.detail ?? '').trimEnd().split('\n')) if (l) lines.push(`#   ${l}`);
  }
  return `${lines.join('\n')}\n`;
}

// ----- the texts of the events -----

/** "248 ms", "2.3 s". */
export const duration = (ms: number): string => (ms < 1000 ? `${Math.round(ms)} ms` : `${(ms / 1000).toFixed(1)} s`);

/** A reload that worked. */
export function reloadEntry(report: ReloadReport): LogInput {
  const built = report.build?.built ?? [];
  const parts: string[] = [];
  if (built.length) parts.push(`built ${built.map((b) => b.id).join(', ')} (${duration(report.build?.ms ?? 0)})`);
  const took =
    report.ms !== undefined
      ? ` (${duration(report.ms)})`
      : report.seconds !== undefined
        ? ` (${duration(report.seconds * 1000)})`
        : '';
  const entry = (text: string): LogInput => {
    parts.push(text);
    return { source: 'reload', level: 'info', text: parts.join(' · ') };
  };
  switch (report.path) {
    case 'swap':
      return entry(`swapped ${report.bytes ?? 0} B in ${report.owners?.join(', ') || 'no module'}${took}`);
    case 'none':
      return entry(`nothing changed${took}`);
    case 'dsp':
      return entry(`DSP only, injected${took}`);
    case 'boot':
      return entry(`booted the new image, ${report.reason ?? 'the core changed'}${took}`);
  }
  // the report comes from the daemon: a path this workbench does not know is shown, not dropped
  const unknown: unknown = report.path;
  return entry(`finished with an unknown result ${errorText(unknown)}${took}`);
}

/** A reload that failed: `failure` is `reloadError(e)`. A build error is a `build` entry, the compiler output its detail. */
export function reloadFailureEntry(failure: { status: string; full: string }): LogInput {
  const text = failure.status.replace(/^Reload failed: /, '');
  const build = text.startsWith('build of');
  return {
    source: build ? 'build' : 'reload',
    level: 'error',
    text: build ? text : `failed: ${text}`,
    ...(failure.full ? { detail: failure.full.replace(/^Reload failed: /, '') } : {}),
  };
}

export interface FirmwareLoad {
  /** The file name. */
  name: string;
  device: string;
  version: string;
  /** The patch information of the booted image. */
  patch?: RuntimePatch | null;
  ms: number;
}

/** A firmware load or boot that worked. */
export function firmwareEntry(f: FirmwareLoad): LogInput {
  const info = { runtime: f.patch ?? null };
  const patchSet = f.patch === undefined ? 'patch set unknown' : firmwarePatchSetLabel(info);
  const runtime = f.patch !== undefined && !hasFirmwareRuntime(info) ? ' · no runtime' : '';
  return {
    source: 'firmware',
    level: 'info',
    text: `loaded ${f.name} · ${f.device} ${f.version} · ${patchSet}${runtime} · boot ${duration(f.ms)}`,
  };
}

/** One log entry for the Firmware page: a flash, a restore or a saved image (the result in the text, the end message as the detail). */
export const flashEntry = (run: FirmwareRun): LogInput => ({
  source: 'firmware',
  level: run.level,
  text: run.text,
  ...(run.detail ? { detail: run.detail } : {}),
});

export const failureEntry = (source: LogSource, what: string, error: string): LogInput => ({
  source,
  level: 'error',
  text: `${what} failed: ${error.split('\n')[0]}`,
  ...(error.includes('\n') ? { detail: error } : {}),
});

/** A card sync or folder change. */
export function cardEntry(what: string, c: CardFolder): LogInput {
  if (c.error) return { source: 'card', level: 'error', text: `${what}: ${c.error}` };
  const n = c.files.length;
  const where = c.folder ? shortFolder(c.folder) : 'no folder';
  const later = c.reload_needed ? ' · reload to use it' : '';
  return { source: 'card', level: 'info', text: `${what}: ${where} (${n} file${n === 1 ? '' : 's'})${later}` };
}

/** The saved card changes were set aside (`card.reset_overlay`): what moved and where. */
export function overlayResetEntry(r: OverlayReset): LogInput {
  if (!r.set_aside) return { source: 'card', level: 'info', text: 'reset card changes: there was nothing to reset' };
  return {
    source: 'card',
    level: 'info',
    text: `reset card changes: set aside ${r.overlay} as ${r.set_aside}; the firmware reloads without them`,
  };
}

// ----- emulator health -----

/** What the app last saw of the guest's health. */
export interface Health {
  error: string | null;
  stalled: boolean;
  halted: string | null;
}
export const healthStart = (): Health => ({ error: null, stalled: false, halted: null });

/** A health reading; a field that is left out was not read this time. */
export interface HealthReading {
  error?: string | null;
  stalled?: boolean;
  halted?: string | null;
  /** The stall threshold in emulated ms. */
  stallMs?: number;
}

/** The entries for what changed since `prev`, and the new state. A fault, stall or halt is logged once, when it starts. */
export function healthChanges(prev: Health, now: HealthReading): { health: Health; entries: LogInput[] } {
  const health = { ...prev };
  const entries: LogInput[] = [];
  const error = (text: string) => entries.push({ source: 'emulator', level: 'error', text });
  if (now.error !== undefined) {
    const e = now.error || null;
    if (e && e !== prev.error) error(`fault: ${e}`);
    health.error = e;
  }
  if (now.stalled !== undefined) {
    if (now.stalled && !prev.stalled)
      error(`stall: the main loop stopped${now.stallMs ? ` for more than ${duration(now.stallMs)}` : ''}`);
    if (!now.stalled && prev.stalled) entries.push({ source: 'emulator', level: 'info', text: 'stall ended' });
    health.stalled = now.stalled;
  }
  if (now.halted !== undefined) {
    const h = now.halted || null;
    if (h && h !== prev.halted) error(`DSP halt: ${h}`);
    health.halted = h;
  }
  return { health, entries };
}

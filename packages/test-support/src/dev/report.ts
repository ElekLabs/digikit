import { errorText } from '@digi/error-text';
import { reportLines, type LogReport } from '@digi/dk-session';
import type { DspMode } from '../session-policy.ts';
import type { ArenaFigures } from './arena.ts';
import type { DevReloadReport } from './emu.ts';
import type { ReloadOutcome } from './reload.ts';
import type { ObservedStep } from './steps.ts';

/** What one device of a call did and saw: the `--json` output, and the source of the text. */
export interface DeviceReport {
  device: string;
  dsp: DspMode;
  /** The reason given for `--dsp sharc`. */
  why?: string;
  target: string;
  runDir: string;
  /** How the screen the key script started from was reached. */
  path: ReloadOutcome['path'];
  reason?: string;
  /** Why a kept daemon was stopped and booted instead (a refused reload, a changed service). */
  fellBack?: string;
  /** `dev.reload`'s reply when it did something. */
  runtime?: DevReloadReport;
  /** The card paths of the modules reloaded without a boot. */
  modules?: string[];
  /** The modules whose objects were built in this call. */
  rebuilt: string[];
  startedDaemon: boolean;
  seconds: { build: number; card: number; start: number; reload: number; steps: number; total: number };
  /** The module and service arena after the load, in bytes; absent when the runtime does not report pools. */
  arena?: ArenaFigures;
  /** What the runtime's log said during the call and since the last call of this daemon (the rule: packages/dk-session/src/log-check.ts). */
  log: LogReport;
  /** The file with the decoded events of the call, when it read any. */
  logFile?: string;
  /** What the firmware showed after each step. */
  steps: ObservedStep[];
  /** Where `shot` steps wrote their PNGs. */
  out: string;
}

const s1 = (n: number) => n.toFixed(1);

function pathDetail(r: DeviceReport): string {
  const rt = r.runtime;
  switch (r.path) {
    case 'swap':
      return ` ${rt?.ranges ?? 0} ranges ${rt?.bytes ?? 0} bytes (${(rt?.owners ?? []).join(', ')}); ${Math.round(rt?.ms ?? 0)} ms`;
    case 'modules':
      return ` ${(r.modules ?? []).join(', ')}`;
    case 'boot':
    case 'dsp':
      return r.reason || r.fellBack
        ? ` (${[r.reason, r.fellBack && `fell back: ${r.fellBack}`].filter(Boolean).join('; ')})`
        : '';
    case 'none':
      return '';
  }
  // the path comes from the daemon's reload answer: one this tool does not know is shown, not dropped
  const unknown: unknown = r.path;
  return ` unknown result ${errorText(unknown)}`;
}

/** The text of a report: what happened, then the timing, then where the frames are. */
export function describe(r: DeviceReport): string {
  const t = r.seconds;
  const lines = [
    `${r.device}: DSP ${r.dsp}${r.why ? ` (${r.why})` : ''}; ${r.path}${pathDetail(r)}`,
    ...(r.dsp === 'link'
      ? [
          '    link mode: no DSP code runs, so a DSP crash, sound and DSP timing are not checked (--dsp sharc --why TEXT when they matter)',
        ]
      : []),
    `    rebuilt ${r.rebuilt.join(', ') || 'nothing'}; daemon ${r.startedDaemon ? 'started' : 'kept'}; build ${s1(t.build)} s, card ${s1(t.card)} s, start ${s1(t.start)} s, reload ${s1(t.reload)} s, steps ${s1(t.steps)} s, total ${s1(t.total)} s`,
  ];
  if (r.arena) lines.push(`    arena ${r.arena.free} of ${r.arena.total} bytes free, largest block ${r.arena.largest}`);
  const shots = r.steps.filter((s) => s.shot);
  if (shots.length) lines.push(`    frames ${r.out}/ (${shots.map((s) => s.shot!.split('/').pop()).join(', ')})`);
  lines.push(...reportLines(r.log).map((l) => `    ${l}`));
  if (r.logFile) lines.push(`    log ${r.logFile}`);
  return lines.join('\n');
}

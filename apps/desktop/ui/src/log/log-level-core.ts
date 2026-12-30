// The Level menu of the Log drawer, the pure part: the labels, why it is off and which origin it acts on. Reading and changing the levels is
// packages/dk-session/src/log-levels.ts. No DOM and no timers. Host tests: apps/desktop/ui/tests/log/log-level.test.ts.
import { USE_DEFAULT } from '@digi/dk-session';
import { LOG_LEVELS } from '@digi/dk-session/gen_proto';
import type { Origin } from '@digi/workbench-core/log/log-entry.ts';

export {
  MODULE_RECORDS,
  USE_DEFAULT,
  changeLevel,
  configOf,
  hasLogcfg,
  readLevels,
  requestFor,
  type LevelChange,
  type LevelModule,
  type LevelSession,
  type LevelView,
} from '@digi/dk-session';

export const levelName = (level: number): string => LOG_LEVELS[level] ?? String(level);

/** The text of the Record level button: `Record level: info`, with the number of modules that have a level of their own. */
export function levelLabel(level: number | undefined, modules: number[] = []): string {
  if (level === undefined) return 'Record level';
  const own = modules.filter((m) => m !== USE_DEFAULT).length;
  return `Record level: ${levelName(level)}${own ? ` +${own}` : ''}`;
}

/** The Level buttons of a row: the default row has the five levels, a module row has `default` first. */
export function levelChoices(row: 'default' | 'module'): { value: number; label: string }[] {
  const levels = LOG_LEVELS.map((label, value) => ({ value, label }));
  return row === 'module' ? [{ value: USE_DEFAULT, label: 'default' }, ...levels] : levels;
}

/** Why the controls are off, or '' when they are on. */
export function levelsOff(o: { origin: string | undefined; live: boolean; supported: boolean | undefined }): string {
  if (!o.origin) return 'Choose Emulator or Device in Source: the levels are set on one of them';
  if (!o.live) return `The ${o.origin} is not followed: nothing answers for its log levels`;
  if (o.supported === false) return 'Install digikit/debug to change log levels';
  return '';
}

/**
 * The origin the Level menu acts on: the one chosen in Source (`emulator:…`, `device:…`, and `emulator` for the app's entries about it). For
 * All and the app's sources it is the only origin that is followed, and none when both or neither are.
 */
export function levelOrigin(source: string, live: Record<Origin, boolean>): Origin | undefined {
  const head = source.split(':')[0];
  if (head === 'emulator' || head === 'device') return head;
  if (live.emulator !== live.device) return live.emulator ? 'emulator' : 'device';
  return undefined;
}

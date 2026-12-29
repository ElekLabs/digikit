// The log levels of a runtime (LOGCFG of the debug module): reading them, and a change as the one set request the runtime takes (default level,
// 8 module records, 0xff = the default). The desktop's Level menu and `wb log level` change levels through it. Host tests:
// apps/desktop/ui/tests/log/log-level.test.ts.
import type { DkModule, LogConfig } from './dkupload-core.ts';
import { CAP } from './gen_proto.ts';

/** The level a module record has when it follows the default. */
export const USE_DEFAULT = 0xff;
/** The runtime keeps 8 module records (LOGCFG). */
export const MODULE_RECORDS = 8;

/** What a level change needs of a protocol session (a `DkSession`, or a fake). */
export interface LevelSession {
  info(quick?: boolean): Promise<{ caps: number | null }>;
  logConfig(quick?: boolean): Promise<LogConfig>;
  setLogConfig(level: number, modules: number[], quick?: boolean): Promise<LogConfig>;
  modules(): Promise<Pick<DkModule, 'index' | 'name'>[]>;
}

export interface LevelModule {
  /** The module record, 0 to 7. */
  index: number;
  name: string;
  /** 0 to 4, or `USE_DEFAULT`. */
  level: number;
}

/** What an origin's log levels are now. */
export interface LevelView {
  level: number;
  modules: LevelModule[];
  /** The debug module is loaded (it always answers 1). */
  debug: boolean;
}

export const hasLogcfg = (caps: number | null): boolean => caps !== null && ((caps >>> CAP.LOGCFG) & 1) === 1;

const viewOf = (cfg: LogConfig, modules: Pick<DkModule, 'index' | 'name'>[]): LevelView => ({
  level: cfg.level,
  debug: cfg.debug,
  modules: modules
    .filter((m) => m.index >= 0 && m.index < MODULE_RECORDS)
    .toSorted((a, b) => a.index - b.index)
    .map((m) => ({ index: m.index, name: m.name, level: cfg.modules[m.index] ?? USE_DEFAULT })),
});

/** The LOGCFG state a view shows (the shape the follower reports). */
export const configOf = (v: LevelView): LogConfig => {
  const modules = Array<number>(MODULE_RECORDS).fill(USE_DEFAULT);
  for (const m of v.modules) modules[m.index] = m.level;
  return { level: v.level, modules, debug: v.debug };
};

/** The levels of the runtime, or null when its INFO has no LOGCFG capability. */
export async function readLevels(s: LevelSession): Promise<LevelView | null> {
  if (!hasLogcfg((await s.info(true)).caps)) return null;
  const cfg = await s.logConfig(true);
  return viewOf(cfg, await s.modules().catch(() => []));
}

/** A change: the default level, or one module record's level (or `USE_DEFAULT`). */
export type LevelChange = { what: 'default'; level: number } | { what: 'module'; index: number; level: number };

/** The request that makes `changes` from the levels `cfg` has now: the other records stay as they are. */
export function requestFor(cfg: LogConfig, ...changes: LevelChange[]): { level: number; modules: number[] } {
  const modules = Array.from({ length: MODULE_RECORDS }, (_, i) => cfg.modules[i] ?? USE_DEFAULT);
  let level = cfg.level;
  for (const change of changes)
    if (change.what === 'default') level = change.level;
    else modules[change.index] = change.level;
  return { level, modules };
}

/** Make the changes in one request, then read LOGCFG again: the view is what the runtime says, not what was asked. */
export async function changeLevel(s: LevelSession, ...changes: LevelChange[]): Promise<LevelView> {
  if (!hasLogcfg((await s.info(true)).caps))
    throw new Error('This target has no log level control (the debug module is not loaded).');
  const now = await s.logConfig(true);
  const { level, modules } = requestFor(now, ...changes);
  await s.setLogConfig(level, modules);
  return viewOf(await s.logConfig(true), await s.modules().catch(() => []));
}

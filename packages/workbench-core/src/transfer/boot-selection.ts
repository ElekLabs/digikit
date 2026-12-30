// The boot selection: what the device loads at its next boot. `addToBootSelection` adds modules to it (the current selection stays), restarts the device and says
// what loaded. Transfer's "Add to boot selection and restart" and `wb transfer install --restart` both call it; a module that needs a service starts at boot only
// (a live LOAD ends -73 or -45).
import { SEL_CEIL, type DkModule, type DkSession, type ModuleState } from '@digi/dk-session';
import { MODULES_FOLDER, restartDevice, type Emit } from '../modules/dktransfer.ts';
import { loadsName } from '../modules/loads-name.ts';
import { liveReason } from './live-ops.ts';

/** Codes of a live LOAD that only a boot can fix: a needed service is not loaded (-73), the module loads at boot only (-45). */
export const BOOT_ONLY_CODES: readonly number[] = [-73, -45];

export interface BootSelectionResult {
  /** The selection that was set: the old entries in order, then the new ones. */
  selection: string[];
  loaded: string[];
  /** The added modules that did not load, with the runtime's reason. */
  failed: { path: string; reason: string }[];
  /** The replies `failed` was decided from: LOADS (the load state of each selected module) and MODULES (what the boot listed), for a diagnosis. */
  loads: ModuleState[];
  modules: DkModule[];
}

/**
 * The paths of the current selection. No command returns the selection record's paths, so each LOADS name is mapped to the one file under `modules/` (kind subfolders included)
 * whose name as LOADS gives it (`loadsName`) is that name. A name that does not fit exactly one file refuses (nothing is selected).
 */
export async function currentSelection(s: Pick<DkSession, 'loadStates' | 'list'>): Promise<string[]> {
  const states = await s.loadStates();
  if (states.length === 0) return [];
  const card = (await s.list(MODULES_FOLDER)).map((e) => e.path);
  return states.map((m) => {
    const hits = card.filter((c) => loadsName(c) === loadsName(m.name));
    if (hits.length !== 1) throw new Error(`can't read the boot selection exactly: ${m.name}`);
    return hits[0]!;
  });
}

/** The old selection followed by `add`, no path twice; refuses more than `SEL_CEIL` entries (the runtime's ceiling of a saved selection: memory, not this count, is what a user meets first). */
export function mergeSelection(current: string[], add: string[]): string[] {
  const merged = [...new Set([...current, ...add])];
  if (merged.length > SEL_CEIL)
    throw new Error(
      `The boot selection holds at most ${SEL_CEIL} modules; adding ${add.join(', ')} would make ${merged.length}. Remove one in MODULES on the device first.`,
    );
  return merged;
}

/**
 * Add `paths` (card paths, `modules/x.dkm`) to the boot selection, SELECT, restart, wait for the boot and check each added module is loaded.
 * `replace` sets exactly `paths` instead (the old `wb transfer install --restart`).
 */
export async function addToBootSelection(
  s: Pick<DkSession, 'loadStates' | 'list' | 'select' | 'info' | 'restart' | 'waitForRestart'>,
  paths: string[],
  opts: { emit?: Emit; replace?: boolean; bootTimeoutMs?: number; loadedTimeoutMs?: number } = {},
): Promise<BootSelectionResult> {
  const selection = opts.replace ? mergeSelection([], paths) : mergeSelection(await currentSelection(s), paths);
  await s.select(selection);
  const { loaded, modules } = await restartDevice(s as DkSession, opts.emit, {
    bootTimeoutMs: opts.bootTimeoutMs,
    loadedTimeoutMs: opts.loadedTimeoutMs,
  });
  const states = await s.loadStates();
  const failed = paths.flatMap((path) => {
    const name = path.slice(path.lastIndexOf('/') + 1);
    // two files can share a cut name: one that did not load is never hidden by the other
    const named = states.filter((m) => loadsName(m.name) === loadsName(path));
    const st = named.find((m) => m.result < 0) ?? named[0];
    if (st && st.result >= 0) return [];
    return [
      {
        path,
        reason: st
          ? liveReason(st.result, undefined, st.needs ? [`core/${st.needs}`] : [])
          : loaded.includes(name)
            ? 'Not reported.'
            : 'Not in the boot selection.',
      },
    ];
  });
  return { selection, loaded, failed, loads: states, modules };
}

/** One line for the Transfer log and `wb`: what loaded and what did not. */
export function bootSelectionText(r: BootSelectionResult): string {
  if (r.failed.length === 0) return 'Added to the boot selection; loaded after the restart.';
  return `Added to the boot selection, restarted. Not loaded: ${r.failed.map((f) => `${f.path} (${f.reason})`).join('; ')}`;
}

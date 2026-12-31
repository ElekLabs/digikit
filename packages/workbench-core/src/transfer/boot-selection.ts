// The boot selection: what the device loads at its next boot. The one reader and writer of it on a running target: `readBootSelection` says what is known,
// `addToSelection` adds to it (every entry stays), `addToBootSelection` also restarts the device and says what loaded. Transfer's "Add to boot selection and restart" and `wb transfer install --restart` both call it; a module that needs a service starts at boot only
// (a live LOAD ends -73 or -45).
import {
  DkError,
  moduleReason,
  SEL_CEIL,
  stateModule,
  type DkModule,
  type DkSession,
  type ModuleState,
} from '@digi/dk-session';
import { errorText } from '@digi/error-text';
import { MODULES_FOLDER, restartDevice, type Emit } from '../modules/dktransfer.ts';
import { loadsName } from '../modules/loads-name.ts';
import { liveReason } from './live-ops.ts';

/** Codes of a live LOAD that only a boot can fix: a needed service is not loaded (-73), the module loads at boot only (-45). */
export const BOOT_ONLY_CODES: readonly number[] = [-73, -45];

export interface BootSelectionResult {
  /** The file names of the selection after the boot. */
  selection: string[];
  loaded: string[];
  /** The added modules that did not load, with the runtime's reason. */
  failed: { path: string; reason: string }[];
  /** The replies `failed` was decided from: LOADS (the load state of each selected module) and MODULES (what the boot listed), for a diagnosis. */
  loads: ModuleState[];
  modules: DkModule[];
}

/** What is known of the selection: the file names of its entries, that there is none, or nothing (the boot could not say). Unknown is never none. */
export type BootSelection = { kind: 'known'; names: string[] } | { kind: 'none' } | { kind: 'unknown'; why: string };

/** The selection as the last boot reports it (LOADS). A boot that loaded no selection (safe mode, no system package) does not know it. */
export async function readBootSelection(s: Pick<DkSession, 'info' | 'loadStates'>): Promise<BootSelection> {
  const info = await s.info();
  if (info.safe_mode === true) return { kind: 'unknown', why: 'the device is in safe mode' };
  try {
    const names = (await s.loadStates()).map((m) => m.name);
    return names.length ? { kind: 'known', names } : { kind: 'none' };
  } catch (e) {
    if (!(e instanceof DkError && e.kind === 'device' && e.status === 'E_PROTO')) throw e;
    return { kind: 'unknown', why: `module support did not start (${errorText(e)})` };
  }
}

/**
 * The paths of the selection as LOADS names it, for a caller with its own rule for a safe boot (`wb run`). Each name is mapped to the one file under
 * `modules/` (kind subfolders included) whose name as LOADS gives it (`loadsName`) is that name. A name that does not fit exactly one file throws.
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

/** The entries of `before` that `after` lacks, as a line for the result; undefined when none, or when there was nothing known to keep. */
export function selectionLostText(before: BootSelection, after: BootSelection): string | undefined {
  if (before.kind !== 'known') return undefined;
  if (after.kind === 'unknown') return `Boot selection not checked: ${after.why}.`;
  const now = new Set(after.kind === 'known' ? after.names : []);
  const lost = before.names.filter((n) => !now.has(n));
  return lost.length ? `No longer selected: ${lost.map((n) => n.replace(/\.dkm$/, '')).join(', ')}.` : undefined;
}

/** The selected modules that the last boot did not load, each with its reason, as a line for a result; undefined when all loaded. */
export function notLoadedText(states: readonly ModuleState[]): string | undefined {
  const failed = states.filter((m) => m.result < 0);
  if (!failed.length) return undefined;
  return `Not loaded: ${failed.map((m) => `${stateModule(m)} (${moduleReason(m) ?? `error ${m.result}`})`).join(', ')}.`;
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
 * What to do to have `added` in the selection. `kept`: all are in it, so nothing is written. `blocked`: nothing can be written without a guess,
 * because LOADS gives the name of an entry only and several card files have it.
 */
export type SelectionAdd = { kind: 'kept' } | { kind: 'write'; paths: string[] } | { kind: 'blocked'; reason: string };

/**
 * The write that adds `added` to `selection`. Every entry stays, also one that was refused or whose file is missing. The path of a name is the one
 * card file with that name, else the one library module path. Throws, and so nothing is written, when the selection is unknown or a name has no
 * path; `blocked` when it has two or more.
 */
export function planSelectionAdd(input: {
  selection: BootSelection;
  added: string[];
  cardPaths: string[];
  libraryPaths: string[];
}): SelectionAdd {
  const { selection, added, cardPaths, libraryPaths } = input;
  if (added.length === 0) return { kind: 'kept' };
  if (selection.kind === 'unknown') throw new Error(`Boot selection not changed: ${selection.why}.`);
  const names = selection.kind === 'known' ? selection.names : [];
  const has = new Set(names.map(loadsName));
  const fresh = added.filter((p) => !has.has(loadsName(p)));
  if (fresh.length === 0) return { kind: 'kept' };
  const named = (name: string, paths: string[]) => [...new Set(paths.filter((p) => loadsName(p) === loadsName(name)))];
  for (const name of names) {
    const hits = named(name, cardPaths);
    if (hits.length < 2) continue;
    const times = hits.length === 2 ? 'twice' : `${hits.length} times`;
    return {
      kind: 'blocked',
      reason: `Boot selection not changed: ${name} is on the card ${times}: ${hits.join(', ')}.`,
    };
  }
  const old = names.map((name) => {
    const onCard = named(name, cardPaths);
    const hits = onCard.length ? onCard : named(name, [...libraryPaths, ...added]);
    if (hits.length !== 1) throw new Error(`Boot selection not changed: ${name} is not on the card.`);
    return hits[0]!;
  });
  return { kind: 'write', paths: mergeSelection(old, fresh) };
}

/** Add the card paths to the selection: read, plan, and SELECT only when one of them is new. Safe to repeat. Answers the plan it did. */
export async function addToSelection(
  s: Pick<DkSession, 'info' | 'loadStates' | 'list' | 'select'>,
  added: string[],
  libraryPaths: string[] = [],
): Promise<SelectionAdd> {
  const selection = await readBootSelection(s);
  const cardPaths = selection.kind === 'known' ? (await s.list(MODULES_FOLDER)).map((e) => e.path) : [];
  const plan = planSelectionAdd({ selection, added, cardPaths, libraryPaths });
  if (plan.kind === 'write') await s.select(plan.paths);
  return plan;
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
  if (opts.replace) await s.select(mergeSelection([], paths));
  else {
    const added = await addToSelection(s, paths);
    if (added.kind === 'blocked') throw new Error(added.reason);
  }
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
  return { selection: states.map((m) => m.name), loaded, failed, loads: states, modules };
}

/** One line for the Transfer log and `wb`: what loaded and what did not. */
export function bootSelectionText(r: BootSelectionResult): string {
  if (r.failed.length === 0) return 'Added to the boot selection; loaded after the restart.';
  return `Added to the boot selection, restarted. Not loaded: ${r.failed.map((f) => `${f.path} (${f.reason})`).join('; ')}`;
}

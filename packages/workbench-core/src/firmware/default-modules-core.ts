// Default modules: run-time modules the desktop workbench installs and enables together with the firmware (the edition's list, edition/edition.ts).
// The pure part, with no DOM and no Tauri: the user's unticked choices and the install run over a few operations (tested with fakes). The run:
// wait until the runtime answers, install the ticked modules in one run, then add them to the boot selection (every entry that is there stays) and
// restart once. A failure names the module; the firmware flash itself is not undone.

import { errorText } from '@digi/error-text';

/** What the list shows of a default module. */
export interface DefaultModuleEntry {
  /** The module id: `digikit/remote`. */
  id: string;
  /** One line, from the module's own `module.toml` (`summary`). */
  summary: string;
}

/** The ids the user unticked, per device id; everything else is ticked. */
export type Unticked = Record<string, string[]>;

export function parseUnticked(json: string | null): Unticked {
  try {
    const v = JSON.parse(json ?? '{}') as unknown;
    if (!v || typeof v !== 'object' || Array.isArray(v)) return {};
    const out: Unticked = {};
    for (const [device, ids] of Object.entries(v))
      if (Array.isArray(ids) && ids.every((id) => typeof id === 'string')) out[device] = ids;
    return out;
  } catch {
    return {};
  }
}

export function withTick(unticked: Unticked, device: string, id: string, on: boolean): Unticked {
  const rest = (unticked[device] ?? []).filter((x) => x !== id);
  return { ...unticked, [device]: on ? rest : [...rest, id] };
}

/** The ids of `entries` that are ticked for the device, in list order. */
export const tickedIds = (entries: DefaultModuleEntry[], unticked: Unticked, device: string): string[] =>
  entries.filter((e) => !(unticked[device] ?? []).includes(e.id)).map((e) => e.id);

/** The device file's patch set the Firmware page asks for: `device`, or with the Custom boot screen toggle the same roots plus core/introblank. */
export const patchSetFor = (customBootScreen: boolean): string => (customBootScreen ? 'device-introblank' : 'device');

/** What the toggle says under its label. */
export const CUSTOM_BOOT_SCREEN_HELP =
  'Replaces the Elektron intro with black until a boot screen module takes over. Needs the Boot Screen module.';

/** The text of the Default modules button. */
export const defaultsLabel = (ticked: number): string => `Default modules (${ticked})`;

/** A default module failed: `id` is the module, `message` the reason. */
export class DefaultModuleError extends Error {
  readonly id: string;
  constructor(id: string, reason: string) {
    super(`${id}: ${reason}`);
    this.id = id;
    this.name = 'DefaultModuleError';
  }
}

/** What the run needs of a device (a protocol session with the library of built modules, or a fake). */
export interface DefaultOps {
  /**
   * Make sure each module has its `.dkm` for this device: the cached build or a compile (the same step as Transfer's Install). Returns the reason for each
   * module that does not build; `pathOf` answers after it.
   */
  build(ids: string[], progress: (text: string) => void): Promise<Record<string, string>>;
  /** The store path of the module's `.dkm` for this device, or undefined when the library has none (valid after `build`). */
  pathOf(id: string): string | undefined;
  /** Resolves once the runtime answers INFO; throws when it does not in time. */
  waitForRuntime(): Promise<void>;
  /**
   * Install `ids` in one run, each uploaded and verified unless the card has the same file; `next` is called before each module, and what it throws
   * stops the run. Answers the ids that were uploaded. Throws `DefaultModuleError` for a module that cannot be installed.
   */
  install(ids: string[], next: (id: string) => void): Promise<string[]>;
  /** The ids of the modules loaded now. */
  loaded(): Promise<string[]>;
  /** Add the paths to the boot selection; every entry that is there stays. Writes nothing when all are in it. Answers why when it cannot be written. */
  addToSelection(paths: string[]): Promise<string | undefined>;
  /** Restart and wait for the boot; the ids loaded after it. */
  restart(opts?: { signal?: AbortSignal; stillBooting?: () => boolean | Promise<boolean> }): Promise<string[]>;
}

export interface DefaultProgress {
  text: string;
  /** Steps done of `total`. */
  done: number;
  total: number;
}

/** The user's cancel; `isCancelled` (modules/backend.ts) knows the kind. */
const cancelled = (): Error => Object.assign(new Error('cancelled'), { kind: 'cancelled' });

/** Throws `DefaultModuleError` for the first of `ids` that did not build (`failures`, from `DefaultOps.build`) or has no store path. The one check before an install or a card preparation. */
export function requireBuilt(
  ids: string[],
  failures: Record<string, string>,
  pathOf: (id: string) => string | undefined,
): void {
  for (const id of ids) {
    if (failures[id] !== undefined) throw new DefaultModuleError(id, `it did not build: ${failures[id]}`);
    if (!pathOf(id)) throw new DefaultModuleError(id, 'the library has no module of this id for this device');
  }
}

/** Whether ticked `ids` put anything on a card: the one rule of when the defaults are installed, and so of when a card counts as set up. */
export const installsDefaults = (ids: string[]): boolean => ids.length > 0;

/** Install and enable `ids`. Returns one line for each module and for the enabling; throws `DefaultModuleError` for the first that fails. */
export async function installDefaults(
  ops: DefaultOps,
  ids: string[],
  progress: (p: DefaultProgress) => void = () => {},
  opts: {
    signal?: AbortSignal;
    stillBooting?: () => boolean | Promise<boolean>;
    /** Files on the card were replaced before this run: what is loaded is the file before. */
    replaced?: boolean;
    /** A line of the result that the person must see: the selection was not changed. */
    warn?: (text: string) => void;
  } = {},
): Promise<string[]> {
  if (ids.length === 0) return [];
  const lines: string[] = [];
  const total = ids.length + 2;
  const wrap = async <T>(id: string | (() => string), step: Promise<T>): Promise<T> => {
    try {
      return await step;
    } catch (e) {
      if ((e as { kind?: string })?.kind === 'cancelled') throw e;
      throw e instanceof DefaultModuleError
        ? e
        : new DefaultModuleError(typeof id === 'string' ? id : id(), errorText(e));
    }
  };
  progress({ text: 'Preparing the modules', done: 0, total });
  const failures = await ops.build(ids, (text) => progress({ text, done: 0, total }));
  requireBuilt(ids, failures, (id) => ops.pathOf(id));
  progress({ text: 'Waiting for the runtime to answer', done: 0, total });
  await wrap(ids[0]!, ops.waitForRuntime());
  /** The module the install is at: a failure that names none is its. */
  let at = ids[0]!;
  const next = (id: string): void => {
    if (opts.signal?.aborted) throw cancelled();
    at = id;
    const i = ids.indexOf(id) + 1;
    progress({ text: `Installing ${id} (${i} of ${ids.length})`, done: i, total });
  };
  if (opts.signal?.aborted) throw cancelled();
  const uploaded = new Set(await wrap(() => at, ops.install(ids, next)));
  for (const id of ids) lines.push(`${id}: ${uploaded.has(id) ? 'uploaded' : 'already on the card'}`);
  const loaded = await wrap(ids[0]!, ops.loaded());
  // a module not loaded yet, or one whose file on the card was just replaced (the loaded copy is the old build): the restart loads the card's file
  const missing = ids.filter((id) => !loaded.includes(id) || uploaded.has(id));
  if (missing.length === 0 && !opts.replaced) {
    lines.push('already enabled');
    return lines;
  }
  const what = missing.length ? `Enabling ${missing.join(', ')}` : 'Loading the new card files';
  progress({ text: `${what}: restarting the runtime`, done: ids.length + 1, total });
  const paths = ids.map((id) => ops.pathOf(id)!);
  const blocked = await wrap(missing[0] ?? ids[0]!, ops.addToSelection(paths));
  if (blocked) {
    lines.push(blocked);
    opts.warn?.(blocked);
  }
  // also with a blocked selection: the restart loads the files that were replaced
  const after = await wrap(missing[0] ?? ids[0]!, ops.restart(opts));
  const still = missing.filter((id) => !after.includes(id));
  if (still.length && !blocked)
    throw new DefaultModuleError(still[0]!, 'it is not loaded after the restart (see the Log for the reason)');
  const enabled = missing.filter((id) => after.includes(id));
  if (enabled.length) lines.push(`enabled ${enabled.join(', ')} (restarted once)`);
  else if (!missing.length) lines.push('restarted once');
  progress({ text: 'Default modules installed', done: total, total });
  return lines;
}

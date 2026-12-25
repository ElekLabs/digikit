// The modules of a card that the runtime refused because they were built for another runtime or ABI, and what the workbench can do about each.
// The runtime is the judge: this reads only the load codes it reports (`E_CONTRACT`, `E_SVC_ABI`) and the card's rows; it holds no acceptance rule of its own.
import { E_CONTRACT, E_SVC_ABI, moduleReason, stateModule, type ModuleState } from '@digi/dk-session';
import type { TransferRow } from './transfer-types.ts';

/** The load codes of a module built for another runtime or ABI: a rebuild from the library can fix them (every other refusal needs another remedy). */
export const STALE_CODES: readonly number[] = [E_CONTRACT, E_SVC_ABI];

/** The module's load result says the runtime refused it as built for another runtime or ABI. */
export const isStale = (state: Pick<ModuleState, 'result'>): boolean => STALE_CODES.includes(state.result);

/** The stale modules of a boot: `update` the library ids that can be rebuilt and installed, `noSource` the card paths with no library entry to rebuild from. */
export interface StaleModules {
  update: string[];
  noSource: string[];
}

export const NO_STALE_MODULES: StaleModules = { update: [], noSource: [] };

/** LOADS keeps 27 characters of the file name at most. */
const NAME_MAX = 27;

const baseName = (path: string) => path.slice(path.lastIndexOf('/') + 1);

/** The card row whose file the LOADS `name` names (a name cut at 27 characters matches by its start). */
const rowOf = (name: string, rows: readonly TransferRow[]) =>
  rows.find((r) => {
    if (!r.card_path) return false;
    const base = baseName(r.card_path);
    return base === name || (name.length >= NAME_MAX && base.startsWith(name));
  });

/** A module the boot did not load. */
export interface BootFailure {
  label: string;
  reason: string;
  /** Refused as built for another runtime or ABI. */
  stale: boolean;
  /** The runtime word its file was built for, where the card's header gave it. */
  built?: number;
}

/** The failed modules of `loadStates`, each with its reason. */
export function bootFailures(loadStates: readonly ModuleState[], cardRows: readonly TransferRow[]): BootFailure[] {
  return loadStates
    .filter((state) => state.result < 0)
    .map((state) => {
      const built = rowOf(state.name, cardRows)?.built_runtime;
      return {
        label: stateModule(state),
        reason: moduleReason(state) ?? `error ${state.result}`,
        stale: isStale(state),
        ...(built === undefined ? {} : { built }),
      };
    });
}

/**
 * The refused-as-stale modules of `loadStates`, sorted by what can be done: a card file that a library module built (`id`) is to be rebuilt and installed; a file with
 * no library entry (a card-only file, or a name no row has) cannot be rebuilt here and is named by its card path.
 */
export function staleModules(loadStates: readonly ModuleState[], cardRows: readonly TransferRow[]): StaleModules {
  const update: string[] = [];
  const noSource: string[] = [];
  for (const state of loadStates.filter(isStale)) {
    const row = rowOf(state.name, cardRows);
    // by the header id, also when the refused file is a second copy
    const id = row?.id ?? row?.second_copy;
    if (id) {
      if (!update.includes(id)) update.push(id);
    } else {
      const path = row?.card_path ?? `modules/${state.name}`;
      if (!noSource.includes(path)) noSource.push(path);
    }
  }
  return { update, noSource };
}

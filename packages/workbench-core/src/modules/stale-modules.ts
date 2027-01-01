// The modules of a card that the runtime refused because they were built for another runtime or ABI, and what the workbench can do about each.
// The runtime is the judge: this reads only the load codes it reports (`E_CONTRACT`, `E_SVC_ABI`) and the card's rows; it holds no acceptance rule of its own.
// It also owns what "out of date" means on the Transfer page, over the rows of the list (`isOutOfDate`) and the card step's plan (`outOfDate`).
import { E_CONTRACT, E_SVC_ABI, moduleReason, stateModule, type ModuleState } from '@digi/dk-session';
import type { LibraryModule, TransferRow, TransferView } from './transfer-types.ts';
import { isOwnModule, type CardUpdatePlan } from '../card/update-plan.ts';
import { loadsName } from './loads-name.ts';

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

/** The card row whose file the LOADS `name` names. */
const rowOf = (name: string, rows: readonly TransferRow[]) =>
  rows.find((r) => r.card_path && loadsName(r.card_path) === loadsName(name));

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

/**
 * The one rule of "out of date", for the tags of both lists and the line: this runtime does not load the card file, whoever wrote it, or it is a
 * module of digikit's and the file differs from a library build that the runtime loads.
 */
export const isOutOfDate = (
  r: Pick<TransferRow, 'id' | 'on_card' | 'other_runtime' | 'card_newer' | 'library_old'>,
): boolean =>
  r.other_runtime !== undefined ||
  (!!r.id && isOwnModule(r.id) && !r.library_old && (r.on_card === 'other version' || !!r.card_newer));

/**
 * What the card step would replace (`plan`), which is what Replace replaces. A source module is not built to look: it counts when the step wants its
 * build and its row says that the card file is another one.
 */
export function cardReplaces(
  plan: CardUpdatePlan,
  library: readonly LibraryModule[],
  rows: readonly TransferRow[],
): NonNullable<TransferView['replaces']> {
  const source = new Set(library.flatMap((m) => (m.uncompiled ? [m.id] : [])));
  const wanted = new Set(
    plan.notUpdated.flatMap((n) => (n.reason === 'no build for this version' && source.has(n.name) ? [n.name] : [])),
  );
  const unbuilt = rows.flatMap((r) =>
    r.id && wanted.has(r.id) && (r.on_card !== 'yes' || r.other_runtime !== undefined || r.card_newer) ? [r.id] : [],
  );
  return {
    modules: [...plan.writes.flatMap((w) => (w.kind ? [] : [w.id])), ...unbuilt],
    services: plan.writes.flatMap((w) => (w.kind ? [w.path] : [])),
  };
}

/**
 * What of the card is out of date: `replace` the modules and `services` the service and port files that Replace writes, `kept` the other modules
 * that are out of date, which Replace cannot write, `notInLibrary` the card files with no library module.
 */
export interface OutOfDate {
  replace: string[];
  services: string[];
  kept: number;
  notInLibrary: number;
}

export function outOfDate(view: Pick<TransferView, 'modules' | 'card_only' | 'replaces'>): OutOfDate {
  const { modules: replace = [], services = [] } = view.replaces ?? {};
  const going = new Set(replace);
  return {
    replace,
    services,
    kept: view.modules.filter((r) => isOutOfDate(r) && !going.has(r.id!)).length,
    notInLibrary: view.card_only.filter((r) => r.not_in_library && isOutOfDate(r)).length,
  };
}

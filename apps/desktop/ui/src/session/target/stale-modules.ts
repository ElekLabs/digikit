// The card's modules that the runtime refused as built for another runtime or ABI, as the emulator target knows them: the fact the planner reads, set from
// the runtime's load codes after each boot (the runtime is the judge: `staleModules` only reads its codes), and the update that rebuilds them from the library
// and installs them with one restart. The verdict after that restart replaces the fact.
import { createSignal } from 'solid-js';
import type { ModuleState } from '@digi/dk-session';
import {
  isStale,
  NO_STALE_MODULES,
  staleModules,
  type StaleModules,
} from '@digi/workbench-core/modules/stale-modules.ts';
import type { JobLogger } from '@digi/workbench-core/jobs/jobs.ts';
import type { TransferRow } from '@digi/workbench-core/modules/transfer-types.ts';
import type { StaleUpdate } from '@digi/workbench-core/transfer/stale-update.ts';
import type { Target } from '@digi/workbench-core/transfer/target.ts';
import { targetKindOf } from '../../workspace/workspace-decisions';
import type { TargetRun } from './target';

/** The card against the library, for one device: what the app's transfer backend gives (`transfer/stale-update.ts`). */
export interface CardModules {
  /** The files of the card as the Transfer list has them. */
  rows(device: string): Promise<TransferRow[]>;
  /** Install the library modules `ids` and restart once. */
  update(device: string, ids: string[]): Promise<StaleUpdate>;
}

/**
 * `cardModules`: the app's transfer backend; its rows are read only while the emulator is the app's target (`appTarget`). `device`: the open workspace's
 * emulator device; none while no workspace has one. `log`: where a card that could not be listed is written.
 */
export function createStaleModules(deps: {
  cardModules: CardModules;
  appTarget(): Target;
  device(): string | undefined;
  log: JobLogger;
}) {
  const { appTarget, device, log } = deps;
  const cardModules: CardModules = {
    rows: (id) =>
      targetKindOf(appTarget()) === 'emulator'
        ? deps.cardModules.rows(id)
        : Promise.reject(new Error('The emulator is not the selected target.')),
    update: deps.cardModules.update,
  };
  const where = () => {
    const id = device();
    if (!id) throw new Error('No workspace is open.');
    return id;
  };
  const [stale, setStale] = createSignal<StaleModules>(NO_STALE_MODULES);
  /** Names the boot the fact is about: a verdict for an earlier boot is dropped. */
  let boot = 0;

  /** The fact from the load codes of boot `mine`; the rows are read only when the runtime refused something as stale. */
  async function judge(states: ModuleState[], mine: number) {
    if (!states.some(isStale)) return setStale(NO_STALE_MODULES);
    try {
      const rows = await cardModules.rows(where());
      if (mine === boot) setStale(staleModules(states, rows));
    } catch (e) {
      // the card could not be listed (the boot ended, or the target changed): no fact
      if (mine === boot)
        log({
          group: 'library',
          level: 'warn',
          text: "The card's stale modules could not be checked",
          detail: e instanceof Error ? e.message : String(e),
        });
    }
  }

  return {
    current: stale,
    /**
     * A load begins: the fact is clear. The returned report takes the runtime's answer for this boot (`read`: its load codes, when it says its boot is
     * through, or at once for a resume): nothing waits for it, and an answer for an earlier boot is dropped. `signal` is the run's: a read that fails after it was aborted is not logged.
     */
    begin(signal: AbortSignal): (read: () => Promise<ModuleState[]>) => void {
      const mine = ++boot;
      setStale(NO_STALE_MODULES);
      return (read) =>
        void read().then(
          (states) => judge(states, mine),
          (e) => {
            // an aborted or superseded boot has nothing to tell; anything else (no debug module, a failed read) is logged
            if (!signal.aborted && mine === boot)
              log({
                group: 'library',
                level: 'warn',
                text: "The modules' load codes could not be read",
                detail: e instanceof Error ? e.message : String(e),
              });
          },
        );
    },
    /** The card is gone. */
    clear() {
      boot += 1;
      setStale(NO_STALE_MODULES);
    },
    /** Install the library's `ids` and restart once. Each module's outcome is a line of the run; the runtime's verdict after the restart is the new fact. */
    async update(ids: string[], run: TargetRun) {
      for (const path of stale().noSource) run.notice(`${path} needs an updated pack`);
      const mine = ++boot;
      const result = await cardModules.update(where(), ids);
      for (const o of result.outcomes) run.notice(o.ok ? `${o.id} updated` : `${o.id} ${o.reason}`);
      if (result.states) await judge(result.states, mine);
    },
  };
}

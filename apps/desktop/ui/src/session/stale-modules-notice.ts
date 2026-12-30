// The notice of the card's modules that the runtime refused as built for another runtime or ABI: while the emulator target lists any, one warning with
// the action that updates them; it goes when the list is empty. The owner of this notice and nothing else.
import { createEffect } from 'solid-js';
import type { StaleModules } from '@digi/workbench-core/modules/stale-modules.ts';
import type { NoticeAction, Notices } from '../notices/notices';

export const STALE_MODULES_NOTICE = 'stale-modules';

export interface StaleModulesNoticeDeps {
  notices: Pick<Notices, 'post' | 'clear'>;
  /** What the runtime refused after the last boot. */
  stale(): StaleModules;
  /** Update Card Modules, as the notice offers it. */
  action: NoticeAction;
}

const plural = (n: number) => `${n} card module${n === 1 ? ' was' : 's were'}`;

export function createStaleModulesNotice(deps: StaleModulesNoticeDeps) {
  createEffect(() => {
    const { update, noSource } = deps.stale();
    const total = update.length + noSource.length;
    if (total === 0) return deps.notices.clear(STALE_MODULES_NOTICE);
    deps.notices.post({
      key: STALE_MODULES_NOTICE,
      tone: 'warn',
      text:
        `${plural(total)} built for an older runtime` +
        (noSource.length ? ` (${noSource.length} need an updated pack)` : ''),
      // a module with no library entry cannot be rebuilt here: the action is offered when something can be
      actions: update.length ? [deps.action] : [],
    });
  });
}

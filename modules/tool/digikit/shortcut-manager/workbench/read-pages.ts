// The list and the keys of the device come in pages: these reads join the pages into one answer, so the page sees one value.
import type { QueryOutcome } from '@digi/module-ui';
import type { Action, Key } from './gen/shortcuts_pb.js';
import type { ShortcutsService } from './shortcuts-service';

/** How often a list that changed between two pages is read again before the read gives up until its next turn. */
const ATTEMPTS = 3;

export async function readActions(service: ShortcutsService): Promise<QueryOutcome<Action[]>> {
  for (let attempt = 0; attempt < ATTEMPTS; attempt++) {
    const actions: Action[] = [];
    let revision: number | undefined;
    let first = 0;
    let moved = false;
    do {
      const out = await service.list({ first });
      if (!out.ok) return out;
      moved = revision !== undefined && out.value.revision !== revision;
      if (moved) break;
      revision = out.value.revision;
      actions.push(...out.value.actions);
      // a next that does not move on ends the read
      first = out.value.next > first ? out.value.next : 0;
    } while (first);
    if (!moved) return { ok: true, value: actions };
  }
  return { ok: false, error: { kind: 'busy' } };
}

export async function readKeys(service: ShortcutsService): Promise<QueryOutcome<Key[]>> {
  const keys: Key[] = [];
  let first = 0;
  do {
    const out = await service.keys({ first });
    if (!out.ok) return out;
    keys.push(...out.value.keys);
    first = out.value.next > first ? out.value.next : 0;
  } while (first);
  return { ok: true, value: keys };
}

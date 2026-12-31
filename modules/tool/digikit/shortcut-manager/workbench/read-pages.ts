// The list and the keys of the device come in pages: these reads join the pages into one answer, so the page sees one value.
import { readPages, type QueryOutcome } from '@digi/module-ui';
import type { Action, Key } from './gen/shortcuts_pb.js';
import type { ShortcutsService } from './shortcuts-service';

export const readActions = (service: ShortcutsService): Promise<QueryOutcome<Action[]>> =>
  readPages(async (first) => {
    const out = await service.list({ first });
    if (!out.ok) return out;
    return { ok: true, value: { items: out.value.actions, next: out.value.next, revision: out.value.revision } };
  });

export const readKeys = (service: ShortcutsService): Promise<QueryOutcome<Key[]>> =>
  readPages(async (first) => {
    const out = await service.keys({ first });
    if (!out.ok) return out;
    return { ok: true, value: { items: out.value.keys, next: out.value.next } };
  });

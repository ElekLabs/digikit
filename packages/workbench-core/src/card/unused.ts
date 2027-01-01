// The services and port files of the card that no module there needs: the delete of them, which comes after the writes of an Install or a card step.
import { hasCap, type DkEntry, type DkInfoFull, type DkSession } from '@digi/dk-session';
import type { HeaderReader } from '../modules/header-reader.ts';
import type { Need } from '../modules/services.ts';
import type { Emit, LibraryModule } from '../modules/transfer-types.ts';
import { listModules, listPorts, listServices } from './paths.ts';
import { updateOpen } from './open-update.ts';
import { cardFacts } from '../modules/card-facts.ts';
import { isCancelled } from '../modules/backend.ts';

/**
 * A `.dks` or `.dkport` that no `.dkm` on the card hard-needs (directly or through another service) is not wanted any more: delete it. It comes
 * after the writes that the caller asked for, so it never fails them: nothing is deleted while the needs of a file are unknown, or when the card
 * does not give all that is needed to know them (busy, no reply).
 */
export async function removeUnusedServices(
  s: DkSession,
  reader: HeaderReader,
  info: DkInfoFull,
  library: LibraryModule[],
  emit: Emit,
  /** The module, service and port files of the card, for a caller that knows them; else they are listed. */
  listing?: DkEntry[],
): Promise<void> {
  // without READ the headers of the card files cannot be read
  if (!hasCap(info, 'READ')) return;
  const unused = await unusedProviders(s, reader, info, library, listing);
  // an open update: a kept old file may need a service that no file in place needs, and the way back does not bring it
  if (unused.length && (await updateOpen(s, info))) return;
  for (const path of unused) {
    emit({ event: 'delete', path, why: 'unused-service' });
    await s.delete(path);
  }
}

/** The `.dks` and `.dkport` files of the card that no `.dkm` there needs; none when that can't be known. */
async function unusedProviders(
  s: DkSession,
  reader: HeaderReader,
  info: DkInfoFull,
  library: LibraryModule[],
  listing?: DkEntry[],
): Promise<string[]> {
  try {
    const card = listing ?? [
      ...(await listModules(s, info)),
      ...(await listServices(s, info)),
      ...(await listPorts(s, info)),
    ];
    const facts = await cardFacts(s, reader, card, library);
    if (facts.unknown.length) return [];
    const wanted = neededHashes(facts.needs, facts.provides);
    return card.flatMap(({ path }) => {
      const hash = facts.provides[path];
      return hash === undefined || wanted.has(hash) ? [] : [path];
    });
  } catch (e) {
    if (isCancelled(e)) throw e;
    return [];
  }
}

/** The service name hashes the files on the card hard-need: those of the `.dkm` files, and of the `.dks` files they need, and so on. */
function neededHashes(needs: { path: string; needs: Need[] }[], provides: Record<string, number>): Set<number> {
  const wanted = new Set<number>();
  const byHash = new Map(Object.entries(provides).map(([path, hash]) => [hash, path]));
  const queue = needs.filter((n) => n.path.endsWith('.dkm')).flatMap((n) => n.needs);
  while (queue.length) {
    const n = queue.pop()!;
    if (!n.hard || wanted.has(n.hash32)) continue;
    wanted.add(n.hash32);
    const path = byHash.get(n.hash32);
    if (path) queue.push(...(needs.find((x) => x.path === path)?.needs ?? []));
  }
  return wanted;
}
